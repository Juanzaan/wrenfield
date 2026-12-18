//! Bounded class-file transformation pipeline for the JVMTI `ClassFileLoadHook`.
//!
//! The hook hands the agent raw class bytes before the JVM verifies them. This module owns
//! the part that is allowed to change those bytes: an ordered set of named [`TransformRule`]s,
//! a [`Transformer`] that applies the matching rules to one class, and the hard caps that keep
//! a hostile or broken class from turning into an allocation storm inside the VM.
//!
//! # Caps
//!
//! | cap | value | why |
//! |---|---|---|
//! | [`MAX_RULES`] | 64 | a rule table is a fixed, small program, not a plugin marketplace |
//! | [`MAX_CLASS_BYTES`] | 64 MiB | matches `ojbs-decomp`'s parser limit; real classes are kilobytes |
//! | [`MAX_OUT_BYTES`] | 64 MiB | a rule cannot expand a class past what the next stage will parse |
//! | [`MAX_TRANSFORMS_PER_CLASS`] | 4 | one class gets a few patches, never an unbounded chain |
//!
//! Every rule runs on bytes that were already bounded, and its output is checked before the
//! next rule sees it. A rule that fails aborts the whole transform for that class: the hook
//! then leaves the original bytes in place, so a bad rule degrades to vanilla behaviour
//! instead of a broken JVM. Nothing in this module unwinds into the JVM.
//!
//! # Writing class bytes
//!
//! `ojbs-decomp`'s `emit` module renders parsed classes as Rust source or JSON, not as class
//! files, so a byte-changing rule rebuilds the class itself. The rebuild is deliberately
//! narrow: the constant-pool section is copied entry for entry while a rule edits individual
//! entries, and the rest of the file (access flags, members, attributes) is copied verbatim.
//! Because every cross-reference in a class file is a constant-pool *index*, changing a Utf8
//! payload or a String entry's target does not move any other reference. The result is parsed
//! again with [`ojbs_decomp::classfile::ClassFile::parse`] before it is returned: a rule that
//! produces something the parser rejects fails closed.
//!
//! # Method-body patches on 1.8.9 (what [`MethodEdit`] is groundwork for)
//!
//! Minecraft 1.8.9 ships class files at major version 52 (Java 8). Since version 50 the JVM
//! uses the type-checking verifier, and a method with any branch target must carry a
//! `StackMapTable` (or the verifier must be able to infer the same frames). Splicing bytes into
//! a `Code` attribute is therefore not a one-line edit. A real body patch has to handle all of
//! this together:
//!
//! - **Lengths.** `code_length`, the `Code` attribute's own `u4` length, and every enclosing
//!   count stay consistent. `max_stack` / `max_locals` must be recomputed for the new body.
//! - **Relative offsets.** Every branch (`if*`, `goto`, `jsr`, `tableswitch`, `lookupswitch`
//!   including its alignment padding) is relative to its own opcode. Inserting one byte
//!   before a branch shifts it; inserting inside a switch shifts the padding and every
//!   following offset.
//! - **Exception table.** `start_pc`, `end_pc` and `handler_pc` are absolute code offsets and
//!   must be remapped, and the table must stay sorted and inside the new code length.
//! - **Debug attributes.** `LineNumberTable`, `LocalVariableTable` and
//!   `LocalVariableTypeTable` all store absolute offsets and ranges that must follow the edit.
//! - **StackMapTable.** Frames are encoded as `offset_delta` values relative to the previous
//!   frame (and to the previous bytecode offset). Inserting instructions changes every later
//!   delta; a new branch target needs a frame at its target; a new local or a changed stack
//!   shape needs the full verification type of that frame.
//!
//! There are two honest ways to do that without ASM:
//!
//! 1. **Frame recomputation.** Build the new control-flow graph, run the JVM's type-inference
//!    dataflow over it (the verification type lattice: `Top`, `Integer`, `Float`, `Long`,
//!    `Double`, `Null`, `uninitializedThis`, `Object`, `Uninitialized`), merge frames at every
//!    join, and emit a fresh `StackMapTable` sorted by offset. This is the general answer and
//!    it is a verifier-sized piece of work.
//! 2. **Frame-preserving edits.** Only replace instructions with sequences that have the same
//!    stack effect and the same length, or insert whole basic blocks at boundaries that
//!    already have a frame, then re-encode the existing frames' deltas. This covers the
//!    common in-game tweaks (swap a call, redirect a branch target, add a straight-line call
//!    at a method entry) without implementing the verifier.
//!
//! This unit stops at locating the `Code` attribute. [`MethodEdit`] finds a method by name and
//! descriptor and reports the attribute's offset/length plus the bytecode array's
//! offset/length, which is the anchor both approaches need. It does not rewrite bodies.
//!
//! # JVM smoke test
//!
//! The offline test suite parses real helper classes and re-validates every transformed class
//! with `ojbs-decomp`. It cannot prove that a JVM's verifier accepts the bytes: that needs a
//! running JVM with `-agentpath:ojbs_agent.dll` against 1.8.9, which is not available in this
//! unit-test environment. The parser round-trip is the strongest check that can run here.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;
use std::sync::Mutex;

use ojbs_decomp::classfile::{ClassFile, ConstantPool, CpEntry};

// ---------------------------------------------------------------- caps

/// Maximum number of rules a registry holds.
pub const MAX_RULES: usize = 64;
/// Largest class file a rule is allowed to see.
pub const MAX_CLASS_BYTES: usize = 64 << 20;
/// Largest class file a rule is allowed to produce.
pub const MAX_OUT_BYTES: usize = 64 << 20;
/// Maximum number of matching rules applied to one class.
pub const MAX_TRANSFORMS_PER_CLASS: usize = 4;

/// Distinct rule/class log keys kept before logging is suppressed.
const MAX_LOGGED_HITS: usize = 256;
/// Longest rule or class name stored in a log key.
const MAX_LOG_NAME: usize = 256;

const CP_UTF8: u8 = 1;
const CP_STRING: u8 = 8;

// ---------------------------------------------------------------- errors

/// Everything a rule or the pipeline can reject.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransformError {
    /// Class bytes are larger than the configured input cap.
    ClassTooLarge { len: usize, limit: usize },
    /// A rule produced more bytes than the configured output cap.
    OutputTooLarge { len: usize, limit: usize },
    /// The bytes are not a class file the parser accepts.
    MalformedClass { reason: String },
    /// The registry already holds [`MAX_RULES`] rules.
    TooManyRules { limit: usize },
    /// Two rules share a name; names are the log identity.
    DuplicateRule { name: String },
    /// A rule rejected its input.
    RuleFailed { rule: String, reason: String },
    /// No free constant-pool slot exists for a new Utf8 entry.
    ConstantPoolFull,
    /// A Utf8 constant does not fit the format's `u2` length.
    StringTooLong { len: usize },
    /// A configured rule name has no built-in implementation.
    UnknownRule { name: String },
}

impl TransformError {
    /// Stable short kind used to de-duplicate failure logs.
    pub fn kind(&self) -> &'static str {
        match self {
            TransformError::ClassTooLarge { .. } => "class-too-large",
            TransformError::OutputTooLarge { .. } => "output-too-large",
            TransformError::MalformedClass { .. } => "malformed-class",
            TransformError::TooManyRules { .. } => "too-many-rules",
            TransformError::DuplicateRule { .. } => "duplicate-rule",
            TransformError::RuleFailed { .. } => "rule-failed",
            TransformError::ConstantPoolFull => "constant-pool-full",
            TransformError::StringTooLong { .. } => "string-too-long",
            TransformError::UnknownRule { .. } => "unknown-rule",
        }
    }
}

impl fmt::Display for TransformError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TransformError::ClassTooLarge { len, limit } => {
                write!(f, "class is {len} bytes, limit is {limit}")
            }
            TransformError::OutputTooLarge { len, limit } => {
                write!(f, "transformed class is {len} bytes, limit is {limit}")
            }
            TransformError::MalformedClass { reason } => write!(f, "malformed class: {reason}"),
            TransformError::TooManyRules { limit } => {
                write!(f, "rule registry is full ({limit} rules max)")
            }
            TransformError::DuplicateRule { name } => {
                write!(f, "duplicate transform rule {name:?}")
            }
            TransformError::RuleFailed { rule, reason } => {
                write!(f, "transform rule {rule} failed: {reason}")
            }
            TransformError::ConstantPoolFull => {
                write!(f, "constant pool has no room for another Utf8 entry")
            }
            TransformError::StringTooLong { len } => write!(
                f,
                "string constant is {len} modified-UTF-8 bytes, limit is {}",
                u16::MAX
            ),
            TransformError::UnknownRule { name } => write!(
                f,
                "unknown transform rule {name:?} (known: noop, string:<from>=><to>)"
            ),
        }
    }
}

impl std::error::Error for TransformError {}

fn malformed(reason: impl fmt::Display) -> TransformError {
    TransformError::MalformedClass {
        reason: reason.to_string(),
    }
}

// ---------------------------------------------------------------- class identity

/// The class-level facts a rule may filter on.
///
/// `name` is the dotted name `ojbs-decomp` reports (`net.minecraft.client.Minecraft`);
/// `internal_name` is the JVM form (`net/minecraft/client/Minecraft`) used by agent options;
/// `descriptor` is `L<internal_name>;`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassInfo {
    pub name: String,
    pub internal_name: String,
    pub descriptor: String,
    pub super_name: Option<String>,
    pub major: u16,
    pub minor: u16,
    pub source_file: Option<String>,
}

impl ClassInfo {
    /// Parse and validate class bytes into the filter view.
    pub fn parse(bytes: &[u8]) -> Result<Self, TransformError> {
        if bytes.len() > MAX_CLASS_BYTES {
            return Err(TransformError::ClassTooLarge {
                len: bytes.len(),
                limit: MAX_CLASS_BYTES,
            });
        }
        let class = ClassFile::parse(bytes).map_err(malformed)?;
        Ok(Self::from_class(&class))
    }

    pub fn from_class(class: &ClassFile) -> Self {
        let internal_name = class.name.replace('.', "/");
        Self {
            name: class.name.clone(),
            descriptor: format!("L{internal_name};"),
            internal_name,
            super_name: class.super_name.clone(),
            major: class.major,
            minor: class.minor,
            source_file: class.source_file.clone(),
        }
    }

    /// Match an agent-style filter: `a/b/C` or `a.b.C` matches by internal-name prefix,
    /// `La/b/C;` matches by descriptor prefix. An empty filter matches everything.
    pub fn matches_filter(&self, filter: &str) -> bool {
        let filter = filter.trim();
        if filter.is_empty() {
            return true;
        }
        let normalized = filter.replace('.', "/");
        if normalized.starts_with('L') && normalized.ends_with(';') {
            self.descriptor.starts_with(&normalized)
        } else {
            self.internal_name.starts_with(&normalized) || self.descriptor.starts_with(&normalized)
        }
    }
}

// ---------------------------------------------------------------- rule trait

/// One bounded class-file edit.
///
/// `matches` is a cheap identity filter; `transform` receives the whole class and returns the
/// whole class. Returning the input unchanged means "no edit" and the pipeline keeps the
/// original bytes. Rules must be `Send + Sync`: the class hook runs on arbitrary JVM threads.
pub trait TransformRule: Send + Sync {
    /// Stable identity used in logs and duplicate detection.
    fn name(&self) -> &str;
    /// Whether this rule wants the class at all.
    fn matches(&self, class: &ClassInfo) -> bool;
    /// Apply the edit. `bytes` is a complete, already bounded class file.
    fn transform(&self, bytes: &[u8]) -> Result<Vec<u8>, TransformError>;
}

// ---------------------------------------------------------------- noop

/// Identity rule: matches everything, changes nothing. Useful to prove the pipeline returns
/// `None` for unchanged classes and to exercise registry caps in tests.
#[derive(Debug, Clone)]
pub struct NoopRule {
    name: String,
}

impl NoopRule {
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into() }
    }
}

impl Default for NoopRule {
    fn default() -> Self {
        Self::new("noop")
    }
}

impl TransformRule for NoopRule {
    fn name(&self) -> &str {
        &self.name
    }

    fn matches(&self, _class: &ClassInfo) -> bool {
        true
    }

    fn transform(&self, bytes: &[u8]) -> Result<Vec<u8>, TransformError> {
        Ok(bytes.to_vec())
    }
}

// ---------------------------------------------------------------- limits

/// Effective caps for a pipeline. Defaults are the module constants; tests and future
/// embedders can shrink them without touching global state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub max_rules: usize,
    pub max_class_bytes: usize,
    pub max_out_bytes: usize,
    pub max_transforms_per_class: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_rules: MAX_RULES,
            max_class_bytes: MAX_CLASS_BYTES,
            max_out_bytes: MAX_OUT_BYTES,
            max_transforms_per_class: MAX_TRANSFORMS_PER_CLASS,
        }
    }
}

// ---------------------------------------------------------------- registry

/// Ordered rule table. Order is application order: first registered, first applied.
pub struct RuleRegistry {
    rules: Vec<Box<dyn TransformRule>>,
    limits: Limits,
}

impl Default for RuleRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl RuleRegistry {
    pub fn new() -> Self {
        Self::with_limits(Limits::default())
    }

    pub fn with_limits(limits: Limits) -> Self {
        Self {
            rules: Vec::new(),
            limits,
        }
    }

    /// Add a rule after checking the cap and the name uniqueness invariant.
    pub fn register(&mut self, rule: Box<dyn TransformRule>) -> Result<(), TransformError> {
        if self.rules.len() >= self.limits.max_rules {
            return Err(TransformError::TooManyRules {
                limit: self.limits.max_rules,
            });
        }
        let name = rule.name().to_string();
        if name.is_empty() {
            return Err(TransformError::RuleFailed {
                rule: "<unnamed>".to_string(),
                reason: "rule name is empty".to_string(),
            });
        }
        if self.rules.iter().any(|existing| existing.name() == name) {
            return Err(TransformError::DuplicateRule { name });
        }
        self.rules.push(rule);
        Ok(())
    }

    pub fn rules(&self) -> &[Box<dyn TransformRule>] {
        &self.rules
    }

    pub fn len(&self) -> usize {
        self.rules.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }

    pub fn limits(&self) -> Limits {
        self.limits
    }
}

// ---------------------------------------------------------------- logging

#[derive(Default)]
struct HitLogState {
    keys: HashSet<String>,
    suppressed: u64,
}

/// Once-per-key log gate with a hard cap on the keys it remembers.
#[derive(Default)]
struct HitLog {
    state: Mutex<HitLogState>,
}

impl HitLog {
    /// True when this key has never been seen and there is room to remember it.
    fn note(&self, key: String) -> bool {
        let mut state = self.state.lock().unwrap_or_else(|poison| poison.into_inner());
        if state.keys.contains(&key) {
            return false;
        }
        if state.keys.len() >= MAX_LOGGED_HITS {
            state.suppressed = state.suppressed.saturating_add(1);
            return false;
        }
        state.keys.insert(key);
        true
    }

    fn contains(&self, key: &str) -> bool {
        self.state
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .keys
            .contains(key)
    }

    fn suppressed(&self) -> u64 {
        self.state
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .suppressed
    }
}

fn bounded_name(value: &str) -> String {
    if value.len() <= MAX_LOG_NAME {
        return value.to_string();
    }
    let mut end = MAX_LOG_NAME;
    while end > 0 && !value.is_char_boundary(end) {
        end -= 1;
    }
    value[..end].to_string()
}

fn hit_key(rule: &str, class: &str) -> String {
    format!("{}:{}", bounded_name(rule), bounded_name(class))
}

// ---------------------------------------------------------------- transformer

/// Applies a [`RuleRegistry`] to one class at a time.
pub struct Transformer {
    registry: RuleRegistry,
    log: HitLog,
}

impl Transformer {
    pub fn new(registry: RuleRegistry) -> Self {
        Self {
            registry,
            log: HitLog::default(),
        }
    }

    pub fn registry(&self) -> &RuleRegistry {
        &self.registry
    }

    /// Fail-closed entry point for the JVMTI hook: a rule error is logged once and the
    /// caller gets `None`, which means "keep the original bytes".
    pub fn transform(&self, class_name: &str, bytes: &[u8]) -> Option<Vec<u8>> {
        match self.transform_checked(class_name, bytes) {
            Ok(result) => result,
            Err(error) => {
                let key = format!(
                    "fail:{}:{}",
                    bounded_name(class_name),
                    error.kind()
                );
                if self.log.note(key) {
                    eprintln!(
                        "[ojbs-agent] transform failed class={} error={error}",
                        bounded_name(class_name)
                    );
                }
                None
            }
        }
    }

    /// Explicit-result entry point used by tests and by future non-VM callers.
    pub fn transform_checked(
        &self,
        _class_name: &str,
        bytes: &[u8],
    ) -> Result<Option<Vec<u8>>, TransformError> {
        if self.registry.is_empty() {
            return Ok(None);
        }
        let limits = self.registry.limits();
        if bytes.len() > limits.max_class_bytes {
            return Err(TransformError::ClassTooLarge {
                len: bytes.len(),
                limit: limits.max_class_bytes,
            });
        }
        let info = ClassInfo::parse(bytes)?;
        let mut current: Option<Vec<u8>> = None;
        let mut applied = 0usize;

        for rule in self.registry.rules() {
            if applied >= limits.max_transforms_per_class {
                break;
            }
            if !rule.matches(&info) {
                continue;
            }
            applied += 1;
            let input = current.as_deref().unwrap_or(bytes);
            let output = rule.transform(input).map_err(|error| TransformError::RuleFailed {
                rule: rule.name().to_string(),
                reason: error.to_string(),
            })?;
            if output.len() > limits.max_out_bytes {
                return Err(TransformError::OutputTooLarge {
                    len: output.len(),
                    limit: limits.max_out_bytes,
                });
            }
            if self.log.note(hit_key(rule.name(), &info.internal_name)) {
                eprintln!(
                    "[ojbs-agent] transform rule={} class={} in={} out={}",
                    bounded_name(rule.name()),
                    bounded_name(&info.internal_name),
                    input.len(),
                    output.len()
                );
            }
            if output != input {
                current = Some(output);
            }
        }

        Ok(current)
    }

    /// Whether a rule/class hit was recorded (the first hit is the one that logged).
    pub fn logged_hit(&self, rule: &str, class: &str) -> bool {
        self.log.contains(&hit_key(rule, class))
    }

    /// Number of distinct log keys dropped after [`MAX_LOGGED_HITS`].
    pub fn suppressed_logs(&self) -> u64 {
        self.log.suppressed()
    }
}

// ---------------------------------------------------------------- built-in rules

/// Replaces exact `String` constants in the constant pool.
///
/// This is the safe kind of patch: it changes a Utf8 payload (or points a `String` entry at a
/// different Utf8), never an instruction, a type, a branch or a frame. The stack map does not
/// change because no descriptor, method signature or verification type is touched unless the
/// caller replaces a string that is also used as a descriptor - the rule only rewrites Utf8
/// entries that are referenced exclusively by `String` entries when it edits in place, and
/// otherwise appends a fresh Utf8 entry, so descriptors and names keep their old entry.
///
/// Pool edit priority for each group of `String` entries sharing one Utf8:
/// 1. reuse an existing Utf8 constant that already spells `to`;
/// 2. otherwise, if the new string is not longer and the old Utf8 is referenced only by the
///    `String` entries being changed, rewrite that Utf8 in place;
/// 3. otherwise append a new Utf8 constant and retarget the `String` entries at it.
///
/// `constant_pool_count` is bumped only for case 3, and the class is re-parsed before it is
/// returned.
#[derive(Debug, Clone)]
pub struct StringConstantRule {
    name: String,
    from: String,
    to: String,
    class_filter: Option<String>,
}

impl StringConstantRule {
    pub fn new(name: impl Into<String>, from: impl Into<String>, to: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            from: from.into(),
            to: to.into(),
            class_filter: None,
        }
    }

    /// Restrict the rule to classes whose internal name (or descriptor) starts with this
    /// filter. Same syntax as the agent's `inspect=` option.
    pub fn with_class_filter(mut self, filter: impl Into<String>) -> Self {
        self.class_filter = Some(filter.into());
        self
    }
}

impl TransformRule for StringConstantRule {
    fn name(&self) -> &str {
        &self.name
    }

    fn matches(&self, class: &ClassInfo) -> bool {
        match &self.class_filter {
            Some(filter) => class.matches_filter(filter),
            None => true,
        }
    }

    fn transform(&self, bytes: &[u8]) -> Result<Vec<u8>, TransformError> {
        if self.from.is_empty() {
            return Err(TransformError::RuleFailed {
                rule: self.name.clone(),
                reason: "the string to replace is empty".to_string(),
            });
        }
        if self.from == self.to {
            return Ok(bytes.to_vec());
        }
        if bytes.len() > MAX_CLASS_BYTES {
            return Err(TransformError::ClassTooLarge {
                len: bytes.len(),
                limit: MAX_CLASS_BYTES,
            });
        }
        let class = ClassFile::parse(bytes).map_err(malformed)?;
        let raw = RawPool::parse(bytes)?;
        let encoded_new = encode_modified_utf8(&self.to);
        if encoded_new.len() > u16::MAX as usize {
            return Err(TransformError::StringTooLong {
                len: encoded_new.len(),
            });
        }

        // Group the String entries whose value is `from` by the Utf8 entry they share.
        let mut groups: BTreeMap<u16, Vec<u16>> = BTreeMap::new();
        for entry in &raw.entries {
            if entry.tag != CP_STRING {
                continue;
            }
            let Some(CpEntry::String(old_utf8)) = class.pool.get(entry.index) else {
                continue;
            };
            if class.pool.utf8(*old_utf8) == Some(self.from.as_str()) {
                groups.entry(*old_utf8).or_default().push(entry.index);
            }
        }
        if groups.is_empty() {
            return Ok(bytes.to_vec());
        }

        let refs = count_utf8_refs(&class.pool, raw.count);
        let existing_target = find_utf8(&class.pool, &raw, &self.to);
        let mut in_place: HashMap<u16, Vec<u8>> = HashMap::new();
        let mut retarget: HashMap<u16, u16> = HashMap::new();
        let mut appended: Option<u16> = None;

        for (old_utf8, string_entries) in &groups {
            if let Some(existing) = existing_target {
                for string_index in string_entries {
                    retarget.insert(*string_index, existing);
                }
                continue;
            }
            let old_len = raw.utf8_len(*old_utf8).ok_or_else(|| {
                malformed(format!("Utf8 constant #{old_utf8} is missing from the pool"))
            })? as usize;
            let only_these = refs.get(old_utf8).copied().unwrap_or(0) == string_entries.len();
            if encoded_new.len() <= old_len && only_these {
                in_place.insert(*old_utf8, encoded_new.clone());
                continue;
            }
            let target = match appended {
                Some(index) => index,
                None => {
                    if raw.count >= u16::MAX {
                        return Err(TransformError::ConstantPoolFull);
                    }
                    appended = Some(raw.count);
                    raw.count
                }
            };
            for string_index in string_entries {
                retarget.insert(*string_index, target);
            }
        }

        let new_count = if appended.is_some() {
            raw.count
                .checked_add(1)
                .ok_or(TransformError::ConstantPoolFull)?
        } else {
            raw.count
        };
        let added_bytes = if appended.is_some() {
            3usize.saturating_add(encoded_new.len())
        } else {
            0
        };
        let capacity = bytes
            .len()
            .checked_add(added_bytes)
            .ok_or(TransformError::OutputTooLarge {
                len: usize::MAX,
                limit: MAX_OUT_BYTES,
            })?;
        if capacity > MAX_OUT_BYTES {
            return Err(TransformError::OutputTooLarge {
                len: capacity,
                limit: MAX_OUT_BYTES,
            });
        }

        let mut out = Vec::with_capacity(capacity);
        out.extend_from_slice(&bytes[..raw.count_offset]);
        out.extend_from_slice(&new_count.to_be_bytes());
        for entry in &raw.entries {
            if entry.tag == CP_UTF8 {
                if let Some(encoded) = in_place.get(&entry.index) {
                    out.push(CP_UTF8);
                    out.extend_from_slice(&(encoded.len() as u16).to_be_bytes());
                    out.extend_from_slice(encoded);
                    continue;
                }
            }
            if entry.tag == CP_STRING {
                if let Some(target) = retarget.get(&entry.index) {
                    out.push(CP_STRING);
                    out.extend_from_slice(&target.to_be_bytes());
                    continue;
                }
            }
            out.extend_from_slice(&bytes[entry.offset..entry.end]);
        }
        if appended.is_some() {
            out.push(CP_UTF8);
            out.extend_from_slice(&(encoded_new.len() as u16).to_be_bytes());
            out.extend_from_slice(&encoded_new);
        }
        out.extend_from_slice(&bytes[raw.end..]);

        if out.len() > MAX_OUT_BYTES {
            return Err(TransformError::OutputTooLarge {
                len: out.len(),
                limit: MAX_OUT_BYTES,
            });
        }
        // A rule that produced a class the parser cannot read must not reach the JVM.
        ClassFile::parse(&out).map_err(malformed)?;
        Ok(out)
    }
}

/// Counts direct constant-pool references to every Utf8 entry.
fn count_utf8_refs(pool: &ConstantPool, count: u16) -> HashMap<u16, usize> {
    let mut refs: HashMap<u16, usize> = HashMap::new();
    let mut bump = |index: u16| {
        *refs.entry(index).or_insert(0) += 1;
    };
    for index in 1..count {
        match pool.get(index) {
            Some(CpEntry::Class(target))
            | Some(CpEntry::String(target))
            | Some(CpEntry::MethodType(target))
            | Some(CpEntry::Module(target))
            | Some(CpEntry::Package(target)) => bump(*target),
            Some(CpEntry::NameAndType(name, descriptor)) => {
                bump(*name);
                bump(*descriptor);
            }
            _ => {}
        }
    }
    refs
}

fn find_utf8(pool: &ConstantPool, raw: &RawPool, value: &str) -> Option<u16> {
    raw.entries
        .iter()
        .filter(|entry| entry.tag == CP_UTF8)
        .find(|entry| pool.utf8(entry.index) == Some(value))
        .map(|entry| entry.index)
}

// ---------------------------------------------------------------- modified UTF-8

/// Encodes a Rust string as JVM "modified UTF-8": NUL is `C0 80`, and supplementary
/// characters are written as CESU-8 surrogate pairs (no four-byte sequences).
pub fn encode_modified_utf8(value: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(value.len());
    for ch in value.chars() {
        let code = ch as u32;
        match code {
            0 => out.extend_from_slice(&[0xC0, 0x80]),
            1..=0x7F => out.push(code as u8),
            0x80..=0x7FF => {
                out.push(0xC0 | (code >> 6) as u8);
                out.push(0x80 | (code & 0x3F) as u8);
            }
            0x800..=0xFFFF => push_three(&mut out, code as u16),
            _ => {
                let value = code - 0x1_0000;
                let high = 0xD800 + (value >> 10) as u16;
                let low = 0xDC00 + (value & 0x3FF) as u16;
                push_three(&mut out, high);
                push_three(&mut out, low);
            }
        }
    }
    out
}

fn push_three(out: &mut Vec<u8>, unit: u16) {
    out.push(0xE0 | (unit >> 12) as u8);
    out.push(0x80 | ((unit >> 6) & 0x3F) as u8);
    out.push(0x80 | (unit & 0x3F) as u8);
}

// ---------------------------------------------------------------- raw class layout

/// One constant-pool entry as it sits in the file.
#[derive(Debug, Clone)]
struct RawPoolEntry {
    index: u16,
    tag: u8,
    offset: usize,
    end: usize,
    utf8_len: Option<u16>,
    string_index_offset: Option<usize>,
}

/// Constant-pool offsets only: the parsed [`ClassFile`] owns the semantics.
#[derive(Debug, Clone)]
struct RawPool {
    count_offset: usize,
    count: u16,
    entries: Vec<RawPoolEntry>,
    end: usize,
}

impl RawPool {
    fn parse(bytes: &[u8]) -> Result<Self, TransformError> {
        // magic(4) minor(2) major(2) then constant_pool_count.
        let count_offset = 8usize;
        let mut cursor = Cursor::new(bytes, count_offset);
        let count = cursor.u2()?;
        if count == 0 {
            return Err(malformed("constant pool count is zero"));
        }
        let mut entries = Vec::new();
        let mut index = 1usize;
        while index < count as usize {
            let offset = cursor.pos();
            let tag = cursor.u1()?;
            let mut entry = RawPoolEntry {
                index: index as u16,
                tag,
                offset,
                end: 0,
                utf8_len: None,
                string_index_offset: None,
            };
            let mut wide = false;
            match tag {
                CP_UTF8 => {
                    let len = cursor.u2()?;
                    entry.utf8_len = Some(len);
                    cursor.skip(len as usize)?;
                }
                3 | 4 => cursor.skip(4)?,
                5 | 6 => {
                    cursor.skip(8)?;
                    wide = true;
                }
                7 | 8 | 16 | 19 | 20 => {
                    if tag == CP_STRING {
                        entry.string_index_offset = Some(cursor.pos());
                    }
                    cursor.skip(2)?;
                }
                9 | 10 | 11 | 12 | 17 | 18 => cursor.skip(4)?,
                15 => cursor.skip(3)?,
                other => {
                    return Err(malformed(format!(
                        "unknown constant pool tag {other} at index {index}"
                    )))
                }
            }
            entry.end = cursor.pos();
            entries.push(entry);
            index += 1;
            if wide {
                index += 1;
                if index > count as usize {
                    return Err(malformed(format!(
                        "Long/Double entry at index {} overruns the constant pool",
                        index - 2
                    )));
                }
            }
        }
        Ok(Self {
            count_offset,
            count,
            entries,
            end: cursor.pos(),
        })
    }

    fn utf8_len(&self, index: u16) -> Option<u16> {
        self.entries
            .iter()
            .find(|entry| entry.index == index && entry.tag == CP_UTF8)
            .and_then(|entry| entry.utf8_len)
    }
}

// ---------------------------------------------------------------- byte cursor

struct Cursor<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    fn new(bytes: &'a [u8], pos: usize) -> Self {
        Self { bytes, pos }
    }

    fn pos(&self) -> usize {
        self.pos
    }

    fn remaining(&self) -> usize {
        self.bytes.len().saturating_sub(self.pos)
    }

    fn u1(&mut self) -> Result<u8, TransformError> {
        let value = *self.bytes.get(self.pos).ok_or_else(|| {
            malformed(format!("class file ends at offset {}", self.bytes.len()))
        })?;
        self.pos += 1;
        Ok(value)
    }

    fn u2(&mut self) -> Result<u16, TransformError> {
        let bytes = self.take(2)?;
        Ok(u16::from_be_bytes([bytes[0], bytes[1]]))
    }

    fn u4(&mut self) -> Result<u32, TransformError> {
        let bytes = self.take(4)?;
        Ok(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    fn take(&mut self, len: usize) -> Result<&'a [u8], TransformError> {
        let end = self.pos.checked_add(len).ok_or_else(|| {
            malformed(format!("length {len} overflows at offset {}", self.pos))
        })?;
        let slice = self.bytes.get(self.pos..end).ok_or_else(|| {
            malformed(format!(
                "need {len} bytes at offset {}, only {} remain",
                self.pos,
                self.remaining()
            ))
        })?;
        self.pos = end;
        Ok(slice)
    }

    fn skip(&mut self, len: usize) -> Result<(), TransformError> {
        self.take(len).map(|_| ())
    }
}

fn read_u4(bytes: &[u8], at: usize) -> Result<u32, TransformError> {
    let slice = bytes
        .get(at..at + 4)
        .ok_or_else(|| malformed(format!("missing u4 at offset {at}")))?;
    Ok(u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

// ---------------------------------------------------------------- method lookup

/// Location of one method's `Code` attribute inside a class file.
///
/// All offsets are absolute in the class bytes:
/// - `attribute_offset` points at the attribute's `attribute_name_index`;
/// - `body_offset` points at `max_stack`;
/// - `code_offset` points at the first bytecode;
/// - `code_length` is the bytecode array length.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MethodEdit {
    pub method_index: u16,
    pub attribute_offset: usize,
    pub attribute_length: u32,
    pub body_offset: usize,
    pub code_offset: usize,
    pub code_length: u32,
}

impl MethodEdit {
    /// Byte range of the bytecode array.
    pub fn code_range(&self) -> std::ops::Range<usize> {
        self.code_offset..self.code_offset + self.code_length as usize
    }

    /// Find `name` + `descriptor` and return its `Code` attribute. `Ok(None)` means the
    /// method exists without code (abstract/native) or does not exist at all.
    ///
    /// This is a locator, not a writer: see the module docs for everything a body patch
    /// still has to fix up (branch offsets, exception table, debug tables, StackMapTable).
    pub fn find(
        bytes: &[u8],
        name: &str,
        descriptor: &str,
    ) -> Result<Option<Self>, TransformError> {
        if bytes.len() > MAX_CLASS_BYTES {
            return Err(TransformError::ClassTooLarge {
                len: bytes.len(),
                limit: MAX_CLASS_BYTES,
            });
        }
        let class = ClassFile::parse(bytes).map_err(malformed)?;
        let raw = RawPool::parse(bytes)?;
        let mut cursor = Cursor::new(bytes, raw.end);
        cursor.u2()?; // access_flags
        cursor.u2()?; // this_class
        cursor.u2()?; // super_class
        let interfaces = cursor.u2()? as usize;
        cursor.skip(interfaces.checked_mul(2).ok_or_else(|| {
            malformed(format!("interface count {interfaces} overflows"))
        })?)?;
        skip_member_table(&mut cursor)?; // fields

        let method_count = cursor.u2()? as usize;
        let mut found: Option<Self> = None;
        for method_index in 0..method_count {
            cursor.u2()?; // access_flags
            let name_index = cursor.u2()?;
            let descriptor_index = cursor.u2()?;
            let is_target = class.pool.utf8(name_index) == Some(name)
                && class.pool.utf8(descriptor_index) == Some(descriptor);
            let attributes = cursor.u2()? as usize;
            for _ in 0..attributes {
                let attribute_offset = cursor.pos();
                let attribute_name = cursor.u2()?;
                let attribute_length_u32 = cursor.u4()?;
                let attribute_length = attribute_length_u32 as usize;
                let body_offset = cursor.pos();
                if attribute_length > cursor.remaining() {
                    return Err(malformed(format!(
                        "attribute at offset {attribute_offset} declares {attribute_length} bytes, only {} remain",
                        cursor.remaining()
                    )));
                }
                if is_target && class.pool.utf8(attribute_name) == Some("Code") {
                    if found.is_some() {
                        return Err(malformed(format!(
                            "method {name}{descriptor} has more than one Code attribute"
                        )));
                    }
                    if attribute_length < 8 {
                        return Err(malformed(format!(
                            "Code attribute of {name}{descriptor} is {attribute_length} bytes, needs at least 8"
                        )));
                    }
                    let code_length = read_u4(bytes, body_offset + 4)? as usize;
                    let needed = 8usize
                        .checked_add(code_length)
                        .ok_or_else(|| malformed("code_length overflows"))?;
                    if needed > attribute_length {
                        return Err(malformed(format!(
                            "Code attribute of {name}{descriptor} declares {code_length} bytecode bytes but only {} fit",
                            attribute_length - 8
                        )));
                    }
                    found = Some(Self {
                        method_index: method_index as u16,
                        attribute_offset,
                        attribute_length: attribute_length_u32,
                        body_offset,
                        code_offset: body_offset + 8,
                        code_length: code_length as u32,
                    });
                }
                cursor.skip(attribute_length)?;
            }
        }
        Ok(found)
    }
}

fn skip_member_table(cursor: &mut Cursor<'_>) -> Result<(), TransformError> {
    let count = cursor.u2()? as usize;
    for _ in 0..count {
        cursor.u2()?; // access_flags
        cursor.u2()?; // name_index
        cursor.u2()?; // descriptor_index
        skip_attributes(cursor)?;
    }
    Ok(())
}

fn skip_attributes(cursor: &mut Cursor<'_>) -> Result<(), TransformError> {
    let count = cursor.u2()? as usize;
    for _ in 0..count {
        cursor.u2()?; // attribute_name_index
        let length = cursor.u4()? as usize;
        cursor.skip(length)?;
    }
    Ok(())
}

// ---------------------------------------------------------------- built-in registry

/// Resolve `transform=` entries into a registry.
///
/// Accepted specs:
/// - `noop` - identity rule;
/// - `string:<from>=><to>` - exact String constant replacement.
///
/// Entries are applied in the order written. Unknown or malformed specs are an error; the
/// caller logs it once and runs without transforms.
pub fn build_registry(specs: &[String]) -> Result<RuleRegistry, TransformError> {
    let mut registry = RuleRegistry::new();
    for spec in specs {
        let spec = spec.trim();
        if spec.is_empty() {
            continue;
        }
        let rule: Box<dyn TransformRule> = if spec == "noop" {
            Box::new(NoopRule::default())
        } else if let Some(replacement) = spec.strip_prefix("string:") {
            let (from, to) = replacement.split_once("=>").ok_or_else(|| {
                TransformError::RuleFailed {
                    rule: "string".to_string(),
                    reason: format!("expected string:<from>=><to>, got {spec:?}"),
                }
            })?;
            if from.is_empty() {
                return Err(TransformError::RuleFailed {
                    rule: "string".to_string(),
                    reason: "the string to replace is empty".to_string(),
                });
            }
            Box::new(StringConstantRule::new(
                format!("string:{from}=>{to}"),
                from,
                to,
            ))
        } else {
            return Err(TransformError::UnknownRule {
                name: spec.to_string(),
            });
        };
        registry.register(rule)?;
    }
    Ok(registry)
}

// ---------------------------------------------------------------- tests

#[cfg(test)]
mod tests {
    use super::*;

    const BRAND: &str = "ojbs";
    const ON_FRAME: &str = "(Ljava/lang/Object;)V";

    fn helper_class() -> Vec<u8> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../java/ojbs-helper/out/OjbsHelper.class");
        std::fs::read(&path)
            .unwrap_or_else(|error| panic!("read fixture {}: {error}", path.display()))
    }

    fn pool_count(bytes: &[u8]) -> u16 {
        RawPool::parse(bytes).expect("raw pool").count
    }

    fn has_string(bytes: &[u8], value: &str) -> bool {
        let class = ClassFile::parse(bytes).expect("parse class");
        let raw = RawPool::parse(bytes).expect("raw pool");
        (1..raw.count).any(|index| class.pool.string_value(index) == Some(value))
    }

    fn transformer(rules: Vec<Box<dyn TransformRule>>) -> Transformer {
        let mut registry = RuleRegistry::new();
        for rule in rules {
            registry.register(rule).expect("register rule");
        }
        Transformer::new(registry)
    }

    /// Rule that returns fixed bytes regardless of input, for cap tests.
    struct FixedOutputRule {
        name: &'static str,
        output: Vec<u8>,
    }

    impl TransformRule for FixedOutputRule {
        fn name(&self) -> &str {
            self.name
        }
        fn matches(&self, _class: &ClassInfo) -> bool {
            true
        }
        fn transform(&self, _bytes: &[u8]) -> Result<Vec<u8>, TransformError> {
            Ok(self.output.clone())
        }
    }

    struct FailingRule;

    impl TransformRule for FailingRule {
        fn name(&self) -> &str {
            "failing"
        }
        fn matches(&self, _class: &ClassInfo) -> bool {
            true
        }
        fn transform(&self, _bytes: &[u8]) -> Result<Vec<u8>, TransformError> {
            Err(TransformError::RuleFailed {
                rule: "failing".to_string(),
                reason: "deliberate test failure".to_string(),
            })
        }
    }

    #[test]
    fn class_info_reports_names_and_filters() {
        let bytes = helper_class();
        let info = ClassInfo::parse(&bytes).expect("fixture parses");
        assert_eq!(info.internal_name, "OjbsHelper");
        assert_eq!(info.descriptor, "LOjbsHelper;");
        assert_eq!(info.major, 52, "1.8.9 helper classes are Java 8");
        assert!(info.matches_filter("Ojbs"));
        assert!(info.matches_filter("OjbsHelper"));
        assert!(info.matches_filter("LOjbsHelper;"));
        assert!(!info.matches_filter("OjbsScreen"));
        assert!(info.matches_filter(""));
    }

    #[test]
    fn string_rule_matches_class_filter() {
        let bytes = helper_class();
        let info = ClassInfo::parse(&bytes).expect("fixture parses");
        let hit = StringConstantRule::new("brand", BRAND, "OJBS");
        assert!(hit.matches(&info));
        let miss = StringConstantRule::new("brand", BRAND, "OJBS").with_class_filter("java/");
        assert!(!miss.matches(&info));
        let descriptor = StringConstantRule::new("brand", BRAND, "OJBS")
            .with_class_filter("LOjbsHelper;");
        assert!(descriptor.matches(&info));
    }

    #[test]
    fn string_rule_replaces_real_constant_in_place() {
        let bytes = helper_class();
        assert!(has_string(&bytes, BRAND));
        let before = pool_count(&bytes);
        let rule = StringConstantRule::new("brand", BRAND, "OJBS");
        let out = rule.transform(&bytes).expect("transform");
        assert_ne!(out, bytes);
        assert!(!has_string(&out, BRAND));
        assert!(has_string(&out, "OJBS"));
        assert!(
            has_string(&out, "[ojbs] onFrame arg is not ave: "),
            "unrelated constants survive"
        );
        assert_eq!(pool_count(&out), before, "equal-length rewrite stays in place");
        ClassFile::parse(&out).expect("output still parses");
    }

    #[test]
    fn string_rule_reuses_existing_utf8() {
        let bytes = helper_class();
        let before = pool_count(&bytes);
        let rule = StringConstantRule::new("brand-to-fps", BRAND, "fps");
        let out = rule.transform(&bytes).expect("transform");
        assert!(!has_string(&out, BRAND));
        assert!(has_string(&out, "fps"));
        assert_eq!(
            pool_count(&out),
            before,
            "an existing Utf8 constant is reused instead of appending"
        );
    }

    #[test]
    fn string_rule_appends_when_longer_and_is_idempotent() {
        let bytes = helper_class();
        let before = pool_count(&bytes);
        let rule = StringConstantRule::new("brand-long", BRAND, "ojbs-transformed-brand");
        let out = rule.transform(&bytes).expect("transform");
        assert!(has_string(&out, "ojbs-transformed-brand"));
        assert!(!has_string(&out, BRAND));
        assert_eq!(pool_count(&out), before + 1, "one new Utf8 constant");

        let again = rule.transform(&out).expect("second transform");
        assert_eq!(again, out, "the rule is idempotent once the constant is gone");
    }

    #[test]
    fn string_rule_without_match_is_unchanged() {
        let bytes = helper_class();
        let rule = StringConstantRule::new("absent", "not-a-real-constant", "x");
        assert_eq!(rule.transform(&bytes).expect("transform"), bytes);
    }

    #[test]
    fn string_rule_rejects_empty_source() {
        let bytes = helper_class();
        let rule = StringConstantRule::new("empty", "", "x");
        assert!(matches!(
            rule.transform(&bytes),
            Err(TransformError::RuleFailed { .. })
        ));
    }

    #[test]
    fn modified_utf8_round_trips() {
        for value in ["ojbs", "a\0b", "café", "surrogate \u{1F600} pair"] {
            let encoded = encode_modified_utf8(value);
            let decoded = ojbs_decomp::classfile::decode_modified_utf8(&encoded).expect("decode");
            assert_eq!(decoded, value);
        }
        assert_eq!(encode_modified_utf8("\0"), vec![0xC0, 0x80]);
        assert!(
            encode_modified_utf8("\u{1F600}").len() == 6,
            "supplementary characters are CESU-8 surrogate pairs"
        );
    }

    #[test]
    fn noop_rule_returns_none_through_transformer() {
        let t = transformer(vec![Box::new(NoopRule::default())]);
        let bytes = helper_class();
        assert_eq!(t.transform("OjbsHelper", &bytes), None);
        assert!(t.logged_hit("noop", "OjbsHelper"), "the match was logged");
        assert_eq!(t.registry().len(), 1);
        assert_eq!(t.suppressed_logs(), 0);
    }

    #[test]
    fn registry_enforces_caps_and_unique_names() {
        let mut registry = RuleRegistry::new();
        for index in 0..MAX_RULES {
            registry
                .register(Box::new(NoopRule::new(format!("noop-{index}"))))
                .expect("register within cap");
        }
        assert!(matches!(
            registry.register(Box::new(NoopRule::new("one-too-many"))),
            Err(TransformError::TooManyRules { .. })
        ));

        let mut duplicate = RuleRegistry::new();
        duplicate
            .register(Box::new(NoopRule::new("same")))
            .expect("first");
        assert!(matches!(
            duplicate.register(Box::new(NoopRule::new("same"))),
            Err(TransformError::DuplicateRule { .. })
        ));
    }

    #[test]
    fn limits_default_to_the_documented_caps() {
        let limits = Limits::default();
        assert_eq!(limits.max_rules, 64);
        assert_eq!(limits.max_class_bytes, 64 << 20);
        assert_eq!(limits.max_out_bytes, 64 << 20);
        assert_eq!(limits.max_transforms_per_class, 4);
    }

    #[test]
    fn oversized_input_fails_before_parsing() {
        let limits = Limits {
            max_class_bytes: 8,
            ..Limits::default()
        };
        let mut registry = RuleRegistry::with_limits(limits);
        registry.register(Box::new(NoopRule::default())).unwrap();
        let t = Transformer::new(registry);
        assert!(matches!(
            t.transform_checked("x", &[0u8; 9]),
            Err(TransformError::ClassTooLarge { .. })
        ));
        assert_eq!(t.transform("x", &[0u8; 9]), None, "fail closed");
    }

    #[test]
    fn oversized_output_is_rejected() {
        let limits = Limits {
            max_out_bytes: 4,
            ..Limits::default()
        };
        let mut registry = RuleRegistry::with_limits(limits);
        registry
            .register(Box::new(FixedOutputRule {
                name: "expand",
                output: vec![0u8; 5],
            }))
            .unwrap();
        let t = Transformer::new(registry);
        assert!(matches!(
            t.transform_checked("OjbsHelper", &helper_class()),
            Err(TransformError::OutputTooLarge { .. })
        ));
        assert_eq!(t.transform("OjbsHelper", &helper_class()), None);
    }

    #[test]
    fn malformed_class_fails_closed() {
        let t = transformer(vec![Box::new(NoopRule::default())]);
        assert!(matches!(
            t.transform_checked("bad", b"not a class"),
            Err(TransformError::MalformedClass { .. })
        ));
        assert_eq!(t.transform("bad", b"not a class"), None);
        assert!(
            t.logged_hit("fail", "bad") == false,
            "failure keys are not rule hits"
        );
    }

    #[test]
    fn failing_rule_fails_closed_and_logs_once() {
        let t = transformer(vec![Box::new(FailingRule)]);
        let bytes = helper_class();
        assert_eq!(t.transform("OjbsHelper", &bytes), None);
        assert_eq!(t.transform("OjbsHelper", &bytes), None);
        assert!(matches!(
            t.transform_checked("OjbsHelper", &bytes),
            Err(TransformError::RuleFailed { .. })
        ));
    }

    #[test]
    fn rules_apply_in_registry_order() {
        let bytes = helper_class();
        let first = transformer(vec![
            Box::new(StringConstantRule::new("a", BRAND, "alpha")),
            Box::new(StringConstantRule::new("b", "alpha", "beta")),
        ]);
        let out = first.transform("OjbsHelper", &bytes).expect("changed");
        assert!(has_string(&out, "beta"));
        assert!(!has_string(&out, "alpha"));

        let reversed = transformer(vec![
            Box::new(StringConstantRule::new("b", "alpha", "beta")),
            Box::new(StringConstantRule::new("a", BRAND, "alpha")),
        ]);
        let out = reversed.transform("OjbsHelper", &bytes).expect("changed");
        assert!(has_string(&out, "alpha"));
        assert!(!has_string(&out, "beta"));
    }

    #[test]
    fn transforms_per_class_are_capped() {
        let bytes = helper_class();
        let chain = [
            (BRAND, "a1"),
            ("a1", "a2"),
            ("a2", "a3"),
            ("a3", "a4"),
            ("a4", "a5"),
        ];
        let rules = chain
            .iter()
            .enumerate()
            .map(|(index, (from, to))| {
                Box::new(StringConstantRule::new(format!("r{index}"), *from, *to))
                    as Box<dyn TransformRule>
            })
            .collect();
        let t = transformer(rules);
        let out = t.transform("OjbsHelper", &bytes).expect("changed");
        assert!(has_string(&out, "a4"), "four transforms ran");
        assert!(!has_string(&out, "a5"), "the fifth was capped off");
    }

    #[test]
    fn hit_log_is_once_per_key_and_bounded() {
        let log = HitLog::default();
        assert!(log.note("rule:class".to_string()));
        assert!(!log.note("rule:class".to_string()));
        for index in 0..MAX_LOGGED_HITS {
            log.note(format!("key-{index}"));
        }
        assert!(!log.note("one-more".to_string()));
        assert!(log.suppressed() >= 1);
    }

    #[test]
    fn method_edit_finds_real_code_attribute() {
        let bytes = helper_class();
        let edit = MethodEdit::find(&bytes, "onFrame", ON_FRAME)
            .expect("method walk")
            .expect("onFrame exists");
        assert!(edit.code_length > 0);
        assert_eq!(edit.code_offset, edit.body_offset + 8);
        assert_eq!(
            edit.attribute_offset + 6 + edit.attribute_length as usize,
            edit.body_offset + edit.attribute_length as usize
        );
        let range = edit.code_range();
        assert_eq!(range.len(), edit.code_length as usize);
        assert!(range.end <= bytes.len());
        assert!(
            MethodEdit::find(&bytes, "noSuchMethod", "()V")
                .expect("method walk")
                .is_none()
        );
    }

    #[test]
    fn method_edit_rejects_malformed_class() {
        assert!(matches!(
            MethodEdit::find(b"not a class", "a", "()V"),
            Err(TransformError::MalformedClass { .. })
        ));
    }

    #[test]
    fn build_registry_parses_specs() {
        let registry = build_registry(&[
            "noop".to_string(),
            format!("string:{BRAND}=>OJBS"),
        ])
        .expect("registry");
        assert_eq!(registry.len(), 2);
        assert_eq!(registry.rules()[0].name(), "noop");
        assert_eq!(registry.rules()[1].name(), "string:ojbs=>OJBS");

        assert!(matches!(
            build_registry(&["nope".to_string()]),
            Err(TransformError::UnknownRule { .. })
        ));
        assert!(matches!(
            build_registry(&["string:no-arrow".to_string()]),
            Err(TransformError::RuleFailed { .. })
        ));
        assert!(build_registry(&[]).expect("empty registry").is_empty());
    }
}
