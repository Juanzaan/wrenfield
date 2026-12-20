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
//! | [`MAX_TRANSFORMS_PER_CLASS`] | 16 | the largest armed class (`ave`) carries 11 rules; still a fixed bound |
//! | [`MAX_PATCHES_PER_METHOD`] | 32 | one method gets a few body edits, never an unbounded chain |
//! | [`MAX_INSERT_BYTES`] | 4096 | inserted code is a hook, not a rewrite |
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
//! [`MethodEdit`] finds a method by name and descriptor and reports the attribute's
//! offset/length plus the bytecode array's offset/length. [`MethodPatcher`] builds on it with
//! the frame-preserving subset:
//!
//! - [`MethodPatcher::replace_instruction`] swaps one instruction for one of the same encoded
//!   length and stack effect (no offset moves, no branch target changes);
//! - [`MethodPatcher::redirect_invocation`] retargets an invoke by rewriting its
//!   constant-pool reference (or appending one), with an identical descriptor;
//! - [`MethodPatcher::insert_before_frame`] inserts straight-line, stack-neutral code at an
//!   existing `StackMapTable` frame boundary and re-encodes every relative offset after it.
//!
//! Every edit re-encodes the `Code` attribute (lengths, `max_stack`/`max_locals` from a
//! depth analysis), then re-parses the whole class with `ojbs-decomp` and runs
//! [`verify_body`]: branch/switch targets and exception endpoints must be instruction
//! starts, stack map frames must be strictly increasing and on instruction starts. An edit
//! that fails any check is dropped and the bytes are returned unchanged.
//!
//! # JVM smoke test
//!
//! The offline test suite parses real helper classes and re-validates every transformed class
//! with `ojbs-decomp`. It cannot prove that a JVM's verifier accepts the bytes: that needs a
//! running JVM with `-agentpath:ojbs_agent.dll` against 1.8.9, which is not available in this
//! unit-test environment. The parser round-trip plus the structural pass is the strongest
//! check that can run here.
//!
//! # Mixin-style rules
//!
//! `build_registry` keeps the original `noop`, `string:<from>=><to>` and
//! `redirect:<member>=<member>` specs and adds `mixin=` and `member=` (research 59, section 10).
//! In the agent option they ride the same `transform=` list, `|` separated:
//! `transform=mixin=ave#h()V:head:OjbsHooks.onFrame|member=ave#interface:ojbs/Bridge`.
//!
//! ## `mixin=` - one edit against one method
//!
//! ```text
//! mixin=<class>#<method><desc>:<point>:<callback>[:<options>]
//! mixin=<class>:<method>:<desc>:<point>:<callback>[:<options>]
//! ```
//!
//! `<point>` is the `@At` equivalent:
//!
//! | point | matches |
//! |---|---|
//! | `head` | offset 0, before the first instruction |
//! | `tail` | the last return instruction |
//! | `return` / `return:<n>` | every return, or the n-th (0-based) |
//! | `invoke:<owner>#<name><desc>` | an invoke of that member (`owner.name<desc>` also accepted) |
//! | `field:<owner>#<name>:<desc>[:get\|put]` | a field access (both directions by default) |
//! | `new:<type>` | a `new` of that type |
//! | `constant:"<text>"` / `constant:<int>` | a pushed String/int constant |
//!
//! `<owner>` and `<type>` accept the JVM form (`ave`) and the dotted form
//! (`net.minecraft.client.Minecraft`). An optional `<ordinal>` picks one match.
//!
//! `<callback>` is `<class>.<method>` or `<class>#<method>`. Its descriptor is **derived** from
//! the target and the mode, so the rule text stays short:
//!
//! | mode | callback descriptor |
//! |---|---|
//! | `inject` (default) | `(<target args>)V` |
//! | `inject` + `cancellable=true` (head only) | `(<target args>)Z` |
//! | `redirect` | the full stack shape of the redirected site |
//! | `return` | `(<target args><ret>)<ret>` |
//! | `arg` | `(<arg type>)<arg type>` |
//! | `constant` | `(<constant type>)<constant type>` |
//! | `overwrite` | `(<target args>)<ret>` |
//!
//! `this=true` prepends the receiver (`L<target class>;`) to the callback arguments.
//! `<options>` is a comma-separated `key=value` list, repeatable across segments:
//! `ordinal=<n>`, `mode=inject|redirect|return|arg|constant|overwrite`, `arg=<n>`,
//! `cancellable=true`, `this=true`.
//!
//! ## `member=` - schema additions
//!
//! ```text
//! member=<class>#field:<name>:<desc>[:static]
//! member=<class>#method:<name><desc>:<callback>[:static]
//! member=<class>#interface:<name>
//! ```
//!
//! A generated method loads its arguments, calls the static callback and returns its
//! result, so the callback descriptor must equal the method descriptor. Fields default to
//! private instance, methods to public static; `:static` makes a field static and a method
//! is always static.
//!
//! ## What each mode can do
//!
//! - `inject` inserts `[load args][invokestatic callback]` at every matched point. The
//!   callback only sees the target's arguments (plus `this` with `this=true`), never the
//!   operand stack, so the insertion is stack-neutral and needs no new frame. The exception
//!   is a cancellable head inject: the callback returns a boolean, and a true result returns
//!   the type's default value early. That one emits a forward branch and therefore a new
//!   full frame, which is only sound at `head` (the initial frame is known exactly); it is
//!   refused in a constructor and when a branch already targets offset 0.
//! - `redirect` rewrites INVOKE (virtual/special/static), FIELD get/put and NEW sites to a
//!   static callback whose descriptor matches the site's stack shape. `new` is matched and
//!   injectable but not redirectable: the JVM requires the `new` object to be initialized by
//!   its `<init>` call, and a factory returning an initialized object would fail the
//!   verifier at the following `invokespecial`. Redirect the constructor invoke instead.
//! - `return` (ModifyReturnValue) runs `callback(args..., value)` before every return and
//!   leaves its result on the stack.
//! - `arg` (ModifyArg) rewrites one argument of an invoke: arguments above it are parked in
//!   freshly allocated locals, the callback replaces the argument, then they are reloaded.
//! - `constant` (ModifyConstant) runs `callback(value)` right after the constant is pushed.
//! - `overwrite` replaces the whole method body with `[load args][invokestatic callback]
//!   [return]`, dropping the old code, exception table and stack map.
//!
//! `member=` appends to the interfaces, fields or methods table of one class (interface
//! merge, `@Unique` members, the class writer part of `@Overwrite`).
//!
//! ## Bounds
//!
//! Every matcher walks at most [`MAX_INSN_SCAN`] instructions, a rule produces at most
//! [`MAX_PATCHES_PER_METHOD`] sites per method and [`MAX_INSERT_BYTES`] inserted bytes per
//! method, and the pipeline caps above still apply. A point that matches nothing fails with
//! [`TransformError::PointNotMatched`] naming the rule; the hook then keeps the original
//! class bytes. A malformed class, an unknown point, a callback that cannot fit the site and
//! a redirect at `new` all fail the same way - nothing is ever half-applied.
//!
//! # Stage-wide units (`unit=`)
//!
//! Lunar registers a handful of ASM transformer units beside its Mixins; `unit=` ports the
//! ones that make sense in a 1.8.9 process (research 59, section 9):
//!
//! ```text
//! unit=random[:filter=<prefix>][:exclude=<prefix>][:callback=<class>#<method>()D][:impl=<class>]
//! unit=gl-guard[:filter=<prefix>][:exclude=<prefix>][:guard=<class>#<method>()V]
//! unit=gson-fix[:filter=<prefix>][:callback=<class>#<method>(L<class>;)C]
//! ```
//!
//! - `random` mirrors Lunar's `RandomRewriteTransform` (`pyfuxaiyslhtqy`, FINAL over
//!   `net/minecraft/client/`): every `invokestatic java/lang/Math.random()D` becomes
//!   `invokestatic JRandom.fastRandom()D`, and every no-arg
//!   `new java/util/Random; dup; invokespecial <init>()V` is retargeted to `new <impl>()`
//!   with the matching constructor. `<impl>` must extend `java/util/Random` and declare a
//!   no-arg constructor; the default is `ojbs/util/FastRandom`. `new Random(<seed>)` is left
//!   alone (Lunar only rewrites the no-arg form too).
//! - `gl-guard` mirrors Lunar's `GlAccessTransform` (`aoyiwoqayvvvwi`, INIT over
//!   `com/moonsworth/`): before every invoke whose owner starts with `org/lwjgl/opengl/GL`
//!   it inserts a stack-neutral `invokestatic <guard>` (default `ojbs/GlGuard#require()V`).
//!   Lunar's unit instead *replaces* the call with a `RuntimeException` throw because it runs
//!   in the no-context environment; a runtime guard keeps the decision where the context
//!   actually lives and stays frame-preserving.
//! - `gson-fix` mirrors Lunar's `JsonReaderMixin` (`kqjcunyzfrxxyf`, INIT on
//!   `com/google/gson/stream/JsonReader`): `readEscapeCharacter()C` is replaced with
//!   `invokestatic <callback>` (default
//!   `ojbs/GsonFix#readEscapeCharacter(Lcom/google/gson/stream/JsonReader;)C`), which returns
//!   the consumed character on an invalid escape instead of throwing. Lunar injects at the
//!   fifth `syntaxError` call and returns `buffer[pos - 1]`; a mid-method return changes the
//!   frame shape, so this port swaps the whole method for the callback and keeps the same
//!   observable contract.
//!
//! Lunar's `LwjglRelocationTransform` (`dntqhfbsogozcc`) is deliberately not ported: it
//! remaps `org/lwjgl/BufferUtils|PointerBuffer|CLongBuffer` to `org/lwjgl/actually3/*` only
//! inside Lunar's bundled LWJGL 3 modules (`nanovg`, `tinyfd`, `stb`, `system`, `opus`) and
//! rewires NanoVG's function provider. Minecraft 1.8.9 runs LWJGL 2.9.4, which ships none of
//! those packages, so the unit would match no class in this process. If the runtime ever
//! bundles that native stack, the port is an owner remap plus one `configGL` overwrite.
//!
//! Filters are prefix matches on the internal class name (the agent's usual `a/b/C` form);
//! `exclude` wins over `filter`, and a class outside the filter is returned unchanged. Every
//! method walk is bounded by [`MAX_INSN_SCAN`], every edit by the patcher caps, and a
//! malformed class or a rejected edit is a [`TransformError`] - never half-applied bytes.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::fmt;
use std::sync::{Mutex, OnceLock};

use ojbs_decomp::bytecode::{self, Insn, Operand};
use ojbs_decomp::classfile::{ClassFile, ConstantPool, CpEntry};

// ---------------------------------------------------------------- caps

/// Maximum number of rules a registry holds.
pub const MAX_RULES: usize = 64;
/// Largest class file a rule is allowed to see.
pub const MAX_CLASS_BYTES: usize = 64 << 20;
/// Largest class file a rule is allowed to produce.
pub const MAX_OUT_BYTES: usize = 64 << 20;
/// Maximum number of matching rules applied to one class.
pub const MAX_TRANSFORMS_PER_CLASS: usize = 16;
/// Maximum number of instructions one matcher or rule scans in one method.
///
/// A method's `code_length` is a `u2`, so no valid method can exceed this; the constant
/// exists so every scan has an explicit, checkable bound.
pub const MAX_INSN_SCAN: usize = 65535;

/// Distinct rule/class log keys kept before logging is suppressed.
const MAX_LOGGED_HITS: usize = 256;
/// Longest rule or class name stored in a log key.
const MAX_LOG_NAME: usize = 256;

const CP_UTF8: u8 = 1;
const CP_STRING: u8 = 8;

/// The authored Lunar 1.8.9 patch set, compiled into the agent so `rules=` has a default.
pub const EMBEDDED_LUNAR_RULES: &str = include_str!("../patches/lunar-v1_8.rules");

/// The callback host. Read only at arm time to check that a rule's
/// `ojbs.Hooks.<name>` callback is actually declared before the rule is armed.
const HELPER_HOOKS_SOURCE: &str = include_str!("../../../java/ojbs-helper/src/Hooks.java");

/// In-game Java helper sources, read only to validate rule targets at arm time
/// (interface merges must name a type the helper defines). Never written.
const HELPER_SOURCES: &[&str] = &[
    HELPER_HOOKS_SOURCE,
    include_str!("../../../java/ojbs-helper/src/OjbsHelper.java"),
    include_str!("../../../java/ojbs-helper/src/OjbsWorld.java"),
    include_str!("../../../java/ojbs-helper/src/OjbsScreen.java"),
    include_str!("../../../java/ojbs-helper/src/ojbs/ingame/Boot.java"),
];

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
    /// The named method does not exist in the class (or has no `Code` attribute).
    MethodNotFound { method: String },
    /// A body patch was rejected before it touched the bytes.
    PatchRejected { reason: String },
    /// One method already received [`MAX_PATCHES_PER_METHOD`] edits.
    TooManyPatches { limit: usize },
    /// One method body would grow past [`MAX_INSERT_BYTES`].
    InsertTooLarge { len: usize, limit: usize },
    /// The patched class did not survive the structural verification pass.
    VerifyFailed { reason: String },
    /// A mixin point matched nothing in the target method.
    PointNotMatched { rule: String, point: String },
    /// The callback shape does not fit the target or the mode.
    CallbackMismatch { rule: String, reason: String },
    /// A member the rule wanted to add already exists.
    MemberExists { rule: String, member: String },
    /// The opcode has no modelled operand-stack effect (reserved opcodes, or a
    /// subroutine form the depth analysis refuses to model).
    UnsupportedOpcode { opcode: u8, mnemonic: String },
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
            TransformError::MethodNotFound { .. } => "method-not-found",
            TransformError::PatchRejected { .. } => "patch-rejected",
            TransformError::TooManyPatches { .. } => "too-many-patches",
            TransformError::InsertTooLarge { .. } => "insert-too-large",
            TransformError::VerifyFailed { .. } => "verify-failed",
            TransformError::PointNotMatched { .. } => "point-not-matched",
            TransformError::CallbackMismatch { .. } => "callback-mismatch",
            TransformError::MemberExists { .. } => "member-exists",
            TransformError::UnsupportedOpcode { .. } => "unsupported-opcode",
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
                "unknown transform rule {name:?} (known: noop, string:<from>=><to>, redirect:<class>#<method><desc>=<class>#<method><desc>, mixin:<target>:<point>:<callback>, member=<class>#<kind>:..., unit=<name>[:key=value])"
            ),
            TransformError::MethodNotFound { method } => {
                write!(f, "method {method} not found (or has no Code attribute)")
            }
            TransformError::PatchRejected { reason } => write!(f, "patch rejected: {reason}"),
            TransformError::TooManyPatches { limit } => {
                write!(f, "method already received {limit} patches")
            }
            TransformError::InsertTooLarge { len, limit } => {
                write!(f, "insertion would grow the method to {len} extra bytes, limit is {limit}")
            }
            TransformError::VerifyFailed { reason } => {
                write!(f, "patched class failed verification: {reason}")
            }
            TransformError::PointNotMatched { rule, point } => {
                write!(f, "rule {rule} matched no {point} point")
            }
            TransformError::CallbackMismatch { rule, reason } => {
                write!(f, "rule {rule} callback does not fit: {reason}")
            }
            TransformError::MemberExists { rule, member } => {
                write!(f, "rule {rule}: member {member} already exists")
            }
            TransformError::UnsupportedOpcode { opcode, mnemonic } => {
                write!(f, "opcode {opcode:#04x} ({mnemonic}) is not supported")
            }
        }
    }
}

impl std::error::Error for TransformError {}

fn malformed(reason: impl fmt::Display) -> TransformError {
    TransformError::MalformedClass {
        reason: reason.to_string(),
    }
}

fn rejected(reason: impl fmt::Display) -> TransformError {
    TransformError::PatchRejected {
        reason: reason.to_string(),
    }
}

fn verify_failed(reason: impl fmt::Display) -> TransformError {
    TransformError::VerifyFailed {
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

    /// Cheap name-only pre-check run before the class is parsed. A rule that targets one
    /// class (or one prefix) overrides it so the JVM's other ten thousand classes are not
    /// parsed for nothing. The default accepts everything.
    fn may_match_name(&self, _internal_name: &str) -> bool {
        true
    }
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
        class_name: &str,
        bytes: &[u8],
    ) -> Result<Option<Vec<u8>>, TransformError> {
        if self.registry.is_empty() {
            return Ok(None);
        }
        // Name-only pre-filter: the hook sees every class in the JVM, and most rules
        // target exactly one notch class, so skip the parse when nothing can match.
        let internal_name = class_name.trim().replace('.', "/");
        if !internal_name.is_empty()
            && !self
                .registry
                .rules()
                .iter()
                .any(|rule| rule.may_match_name(&internal_name))
        {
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

    fn may_match_name(&self, internal_name: &str) -> bool {
        let Some(filter) = &self.class_filter else {
            return true;
        };
        let normalized = filter.replace('.', "/");
        if normalized.starts_with('L') && normalized.ends_with(';') {
            format!("L{internal_name};").starts_with(&normalized)
        } else {
            internal_name.starts_with(&normalized)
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

// ---------------------------------------------------------------- redirect rule

/// Redirects a class's invocations of one of its own methods to another method.
///
/// Config spec: `redirect=<class>#<method><descriptor>=<to-class>#<method><descriptor>`.
/// The rule matches exactly the class named on the left (internal name, dots
/// normalized) and rewrites every invocation of the left method found in any of
/// that class's methods, so a helper called from several places is redirected at
/// once. Both descriptors must be identical: the operand stack shape at the call
/// site cannot change, which is what keeps the `StackMapTable` valid. Each method
/// body is edited by [`MethodPatcher::redirect_invocation`] under its normal caps;
/// a failure leaves the whole rule without effect (the pipeline keeps the original
/// class and logs once).
#[derive(Debug, Clone)]
pub struct RedirectRule {
    name: String,
    from: MethodRef,
    to: MethodRef,
}

impl RedirectRule {
    pub fn new(from: MethodRef, to: MethodRef) -> Self {
        let name = format!("redirect:{from}={to}");
        Self { name, from, to }
    }

}

impl TransformRule for RedirectRule {
    fn name(&self) -> &str {
        &self.name
    }

    fn matches(&self, class: &ClassInfo) -> bool {
        class.internal_name == self.from.class
    }

    fn may_match_name(&self, internal_name: &str) -> bool {
        internal_name == self.from.class
    }

    fn transform(&self, bytes: &[u8]) -> Result<Vec<u8>, TransformError> {
        let class = ClassFile::parse(bytes).map_err(malformed)?;
        let own = class.internal_name();
        // Every method that invokes `from`, with the pool resolved once.
        let mut targets: Vec<(String, String)> = Vec::new();
        for method in &class.methods {
            let Some(code) = &method.code else {
                continue;
            };
            let hit = code.instructions.iter().any(|insn| {
                let Some(index) = invoke_operand_index(insn) else {
                    return false;
                };
                let Some((class_name, name, descriptor, kind)) = class.pool.member_ref(index)
                else {
                    return false;
                };
                kind != "field"
                    && class_name == self.from.class
                    && name == self.from.name
                    && descriptor == self.from.descriptor
            });
            if hit {
                targets.push((method.name.clone(), method.descriptor.clone()));
            }
        }
        // No call site is a miss, not a failure.
        if targets.is_empty() {
            return Ok(bytes.to_vec());
        }
        let mut current = bytes.to_vec();
        for (name, descriptor) in targets {
            let method = MethodRef {
                class: own.clone(),
                name,
                descriptor,
            };
            let mut patcher = MethodPatcher::new(&current, method)?;
            patcher.redirect_invocation(&self.from, &self.to)?;
            current = patcher.finish();
        }
        Ok(current)
    }
}

// ---------------------------------------------------------------- unit rules

/// One stage-wide pass ported from Lunar's Ichor ASM transformer units.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnitKind {
    /// `Math.random()` and no-arg `new Random()` rewritten to the fast RNG.
    Random,
    /// A runtime guard call inserted before every `org/lwjgl/opengl/GL*` invoke.
    GlGuard,
    /// `JsonReader.readEscapeCharacter()C` replaced with a tolerant callback.
    GsonFix,
}

impl UnitKind {
    fn parse(value: &str) -> Result<Self, TransformError> {
        Ok(match value {
            "random" | "random-rewrite" => UnitKind::Random,
            "gl-guard" | "gl" => UnitKind::GlGuard,
            "gson-fix" | "gson" => UnitKind::GsonFix,
            other => return Err(rejected(format!("unknown unit {other:?}"))),
        })
    }

    /// The class prefix Lunar's unit is registered for on 1.8.9.
    fn default_filter(self) -> &'static str {
        match self {
            UnitKind::Random => "net/minecraft/client/",
            UnitKind::GlGuard => "com/moonsworth/",
            UnitKind::GsonFix => "com/google/gson/stream/JsonReader",
        }
    }
}

/// One stage-wide pass - the `unit=` rule type.
///
/// The declarative form of Lunar's `pyfuxaiyslhtqy` (random rewrite),
/// `aoyiwoqayvvvwi` (GL access guard) and `kqjcunyzfrxxyf` (Gson escape tolerance).
/// Each rule matches a class by prefix, walks every method once (bounded by
/// [`MAX_INSN_SCAN`]) and edits the sites it finds; a class with no site is returned
/// unchanged. See the module docs for the grammar.
#[derive(Debug, Clone)]
pub struct UnitRule {
    name: String,
    kind: UnitKind,
    filters: Vec<String>,
    excludes: Vec<String>,
    random_callback: MethodRef,
    random_impl: String,
    gl_guard: MethodRef,
    gson_callback: MethodRef,
}

impl UnitRule {
    /// Parses the part after `unit=`: `<name>[:<key>=<value>...]`.
    pub fn parse(spec: &str) -> Result<Self, TransformError> {
        let segments = split_segments(spec)?;
        let mut cursor = SpecCursor::new(segments);
        let kind = UnitKind::parse(cursor.next("unit name")?.trim())?;
        let mut filters = Vec::new();
        let mut excludes = Vec::new();
        let mut random_callback = MethodRef::new("ojbs/util/JRandom", "fastRandom", "()D")?;
        let mut random_impl = "ojbs/util/FastRandom".to_string();
        let mut gl_guard = MethodRef::new("ojbs/GlGuard", "require", "()V")?;
        let mut gson_callback = MethodRef::new(
            "ojbs/GsonFix",
            "readEscapeCharacter",
            "(Lcom/google/gson/stream/JsonReader;)C",
        )?;
        while let Some(segment) = cursor.take() {
            if segment.is_empty() {
                continue;
            }
            let (key, value) = segment
                .split_once('=')
                .ok_or_else(|| rejected(format!("unit option {segment:?} is not key=value")))?;
            match key {
                "filter" => filters.push(normalize_prefix(value)?),
                "exclude" => excludes.push(normalize_prefix(value)?),
                "callback" => match kind {
                    UnitKind::Random => random_callback = MethodRef::parse(value)?,
                    UnitKind::GsonFix => gson_callback = MethodRef::parse(value)?,
                    UnitKind::GlGuard => {
                        return Err(rejected(
                            "gl-guard takes guard=<class>#<method>()V, not callback=",
                        ))
                    }
                },
                "impl" => {
                    if kind != UnitKind::Random {
                        return Err(rejected("impl= only applies to unit=random"));
                    }
                    random_impl = normalize_class(value);
                    if !is_internal_class_name(&random_impl) {
                        return Err(rejected(format!("invalid class name {value:?}")));
                    }
                }
                "guard" => {
                    if kind != UnitKind::GlGuard {
                        return Err(rejected("guard= only applies to unit=gl-guard"));
                    }
                    gl_guard = MethodRef::parse(value)?;
                }
                other => return Err(rejected(format!("unknown unit option {other:?}"))),
            }
        }
        if filters.is_empty() {
            filters.push(kind.default_filter().to_string());
        }
        match kind {
            UnitKind::Random if random_callback.descriptor != "()D" => {
                return Err(rejected("the random callback must be ()D"));
            }
            UnitKind::GlGuard if gl_guard.descriptor != "()V" => {
                return Err(rejected("the GL guard must be ()V"));
            }
            UnitKind::GsonFix if !gson_callback.descriptor.ends_with(")C") => {
                return Err(rejected("the Gson callback must return C"));
            }
            _ => {}
        }
        Ok(Self {
            name: format!("unit:{spec}"),
            kind,
            filters,
            excludes,
            random_callback,
            random_impl,
            gl_guard,
            gson_callback,
        })
    }

    fn matches_class(&self, class: &ClassInfo) -> bool {
        self.filters
            .iter()
            .any(|filter| class.matches_filter(filter))
            && !self
                .excludes
                .iter()
                .any(|filter| class.matches_filter(filter))
    }

    /// Rewrites `Math.random()` to the fast callback and no-arg `new Random()` to
    /// `new <impl>()`, in place.
    fn apply_random(&self, bytes: &[u8], class: &ClassFile) -> Result<Vec<u8>, TransformError> {
        let owner = class.internal_name();
        let mut current = bytes.to_vec();
        for (name, descriptor) in methods_with_code(class) {
            let method = MethodRef {
                class: owner.clone(),
                name,
                descriptor,
            };
            let body = load_body(&current, &method)?;
            check_scan_bound(&body.insns, &self.name)?;

            let mut math_sites = Vec::new();
            for insn in &body.insns {
                if insn.opcode != 0xB8 {
                    continue;
                }
                let Some(index) = invoke_operand_index(insn) else {
                    continue;
                };
                if body.class.pool.member_ref(index)
                    == Some(("java/lang/Math", "random", "()D", "method"))
                {
                    math_sites.push(insn.offset);
                }
            }

            let mut random_sites = Vec::new();
            for (index, insn) in body.insns.iter().enumerate() {
                if insn.opcode != 0xBB {
                    continue;
                }
                let Some(ty) = operand_index(insn)
                    .and_then(|index| body.class.pool.class_name(index))
                else {
                    continue;
                };
                if ty != "java/util/Random" {
                    continue;
                }
                let (Some(dup), Some(init)) =
                    (body.insns.get(index + 1), body.insns.get(index + 2))
                else {
                    continue;
                };
                if dup.opcode != 0x59 || init.opcode != 0xB7 {
                    continue;
                }
                let Some(init_index) = operand_index(init) else {
                    continue;
                };
                if body.class.pool.member_ref(init_index)
                    == Some(("java/util/Random", "<init>", "()V", "method"))
                {
                    random_sites.push(insn.offset);
                }
            }

            if math_sites.is_empty() && random_sites.is_empty() {
                continue; // no site: the common case for most classes
            }

            let raw = RawPool::parse(&current)?;
            let mut builder = PoolBuilder::new(&body.class.pool, raw.count);
            let math_target = if math_sites.is_empty() {
                None
            } else {
                let callback_class = builder.class(&self.random_callback.class)?;
                let nat = builder.name_and_type(
                    &self.random_callback.name,
                    &self.random_callback.descriptor,
                )?;
                Some(builder.method_ref(callback_class, nat, false)?)
            };
            let constructor = if random_sites.is_empty() {
                None
            } else {
                let impl_class = builder.class(&self.random_impl)?;
                let nat = builder.name_and_type("<init>", "()V")?;
                Some((impl_class, builder.method_ref(impl_class, nat, false)?))
            };
            let entries = builder.into_entries();
            current = append_pool(&current, &entries)?;

            let mut patcher = MethodPatcher::new(&current, method)?;
            if let Some(index) = math_target {
                let [high, low] = index.to_be_bytes();
                for at in math_sites {
                    patcher.replace_instruction(at, &[0xB8, high, low])?;
                }
            }
            if let Some((replacement, init)) = constructor {
                for at in random_sites {
                    patcher.retarget_constructor(at, replacement, init)?;
                }
            }
            current = patcher.finish();
        }
        Ok(current)
    }

    /// Inserts the runtime guard before every `org/lwjgl/opengl/GL*` invoke.
    fn apply_gl_guard(&self, bytes: &[u8], class: &ClassFile) -> Result<Vec<u8>, TransformError> {
        let owner = class.internal_name();
        let mut current = bytes.to_vec();
        for (name, descriptor) in methods_with_code(class) {
            let method = MethodRef {
                class: owner.clone(),
                name,
                descriptor,
            };
            let body = load_body(&current, &method)?;
            check_scan_bound(&body.insns, &self.name)?;
            let mut sites = Vec::new();
            for (index, insn) in body.insns.iter().enumerate() {
                if !is_invoke(insn.opcode) {
                    continue;
                }
                let Some(pool_index) = invoke_operand_index(insn) else {
                    continue;
                };
                let Some((call_owner, _, _, kind)) = body.class.pool.member_ref(pool_index)
                else {
                    continue;
                };
                if kind == "field" || !call_owner.starts_with("org/lwjgl/opengl/GL") {
                    continue;
                }
                // Idempotence: a call that is already guarded is left alone.
                if index > 0 && self.is_guard(&body.insns[index - 1], &body.class.pool) {
                    continue;
                }
                sites.push(insn.offset);
            }
            if sites.is_empty() {
                continue;
            }
            let raw = RawPool::parse(&current)?;
            let mut builder = PoolBuilder::new(&body.class.pool, raw.count);
            let guard_class = builder.class(&self.gl_guard.class)?;
            let nat = builder.name_and_type(&self.gl_guard.name, &self.gl_guard.descriptor)?;
            let guard = builder.method_ref(guard_class, nat, false)?;
            let entries = builder.into_entries();
            current = append_pool(&current, &entries)?;
            let [high, low] = guard.to_be_bytes();
            let code = vec![0xB8, high, low];
            let insertions: Vec<(u32, Vec<u8>, u16)> = sites
                .into_iter()
                .map(|at| (at, code.clone(), 0u16))
                .collect();
            let mut patcher = MethodPatcher::new(&current, method)?;
            patcher.insert_many(&insertions)?;
            current = patcher.finish();
        }
        Ok(current)
    }

    fn is_guard(&self, insn: &Insn, pool: &ConstantPool) -> bool {
        if !is_invoke(insn.opcode) {
            return false;
        }
        let Some(index) = invoke_operand_index(insn) else {
            return false;
        };
        matches!(
            pool.member_ref(index),
            Some((class, name, descriptor, _))
                if class == self.gl_guard.class
                    && name == self.gl_guard.name
                    && descriptor == self.gl_guard.descriptor
        )
    }

    /// Replaces `readEscapeCharacter()C` with the tolerant callback.
    fn apply_gson_fix(&self, bytes: &[u8], class: &ClassFile) -> Result<Vec<u8>, TransformError> {
        let owner = class.internal_name();
        let Some(method) = class.method("readEscapeCharacter", "()C") else {
            return Ok(bytes.to_vec()); // optional patch: nothing to fix in this class
        };
        if method.code.is_none() {
            return Ok(bytes.to_vec());
        }
        let expected = format!("(L{owner};)C");
        if self.gson_callback.descriptor != expected {
            return Err(TransformError::CallbackMismatch {
                rule: self.name.clone(),
                reason: format!(
                    "callback descriptor {} does not take the receiver {expected}",
                    self.gson_callback.descriptor
                ),
            });
        }
        let target = MethodRef {
            class: owner,
            name: "readEscapeCharacter".to_string(),
            descriptor: "()C".to_string(),
        };
        check_scan_bound(&load_body(bytes, &target)?.insns, &self.name)?;
        let (out, callback) = append_callback(bytes, &self.gson_callback)?;
        let mut patcher = MethodPatcher::new(&out, target)?;
        patcher.overwrite_with_callback(callback, true)?;
        Ok(patcher.finish())
    }
}

impl TransformRule for UnitRule {
    fn name(&self) -> &str {
        &self.name
    }

    fn matches(&self, class: &ClassInfo) -> bool {
        self.matches_class(class)
    }

    /// Same filter test on the raw name, before the class is parsed.
    fn may_match_name(&self, internal_name: &str) -> bool {
        self.filters
            .iter()
            .any(|filter| internal_name.starts_with(filter.as_str()))
            && !self
                .excludes
                .iter()
                .any(|filter| internal_name.starts_with(filter.as_str()))
    }

    fn transform(&self, bytes: &[u8]) -> Result<Vec<u8>, TransformError> {
        if bytes.len() > MAX_CLASS_BYTES {
            return Err(TransformError::ClassTooLarge {
                len: bytes.len(),
                limit: MAX_CLASS_BYTES,
            });
        }
        let class = ClassFile::parse(bytes).map_err(malformed)?;
        if !self.matches_class(&ClassInfo::from_class(&class)) {
            return Ok(bytes.to_vec());
        }
        match self.kind {
            UnitKind::Random => self.apply_random(bytes, &class),
            UnitKind::GlGuard => self.apply_gl_guard(bytes, &class),
            UnitKind::GsonFix => self.apply_gson_fix(bytes, &class),
        }
    }
}

/// Every method of a class that carries code, as `(name, descriptor)`.
fn methods_with_code(class: &ClassFile) -> Vec<(String, String)> {
    class
        .methods
        .iter()
        .filter(|method| method.code.is_some())
        .map(|method| (method.name.clone(), method.descriptor.clone()))
        .collect()
}

/// Enforces the per-method instruction cap shared by every unit pass.
fn check_scan_bound(insns: &[Insn], rule: &str) -> Result<(), TransformError> {
    if insns.len() > MAX_INSN_SCAN {
        return Err(TransformError::RuleFailed {
            rule: rule.to_string(),
            reason: format!(
                "method has {} instructions, scan cap is {MAX_INSN_SCAN}",
                insns.len()
            ),
        });
    }
    Ok(())
}

/// Normalizes a class-name prefix from config text (dots to slashes) and checks it.
fn normalize_prefix(value: &str) -> Result<String, TransformError> {
    let prefix = normalize_class(value);
    if prefix.is_empty() || prefix.starts_with('/') || prefix.bytes().any(|b| b <= b' ' || b == 0) {
        return Err(rejected(format!("invalid class prefix {value:?}")));
    }
    Ok(prefix)
}

// ---------------------------------------------------------------- injection points

/// Normalizes a class name from config text to the JVM's internal form.
fn normalize_class(value: &str) -> String {
    value.trim().replace('.', "/")
}

/// A symbolic field reference: internal class name, member name, descriptor.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MemberRef {
    pub class: String,
    pub name: String,
    pub descriptor: String,
}

impl MemberRef {
    /// Builds a reference after validating the class and member names; the descriptor is
    /// validated by the caller (field type or method descriptor).
    pub fn new(
        class: impl Into<String>,
        name: impl Into<String>,
        descriptor: impl Into<String>,
    ) -> Result<Self, TransformError> {
        let class = normalize_class(&class.into());
        let name = name.into();
        let descriptor = descriptor.into();
        if !is_internal_class_name(&class) {
            return Err(rejected(format!("invalid class name {class:?}")));
        }
        if !is_member_name(&name) {
            return Err(rejected(format!("invalid member name {name:?}")));
        }
        if descriptor.is_empty() {
            return Err(rejected("member descriptor is empty"));
        }
        Ok(Self {
            class,
            name,
            descriptor,
        })
    }

    /// Parses the method-member form `owner#name<desc>` or `owner.name<desc>`.
    fn parse_method(spec: &str) -> Result<Self, TransformError> {
        let (owner, rest) = split_owner(spec)?;
        let open = rest.find('(').ok_or_else(|| {
            rejected(format!("expected <name><descriptor> after the owner, got {rest:?}"))
        })?;
        let descriptor = &rest[open..];
        if !is_method_descriptor(descriptor) {
            return Err(rejected(format!("invalid method descriptor {descriptor:?}")));
        }
        Self::new(owner, &rest[..open], descriptor)
    }
}

impl fmt::Display for MemberRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.descriptor.starts_with('(') {
            write!(f, "{}#{}{}", self.class, self.name, self.descriptor)
        } else {
            write!(f, "{}#{}:{}", self.class, self.name, self.descriptor)
        }
    }
}

/// Splits `owner#rest` or `owner.name<desc>` into owner and the remainder.
fn split_owner(spec: &str) -> Result<(&str, &str), TransformError> {    let spec = spec.trim();
    if let Some((owner, rest)) = spec.split_once('#') {
        return Ok((owner, rest));
    }
    let open = spec.find('(').unwrap_or(spec.len());
    let (owner, _) = spec[..open]
        .rsplit_once('.')
        .ok_or_else(|| rejected(format!("expected <owner>#<name>, got {spec:?}")))?;
    Ok((owner, &spec[owner.len() + 1..]))
}

/// Splits a field-member form `owner#name` or `owner.name`.
fn split_member(spec: &str) -> Result<(String, String), TransformError> {
    let spec = spec.trim();
    let (owner, name) = if let Some((owner, name)) = spec.split_once('#') {
        (owner, name)
    } else {
        spec.rsplit_once('.')
            .ok_or_else(|| rejected(format!("expected <owner>#<name>, got {spec:?}")))?
    };
    let owner = normalize_class(owner);
    if !is_internal_class_name(&owner) || !is_member_name(name) {
        return Err(rejected(format!("invalid member reference {spec:?}")));
    }
    Ok((owner, name.to_string()))
}

/// Which field access direction a `field:` point matches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldAccess {
    Any,
    Get,
    Put,
}

impl FieldAccess {
    fn matches(self, opcode: u8) -> bool {
        match self {
            FieldAccess::Any => is_field_op(opcode),
            FieldAccess::Get => matches!(opcode, 0xB2 | 0xB4),
            FieldAccess::Put => matches!(opcode, 0xB3 | 0xB5),
        }
    }

    fn text(self) -> &'static str {
        match self {
            FieldAccess::Any => "",
            FieldAccess::Get => ":get",
            FieldAccess::Put => ":put",
        }
    }
}

/// A pushed constant a `constant:` point matches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConstantValue {
    Int(i32),
    String(String),
}

impl ConstantValue {
    fn text(&self) -> String {
        match self {
            ConstantValue::Int(value) => value.to_string(),
            ConstantValue::String(value) => format!("{value:?}"),
        }
    }
}

fn is_return_opcode(opcode: u8) -> bool {
    matches!(opcode, 0xAC..=0xB1)
}

/// One `@At` equivalent: where in a method a rule lands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InjectionPoint {
    Head,
    Tail,
    Return {
        ordinal: Option<usize>,
    },
    Invoke {
        target: MemberRef,
        ordinal: Option<usize>,
    },
    Field {
        target: MemberRef,
        access: FieldAccess,
        ordinal: Option<usize>,
    },
    New {
        ty: String,
        ordinal: Option<usize>,
    },
    Constant {
        value: ConstantValue,
        ordinal: Option<usize>,
    },
}

impl InjectionPoint {
    fn ordinal(&self) -> Option<usize> {
        match self {
            InjectionPoint::Head | InjectionPoint::Tail => None,
            InjectionPoint::Return { ordinal }
            | InjectionPoint::Invoke { ordinal, .. }
            | InjectionPoint::Field { ordinal, .. }
            | InjectionPoint::New { ordinal, .. }
            | InjectionPoint::Constant { ordinal, .. } => *ordinal,
        }
    }

    fn set_ordinal(&mut self, value: Option<usize>) -> Result<(), TransformError> {
        match self {
            InjectionPoint::Return { ordinal }
            | InjectionPoint::Invoke { ordinal, .. }
            | InjectionPoint::Field { ordinal, .. }
            | InjectionPoint::New { ordinal, .. }
            | InjectionPoint::Constant { ordinal, .. } => {
                *ordinal = value;
                Ok(())
            }
            InjectionPoint::Head | InjectionPoint::Tail => {
                if value.is_some() {
                    return Err(rejected(format!(
                        "{} does not take an ordinal",
                        self.text()
                    )));
                }
                Ok(())
            }
        }
    }

    fn text(&self) -> String {
        match self {
            InjectionPoint::Head => "head".to_string(),
            InjectionPoint::Tail => "tail".to_string(),
            InjectionPoint::Return { ordinal } => match ordinal {
                Some(value) => format!("return:{value}"),
                None => "return".to_string(),
            },
            InjectionPoint::Invoke { target, ordinal } => format!(
                "invoke:{target}{}",
                ordinal.map(|n| format!(":{n}")).unwrap_or_default()
            ),
            InjectionPoint::Field {
                target,
                access,
                ordinal,
            } => format!(
                "field:{target}{}{}",
                access.text(),
                ordinal.map(|n| format!(":{n}")).unwrap_or_default()
            ),
            InjectionPoint::New { ty, ordinal } => format!(
                "new:{ty}{}",
                ordinal.map(|n| format!(":{n}")).unwrap_or_default()
            ),
            InjectionPoint::Constant { value, ordinal } => format!(
                "constant:{}{}",
                value.text(),
                ordinal.map(|n| format!(":{n}")).unwrap_or_default()
            ),
        }
    }

    /// Every instruction offset this point matches, after the ordinal filter.
    ///
    /// Bounded: the instruction list is capped at [`MAX_INSN_SCAN`] and the walk is one
    /// pass over it. `rule` only feeds the error text.
    pub fn match_offsets(
        &self,
        insns: &[Insn],
        pool: &ConstantPool,
        rule: &str,
    ) -> Result<Vec<u32>, TransformError> {
        if insns.len() > MAX_INSN_SCAN {
            return Err(TransformError::RuleFailed {
                rule: rule.to_string(),
                reason: format!(
                    "method has {} instructions, scan cap is {MAX_INSN_SCAN}",
                    insns.len()
                ),
            });
        }
        let mut hits: Vec<u32> = Vec::new();
        match self {
            InjectionPoint::Head => {
                if let Some(first) = insns.first() {
                    hits.push(first.offset);
                }
            }
            InjectionPoint::Tail => {
                if let Some(last) = insns.iter().rev().find(|insn| is_return_opcode(insn.opcode)) {
                    hits.push(last.offset);
                }
            }
            InjectionPoint::Return { .. } => {
                for insn in insns {
                    if is_return_opcode(insn.opcode) {
                        hits.push(insn.offset);
                    }
                }
            }
            InjectionPoint::Invoke { target, .. } => {
                for insn in insns {
                    let Some(index) = invoke_operand_index(insn) else {
                        continue;
                    };
                    let Some((class, name, descriptor, kind)) = pool.member_ref(index) else {
                        continue;
                    };
                    if kind != "field"
                        && class == target.class
                        && name == target.name
                        && descriptor == target.descriptor
                    {
                        hits.push(insn.offset);
                    }
                }
            }
            InjectionPoint::Field { target, access, .. } => {
                for insn in insns {
                    if !access.matches(insn.opcode) {
                        continue;
                    }
                    let Some(index) = operand_index(insn) else {
                        continue;
                    };
                    let Some((class, name, descriptor, kind)) = pool.member_ref(index) else {
                        continue;
                    };
                    if kind == "field"
                        && class == target.class
                        && name == target.name
                        && descriptor == target.descriptor
                    {
                        hits.push(insn.offset);
                    }
                }
            }
            InjectionPoint::New { ty, .. } => {
                for insn in insns {
                    if insn.opcode != 0xBB {
                        continue;
                    }
                    let Some(index) = operand_index(insn) else {
                        continue;
                    };
                    if pool.class_name(index) == Some(ty.as_str()) {
                        hits.push(insn.offset);
                    }
                }
            }
            InjectionPoint::Constant { value, .. } => {
                for insn in insns {
                    if constant_matches(insn, pool, value) {
                        hits.push(insn.offset);
                    }
                }
            }
        }
        if let Some(ordinal) = self.ordinal() {
            hits = hits.get(ordinal).copied().into_iter().collect();
        }
        Ok(hits)
    }
}

/// Whether one instruction pushes the constant a `constant:` point names.
fn constant_matches(insn: &Insn, pool: &ConstantPool, value: &ConstantValue) -> bool {
    match value {
        ConstantValue::String(text) => {
            if !matches!(insn.opcode, 0x12 | 0x13) {
                return false;
            }
            operand_index(insn).and_then(|index| pool.string_value(index)) == Some(text.as_str())
        }
        ConstantValue::Int(number) => match insn.opcode {
            0x12 | 0x13 => {
                operand_index(insn).and_then(|index| match pool.get(index) {
                    Some(CpEntry::Integer(value)) => Some(*value),
                    _ => None,
                }) == Some(*number)
            }
            0x02 => *number == -1,
            0x03..=0x08 => *number == (insn.opcode - 0x03) as i32,
            0x10 => matches!(insn.operand, Operand::S1(value) if value as i32 == *number),
            0x11 => matches!(insn.operand, Operand::S2(value) if value as i32 == *number),
            _ => false,
        },
    }
}

/// The constant a matched instruction pushes: `I`, `J`, `F`, `D` or `Ljava/lang/String;`.
fn constant_type(insn: &Insn, pool: &ConstantPool) -> Option<&'static str> {
    if matches!(insn.opcode, 0x12 | 0x13) {
        return match pool.get(operand_index(insn)?)? {
            CpEntry::Integer(_) => Some("I"),
            CpEntry::String(_) => Some("Ljava/lang/String;"),
            _ => None,
        };
    }
    match insn.opcode {
        0x02..=0x08 | 0x10 | 0x11 => Some("I"),
        _ => None,
    }
}

// ---------------------------------------------------------------- mixin rule

/// What a `mixin=` rule does at its matched points.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MixinMode {
    Inject,
    Redirect,
    Return,
    Arg,
    Constant,
    Overwrite,
}

impl MixinMode {
    fn parse(value: &str) -> Result<Self, TransformError> {
        Ok(match value {
            "inject" => MixinMode::Inject,
            "redirect" => MixinMode::Redirect,
            "return" | "modify-return" => MixinMode::Return,
            "arg" | "modify-arg" => MixinMode::Arg,
            "constant" | "modify-constant" => MixinMode::Constant,
            "overwrite" => MixinMode::Overwrite,
            other => return Err(rejected(format!("unknown mixin mode {other:?}"))),
        })
    }
}

/// A static callback named by a rule; the descriptor is derived when the rule runs.
#[derive(Debug, Clone, PartialEq, Eq)]
struct CallbackRef {
    class: String,
    name: String,
}

impl CallbackRef {
    fn parse(spec: &str) -> Result<Self, TransformError> {
        let spec = spec.trim();
        let (class, name) = spec
            .rsplit_once('#')
            .or_else(|| spec.rsplit_once('.'))
            .ok_or_else(|| rejected(format!("expected a callback as <class>.<method>, got {spec:?}")))?;
        let class = normalize_class(class);
        if !is_internal_class_name(&class) {
            return Err(rejected(format!("invalid callback class {class:?}")));
        }
        if !is_member_name(name) {
            return Err(rejected(format!("invalid callback method {name:?}")));
        }
        Ok(Self {
            class,
            name: name.to_string(),
        })
    }

    fn method(&self, descriptor: String) -> MethodRef {
        MethodRef {
            class: self.class.clone(),
            name: self.name.clone(),
            descriptor,
        }
    }
}

/// One declarative method edit - the `mixin=` rule type.
///
/// See the module docs for the grammar and what each mode emits. All work is bounded by
/// the pipeline caps and [`MAX_INSN_SCAN`]; a point that matches nothing or a callback
/// that cannot fit the site fails the whole rule, leaving the class unchanged.
#[derive(Debug, Clone)]
pub struct MixinRule {
    name: String,
    target: MethodRef,
    point: InjectionPoint,
    callback: CallbackRef,
    mode: MixinMode,
    this: bool,
    cancellable: bool,
    arg_index: Option<usize>,
}

impl MixinRule {
    /// Parses `<class>#<method><desc>:<point>:<callback>[:<options>]`.
    pub fn parse(spec: &str) -> Result<Self, TransformError> {
        let segments = split_segments(spec)?;
        let mut cursor = SpecCursor::new(segments);
        let first = cursor.next("target method")?;
        // `class#method<desc>`, or the `class:method:<desc>` spelling from the docs.
        let target = if first.contains('#') || first.contains('(') {
            MethodRef::parse(first)?
        } else if cursor
            .peek()
            .map(|segment| !segment.contains('(') && is_member_name(segment))
            .unwrap_or(false)
            && cursor
                .peek_at(1)
                .map(|segment| segment.starts_with('('))
                .unwrap_or(false)
        {
            let name = cursor.next("method name")?;
            let descriptor = cursor.next("method descriptor")?;
            MethodRef::parse(&format!("{first}#{name}{descriptor}"))?
        } else {
            return Err(rejected(format!(
                "expected <class>#<method><desc>, got {first:?}"
            )));
        };
        let kind = cursor.next("injection point")?;
        let mut point = match kind {
            "head" => InjectionPoint::Head,
            "tail" => InjectionPoint::Tail,
            "return" => InjectionPoint::Return {
                ordinal: cursor.take_usize(),
            },
            "invoke" => InjectionPoint::Invoke {
                target: MemberRef::parse_method(cursor.next("invoke member")?)?,
                ordinal: cursor.take_usize(),
            },
            "field" => {
                let (class, name) = split_member(cursor.next("field member")?)?;
                let descriptor = cursor.next("field descriptor")?;
                let mut at = 0usize;
                if !parse_field_type(descriptor.as_bytes(), &mut at) || at != descriptor.len() {
                    return Err(rejected(format!(
                        "invalid field descriptor {descriptor:?}"
                    )));
                }
                let access = match cursor.peek() {
                    Some("get") => {
                        cursor.take();
                        FieldAccess::Get
                    }
                    Some("put") => {
                        cursor.take();
                        FieldAccess::Put
                    }
                    _ => FieldAccess::Any,
                };
                InjectionPoint::Field {
                    target: MemberRef::new(class, name, descriptor)?,
                    access,
                    ordinal: cursor.take_usize(),
                }
            }
            "new" => InjectionPoint::New {
                ty: normalize_class(cursor.next("new type")?),
                ordinal: cursor.take_usize(),
            },
            "constant" => {
                let text = cursor.next("constant value")?;
                let value = match text.strip_prefix('"').and_then(|rest| rest.strip_suffix('"')) {
                    Some(inner) => ConstantValue::String(inner.to_string()),
                    None => match text.parse::<i32>() {
                        Ok(number) => ConstantValue::Int(number),
                        Err(_) => ConstantValue::String(text.to_string()),
                    },
                };
                InjectionPoint::Constant {
                    value,
                    ordinal: cursor.take_usize(),
                }
            }
            other => return Err(rejected(format!("unknown injection point {other:?}"))),
        };
        let callback = CallbackRef::parse(cursor.next("callback")?)?;
        let mut mode = MixinMode::Inject;
        let mut this = false;
        let mut cancellable = false;
        let mut arg_index = None;
        let mut ordinal = None;
        while let Some(segment) = cursor.take() {
            for pair in segment.split(',') {
                if pair.is_empty() {
                    continue;
                }
                let (key, value) = pair
                    .split_once('=')
                    .ok_or_else(|| rejected(format!("option {pair:?} is not key=value")))?;
                match key {
                    "mode" => mode = MixinMode::parse(value)?,
                    "this" => this = parse_bool(value)?,
                    "cancellable" => cancellable = parse_bool(value)?,
                    "arg" => {
                        arg_index = Some(value.parse::<usize>().map_err(|_| {
                            rejected(format!("invalid argument index {value:?}"))
                        })?)
                    }
                    "ordinal" => {
                        ordinal = Some(value.parse::<usize>().map_err(|_| {
                            rejected(format!("invalid ordinal {value:?}"))
                        })?)
                    }
                    other => return Err(rejected(format!("unknown mixin option {other:?}"))),
                }
            }
        }
        // A point may already carry an ordinal (`return:1`); only an explicit
        // `ordinal=` option overrides it.
        if ordinal.is_some() {
            point.set_ordinal(ordinal)?;
        }
        if cancellable && mode != MixinMode::Inject {
            return Err(rejected("cancellable=true only applies to mode=inject"));
        }
        if mode == MixinMode::Arg && arg_index.is_none() {
            return Err(rejected("mode=arg needs arg=<index>"));
        }
        if mode == MixinMode::Overwrite && !matches!(point, InjectionPoint::Head) {
            return Err(rejected("mode=overwrite replaces the whole method: use the head point"));
        }
        let name = format!("mixin:{spec}");
        Ok(Self {
            name,
            target,
            point,
            callback,
            mode,
            this,
            cancellable,
            arg_index,
        })
    }

    fn mismatch(&self, reason: impl Into<String>) -> TransformError {
        TransformError::CallbackMismatch {
            rule: self.name.clone(),
            reason: reason.into(),
        }
    }

    /// Callback parameter list: receiver (when asked) followed by the target's arguments.
    fn callback_params(&self, instance: bool) -> Result<String, TransformError> {
        let mut params = String::new();
        if self.this {
            if !instance {
                return Err(self.mismatch("this=true on a static method"));
            }
            params.push_str(&format!("L{};", self.target.class));
        }
        for arg in method_args(&self.target.descriptor) {
            params.push_str(arg);
        }
        Ok(params)
    }

    /// Pushes the callback arguments (receiver and target parameters) as loads.
    fn emit_callback_args(&self, out: &mut Vec<u8>, instance: bool) -> Result<(), TransformError> {
        let mut slot = 0u16;
        if instance {
            if self.this {
                push_load(out, &format!("L{};", self.target.class), 0)?;
            }
            slot = 1;
        } else if self.this {
            return Err(self.mismatch("this=true on a static method"));
        }
        for arg in method_args(&self.target.descriptor) {
            push_load(out, arg, slot)?;
            slot = slot
                .checked_add(field_slots(arg).ok_or_else(|| {
                    self.mismatch(format!("unsupported argument type {arg:?}"))
                })?)
                .ok_or_else(|| self.mismatch("argument slots overflow"))?;
        }
        Ok(())
    }

    fn apply_inject(
        &self,
        bytes: &[u8],
        body: &Body,
        offsets: &[u32],
    ) -> Result<Vec<u8>, TransformError> {
        let instance = body.edit.access_flags & ojbs_decomp::classfile::ACC_STATIC == 0;
        if self.cancellable {
            if !matches!(self.point, InjectionPoint::Head) {
                return Err(self.mismatch(
                    "a cancellable inject is only supported at head; use mode=return elsewhere",
                ));
            }
            if self.target.name == "<init>" {
                return Err(self.mismatch("a constructor cannot return early"));
            }
            if body
                .insns
                .iter()
                .any(|insn| branch_targets(insn).iter().any(|&target| target == 0))
            {
                return Err(self.mismatch(
                    "a branch already targets offset 0, so a head insertion would change its stack state",
                ));
            }
        }
        let params = self.callback_params(instance)?;
        let return_ty = return_type(&self.target.descriptor);
        let callback_desc = if self.cancellable {
            format!("({params})Z")
        } else {
            format!("({params})V")
        };
        let callback = self.callback.method(callback_desc);

        let raw = RawPool::parse(bytes)?;
        let mut builder = PoolBuilder::new(&body.class.pool, raw.count);
        let callback_class = builder.class(&callback.class)?;
        let callback_nat = builder.name_and_type(&callback.name, &callback.descriptor)?;
        let callback_index = builder.method_ref(callback_class, callback_nat, false)?;
        let mut frame_locals = None;
        let mut stack_map_name = None;
        if self.cancellable {
            frame_locals = Some(typed_initial_locals(
                &body.class,
                &body.edit,
                &self.target.descriptor,
                &mut builder,
            )?);
            stack_map_name = Some(builder.utf8("StackMapTable")?);
        }
        let entries = builder.into_entries();
        let out = append_pool(bytes, &entries)?;
        let mut patcher = MethodPatcher::new(&out, self.target.clone())?;

        if self.cancellable {
            let mut code = Vec::new();
            self.emit_callback_args(&mut code, instance)?;
            code.push(0xB8);
            code.extend_from_slice(&callback_index.to_be_bytes());
            code.push(0x99); // ifeq: cancel when the callback returned true
            let ifeq_at = code.len() - 1;
            code.push(0);
            code.push(0);
            if let Some(default) = default_value_opcode(return_ty) {
                code.push(default);
            }
            code.push(return_opcode(return_ty).ok_or_else(|| {
                self.mismatch(format!("unsupported return type {return_ty:?}"))
            })?);
            let label = code.len();
            let delta = i16::try_from(label as i64 - ifeq_at as i64)
                .map_err(|_| self.mismatch("early return block is too large for a branch"))?;
            code[ifeq_at + 1..ifeq_at + 3].copy_from_slice(&delta.to_be_bytes());
            let locals = frame_locals
                .ok_or_else(|| self.mismatch("missing frame locals"))?;
            patcher.insert_cancellable_head(
                &code,
                label,
                FrameKind::Full {
                    locals,
                    stack: Vec::new(),
                },
                stack_map_name.ok_or_else(|| self.mismatch("missing StackMapTable name"))?,
            )?;
            return Ok(patcher.finish());
        }

        let mut insertions = Vec::with_capacity(offsets.len());
        for &offset in offsets {
            let mut code = Vec::new();
            self.emit_callback_args(&mut code, instance)?;
            code.push(0xB8);
            code.extend_from_slice(&callback_index.to_be_bytes());
            insertions.push((offset, code, 0u16));
        }
        patcher.insert_many(&insertions)?;
        Ok(patcher.finish())
    }

    fn apply_redirect(
        &self,
        bytes: &[u8],
        body: &Body,
        offsets: &[u32],
    ) -> Result<Vec<u8>, TransformError> {
        let mut patcher = MethodPatcher::new(bytes, self.target.clone())?;
        for &offset in offsets.iter().rev() {
            let insn = body
                .insns
                .iter()
                .find(|insn| insn.offset == offset)
                .ok_or_else(|| self.mismatch(format!("no instruction at offset {offset}")))?;
            if insn.opcode == 0xBB {
                return Err(self.mismatch(
                    "redirect at new is not supported: the JVM requires the uninitialized object to be initialized by <init>; redirect the constructor invoke instead",
                ));
            }
            let descriptor = redirect_descriptor(insn, &body.class.pool, &self.name)?;
            patcher.redirect_member(offset, &self.callback.method(descriptor))?;
        }
        Ok(patcher.finish())
    }

    fn apply_return(
        &self,
        bytes: &[u8],
        body: &Body,
        offsets: &[u32],
    ) -> Result<Vec<u8>, TransformError> {
        if !matches!(
            self.point,
            InjectionPoint::Return { .. } | InjectionPoint::Tail
        ) {
            return Err(self.mismatch("mode=return needs a return or tail point"));
        }
        let ret = return_type(&self.target.descriptor);
        if ret == "V" {
            return Err(self.mismatch("mode=return needs a method that returns a value"));
        }
        let instance = body.edit.access_flags & ojbs_decomp::classfile::ACC_STATIC == 0;
        let params = self.callback_params(instance)?;
        let callback = self.callback.method(format!("({params}{ret}){ret}"));
        let (out, callback_index) = append_callback(bytes, &callback)?;
        let floor = method_return_slots(&self.target.descriptor).unwrap_or(0);
        let mut patcher = MethodPatcher::new(&out, self.target.clone())?;
        // The return value is already on the stack and the callback takes it as its
        // last argument: park it in a fresh local while the receiver and arguments
        // are pushed under it, load it back on top, then call. The callback's result
        // is what the return instruction sees afterwards.
        let parked = body.code.max_locals;
        let mut insertions = Vec::with_capacity(offsets.len());
        for &offset in offsets {
            let mut code = Vec::new();
            push_store(&mut code, ret, parked)?;
            self.emit_callback_args(&mut code, instance)?;
            push_load(&mut code, ret, parked)?;
            code.push(0xB8);
            code.extend_from_slice(&callback_index.to_be_bytes());
            insertions.push((offset, code, floor));
        }
        patcher.insert_many_parking(&insertions)?;
        Ok(patcher.finish())
    }

    fn apply_arg(
        &self,
        bytes: &[u8],
        body: &Body,
        offsets: &[u32],
    ) -> Result<Vec<u8>, TransformError> {
        if !matches!(self.point, InjectionPoint::Invoke { .. }) {
            return Err(self.mismatch("mode=arg needs an invoke point"));
        }
        let index = self
            .arg_index
            .ok_or_else(|| self.mismatch("mode=arg needs arg=<index>"))?;
        let first = body
            .insns
            .iter()
            .find(|insn| Some(insn.offset) == offsets.first().copied())
            .ok_or_else(|| self.mismatch("matched instruction vanished"))?;
        let descriptor = invoke_descriptor(first, &body.class.pool)
            .ok_or_else(|| self.mismatch("the invoke has no resolvable descriptor"))?;
        let args = method_args(descriptor);
        let arg = *args.get(index).ok_or_else(|| {
            self.mismatch(format!("argument {index} does not exist in {descriptor}"))
        })?;
        let callback = self.callback.method(format!("({arg}){arg}"));
        let (out, callback_index) = append_callback(bytes, &callback)?;
        let mut patcher = MethodPatcher::new(&out, self.target.clone())?;
        for &offset in offsets.iter().rev() {
            patcher.modify_argument(offset, index, callback_index)?;
        }
        Ok(patcher.finish())
    }

    fn apply_constant(
        &self,
        bytes: &[u8],
        body: &Body,
        offsets: &[u32],
    ) -> Result<Vec<u8>, TransformError> {
        if !matches!(self.point, InjectionPoint::Constant { .. }) {
            return Err(self.mismatch("mode=constant needs a constant point"));
        }
        let first = body
            .insns
            .iter()
            .find(|insn| Some(insn.offset) == offsets.first().copied())
            .ok_or_else(|| self.mismatch("matched instruction vanished"))?;
        let ty = constant_type(first, &body.class.pool)
            .ok_or_else(|| self.mismatch("constant type is not resolvable"))?;
        let callback = self.callback.method(format!("({ty}){ty}"));
        let (out, callback_index) = append_callback(bytes, &callback)?;
        let mut patcher = MethodPatcher::new(&out, self.target.clone())?;
        for &offset in offsets.iter().rev() {
            let position = body
                .insns
                .iter()
                .position(|insn| insn.offset == offset)
                .ok_or_else(|| self.mismatch("matched instruction vanished"))?;
            let at = offset + body.lengths[position] as u32;
            if at as usize >= body.code.code.len() {
                return Err(self.mismatch("the constant is the last instruction"));
            }
            patcher.insert_code(at, &[0xB8, (callback_index >> 8) as u8, callback_index as u8], 1)?;
        }
        Ok(patcher.finish())
    }

    fn apply_overwrite(
        &self,
        bytes: &[u8],
        body: &Body,
    ) -> Result<Vec<u8>, TransformError> {
        let instance = body.edit.access_flags & ojbs_decomp::classfile::ACC_STATIC == 0;
        let params = self.callback_params(instance)?;
        let ret = return_type(&self.target.descriptor);
        let callback = self.callback.method(format!("({params}){ret}"));
        let (out, callback_index) = append_callback(bytes, &callback)?;
        let mut patcher = MethodPatcher::new(&out, self.target.clone())?;
        patcher.overwrite_with_callback(callback_index, self.this)?;
        Ok(patcher.finish())
    }
}

impl TransformRule for MixinRule {
    fn name(&self) -> &str {
        &self.name
    }

    fn matches(&self, class: &ClassInfo) -> bool {
        class.internal_name == self.target.class
    }

    fn may_match_name(&self, internal_name: &str) -> bool {
        internal_name == self.target.class
    }

    fn transform(&self, bytes: &[u8]) -> Result<Vec<u8>, TransformError> {
        if bytes.len() > MAX_CLASS_BYTES {
            return Err(TransformError::ClassTooLarge {
                len: bytes.len(),
                limit: MAX_CLASS_BYTES,
            });
        }
        let class = ClassFile::parse(bytes).map_err(malformed)?;
        if class.internal_name() != self.target.class {
            return Ok(bytes.to_vec());
        }
        let body = load_body(bytes, &self.target)?;
        let offsets = self
            .point
            .match_offsets(&body.insns, &body.class.pool, &self.name)?;
        if offsets.is_empty() {
            return Err(TransformError::PointNotMatched {
                rule: self.name.clone(),
                point: self.point.text(),
            });
        }
        if offsets.len() > MAX_PATCHES_PER_METHOD {
            return Err(TransformError::TooManyPatches {
                limit: MAX_PATCHES_PER_METHOD,
            });
        }
        match self.mode {
            MixinMode::Inject => self.apply_inject(bytes, &body, &offsets),
            MixinMode::Redirect => self.apply_redirect(bytes, &body, &offsets),
            MixinMode::Return => self.apply_return(bytes, &body, &offsets),
            MixinMode::Arg => self.apply_arg(bytes, &body, &offsets),
            MixinMode::Constant => self.apply_constant(bytes, &body, &offsets),
            MixinMode::Overwrite => self.apply_overwrite(bytes, &body),
        }
    }
}

/// Appends the constant-pool entries for a callback method and returns the new class
/// bytes plus the callback's `Methodref` index.
fn append_callback(bytes: &[u8], callback: &MethodRef) -> Result<(Vec<u8>, u16), TransformError> {
    let class = ClassFile::parse(bytes).map_err(malformed)?;
    let raw = RawPool::parse(bytes)?;
    let mut builder = PoolBuilder::new(&class.pool, raw.count);
    let class_index = builder.class(&callback.class)?;
    let nat = builder.name_and_type(&callback.name, &callback.descriptor)?;
    let index = builder.method_ref(class_index, nat, false)?;
    let entries = builder.into_entries();
    let out = append_pool(bytes, &entries)?;
    Ok((out, index))
}

/// Object/array name a `Class` constant needs for a verification type.
fn object_type_name(ty: &str) -> &str {
    ty.strip_prefix('L')
        .and_then(|rest| rest.strip_suffix(';'))
        .unwrap_or(ty)
}

/// Initial locals of a method as verification types, allocating the class entries they
/// need. Constructors are excluded by the caller.
fn typed_initial_locals(
    class: &ClassFile,
    edit: &MethodEdit,
    descriptor: &str,
    builder: &mut PoolBuilder<'_>,
) -> Result<Vec<VerificationType>, TransformError> {
    let mut locals = Vec::new();
    if edit.access_flags & ojbs_decomp::classfile::ACC_STATIC == 0 {
        locals.push(VerificationType::Object(class.this_class));
    }
    let bytes = descriptor.as_bytes();
    let mut at = 1usize;
    while let Some(&first) = bytes.get(at) {
        if first == b')' {
            break;
        }
        let start = at;
        if !parse_field_type(bytes, &mut at) {
            return Err(rejected(format!("invalid descriptor {descriptor:?}")));
        }
        let ty = &descriptor[start..at];
        locals.push(match first {
            b'J' => VerificationType::Long,
            b'D' => VerificationType::Double,
            b'F' => VerificationType::Float,
            b'B' | b'C' | b'I' | b'S' | b'Z' => VerificationType::Integer,
            _ => VerificationType::Object(builder.class(object_type_name(ty))?),
        });
    }
    Ok(locals)
}

/// Callback descriptor for a redirect site: the full stack shape the site consumes and
/// produces, with the receiver folded into the first parameter.
fn redirect_descriptor(
    insn: &Insn,
    pool: &ConstantPool,
    rule: &str,
) -> Result<String, TransformError> {
    let mismatch = |reason: String| TransformError::CallbackMismatch {
        rule: rule.to_string(),
        reason,
    };
    if is_invoke(insn.opcode) {
        if matches!(insn.opcode, 0xB9 | 0xBA) {
            return Err(mismatch(format!(
                "{} is five bytes wide and cannot be redirected in place",
                insn.mnemonic
            )));
        }
        let index = invoke_operand_index(insn)
            .ok_or_else(|| mismatch(format!("{} has no operand", insn.mnemonic)))?;
        let (owner, _, descriptor, _) = pool
            .member_ref(index)
            .ok_or_else(|| mismatch(format!("{} operand is not a member reference", insn.mnemonic)))?;
        return Ok(if insn.opcode == 0xB8 {
            descriptor.to_string()
        } else {
            format!("(L{owner};{}", &descriptor[1..])
        });
    }
    if is_field_op(insn.opcode) {
        let index = operand_index(insn)
            .ok_or_else(|| mismatch(format!("{} has no operand", insn.mnemonic)))?;
        let (owner, _, descriptor, _) = pool
            .member_ref(index)
            .ok_or_else(|| mismatch(format!("{} operand is not a field reference", insn.mnemonic)))?;
        return Ok(match insn.opcode {
            0xB2 => format!("(){descriptor}"),
            0xB3 => format!("({descriptor})V"),
            0xB4 => format!("(L{owner};){descriptor}"),
            0xB5 => format!("(L{owner};{descriptor})V"),
            _ => unreachable!("is_field_op covers 0xB2..=0xB5"),
        });
    }
    Err(mismatch(format!(
        "{} is not a redirectable member access",
        insn.mnemonic
    )))
}

fn parse_bool(value: &str) -> Result<bool, TransformError> {
    match value {
        "true" | "1" | "yes" => Ok(true),
        "false" | "0" | "no" => Ok(false),
        other => Err(rejected(format!("expected true or false, got {other:?}"))),
    }
}

/// Splits a rule spec on `:` while keeping quoted sections (`constant:"a:b"`) whole.
fn split_segments(spec: &str) -> Result<Vec<&str>, TransformError> {
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut quoted = false;
    for (index, ch) in spec.char_indices() {
        match ch {
            '"' => quoted = !quoted,
            ':' if !quoted => {
                out.push(&spec[start..index]);
                start = index + 1;
            }
            _ => {}
        }
    }
    if quoted {
        return Err(rejected(format!("unterminated quote in {spec:?}")));
    }
    out.push(&spec[start..]);
    Ok(out)
}

/// Positional reader over the `:`-split segments of one rule spec.
struct SpecCursor<'a> {
    segments: Vec<&'a str>,
    at: usize,
}

impl<'a> SpecCursor<'a> {
    fn new(segments: Vec<&'a str>) -> Self {
        Self { segments, at: 0 }
    }

    fn next(&mut self, what: &str) -> Result<&'a str, TransformError> {
        let value = self
            .segments
            .get(self.at)
            .copied()
            .ok_or_else(|| rejected(format!("expected {what}")))?;
        self.at += 1;
        Ok(value)
    }

    fn peek(&self) -> Option<&'a str> {
        self.segments.get(self.at).copied()
    }

    fn peek_at(&self, offset: usize) -> Option<&'a str> {
        self.segments.get(self.at + offset).copied()
    }

    fn take(&mut self) -> Option<&'a str> {
        let value = self.peek()?;
        self.at += 1;
        Some(value)
    }

    fn take_usize(&mut self) -> Option<usize> {
        let value = self.peek()?.parse().ok()?;
        self.at += 1;
        Some(value)
    }
}

// ---------------------------------------------------------------- member rule

/// Where a [`MemberRule`] appends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MemberTable {
    Interfaces,
    Fields,
    Methods,
}

/// What a `member=` rule adds to one class.
#[derive(Debug, Clone)]
enum MemberKind {
    Field {
        name: String,
        descriptor: String,
        access: u16,
    },
    Method {
        name: String,
        descriptor: String,
        callback: MethodRef,
        access: u16,
    },
    Interface {
        name: String,
    },
}

/// Adds one field, method or interface to a class - the `@Unique`/interface-merge and
/// class-writer primitive.
///
/// Config: `member=<class>#field:<name>:<desc>[:static]`,
/// `member=<class>#method:<name><desc>:<callback>[:static]` or
/// `member=<class>#interface:<name>`. The generated method body is
/// `[load args][invokestatic callback][return]`, so the callback descriptor must equal the
/// method descriptor. The result is re-parsed and, for a method, re-verified.
#[derive(Debug, Clone)]
pub struct MemberRule {
    name: String,
    class: String,
    kind: MemberKind,
}

impl MemberRule {
    pub fn parse(spec: &str) -> Result<Self, TransformError> {
        let (class, rest) = spec
            .split_once('#')
            .ok_or_else(|| rejected(format!("expected member=<class>#<kind>:..., got {spec:?}")))?;
        let class = normalize_class(class);
        if !is_internal_class_name(&class) {
            return Err(rejected(format!("invalid class name {class:?}")));
        }
        let (kind, detail) = rest
            .split_once(':')
            .ok_or_else(|| rejected(format!("expected <kind>:<detail>, got {rest:?}")))?;
        let kind = match kind {
            "field" => {
                let mut parts = detail.split(':');
                let name = parts.next().unwrap_or_default();
                let descriptor = parts.next().unwrap_or_default();
                let access = match parts.next() {
                    None => 0x0002,                // private
                    Some("static") => 0x0009,      // public static
                    Some(other) => {
                        return Err(rejected(format!("unknown field modifier {other:?}")))
                    }
                };
                if parts.next().is_some() {
                    return Err(rejected("field spec takes name:desc[:static]"));
                }
                if !is_member_name(name) {
                    return Err(rejected(format!("invalid field name {name:?}")));
                }
                let mut at = 0usize;
                if !parse_field_type(descriptor.as_bytes(), &mut at) || at != descriptor.len() {
                    return Err(rejected(format!(
                        "invalid field descriptor {descriptor:?}"
                    )));
                }
                MemberKind::Field {
                    name: name.to_string(),
                    descriptor: descriptor.to_string(),
                    access,
                }
            }
            "method" => {
                let mut parts = detail.split(':');
                let signature = parts.next().unwrap_or_default();
                let callback = parts.next().unwrap_or_default();
                if let Some(extra) = parts.next() {
                    if extra != "static" {
                        return Err(rejected(format!("unknown method modifier {extra:?}")));
                    }
                }
                let open = signature
                    .find('(')
                    .ok_or_else(|| rejected(format!("method needs a descriptor: {signature:?}")))?;
                let (name, descriptor) = (&signature[..open], &signature[open..]);
                if !is_member_name(name) || !is_method_descriptor(descriptor) {
                    return Err(rejected(format!("invalid method signature {signature:?}")));
                }
                let callback = CallbackRef::parse(callback)?.method(descriptor.to_string());
                MemberKind::Method {
                    name: name.to_string(),
                    descriptor: descriptor.to_string(),
                    callback,
                    access: 0x0009, // public static
                }
            }
            "interface" => {
                let name = normalize_class(detail);
                if !is_internal_class_name(&name) {
                    return Err(rejected(format!("invalid interface name {name:?}")));
                }
                MemberKind::Interface { name }
            }
            other => return Err(rejected(format!("unknown member kind {other:?}"))),
        };
        Ok(Self {
            name: format!("member:{spec}"),
            class,
            kind,
        })
    }

    fn check_absent(&self, class: &ClassFile) -> Result<(), TransformError> {
        let (exists, member) = match &self.kind {
            MemberKind::Field {
                name, descriptor, ..
            } => (
                class
                    .fields
                    .iter()
                    .any(|field| field.name == *name && field.descriptor == *descriptor),
                format!("{name}:{descriptor}"),
            ),
            MemberKind::Method {
                name, descriptor, ..
            } => (
                class
                    .methods
                    .iter()
                    .any(|method| method.name == *name && method.descriptor == *descriptor),
                format!("{name}{descriptor}"),
            ),
            MemberKind::Interface { name } => (
                class
                    .interfaces
                    .iter()
                    .any(|existing| normalize_class(existing) == *name),
                name.clone(),
            ),
        };
        if exists {
            return Err(TransformError::MemberExists {
                rule: self.name.clone(),
                member,
            });
        }
        Ok(())
    }
}

impl TransformRule for MemberRule {
    fn name(&self) -> &str {
        &self.name
    }

    fn matches(&self, class: &ClassInfo) -> bool {
        class.internal_name == self.class
    }

    fn may_match_name(&self, internal_name: &str) -> bool {
        internal_name == self.class
    }

    fn transform(&self, bytes: &[u8]) -> Result<Vec<u8>, TransformError> {
        if bytes.len() > MAX_CLASS_BYTES {
            return Err(TransformError::ClassTooLarge {
                len: bytes.len(),
                limit: MAX_CLASS_BYTES,
            });
        }
        let class = ClassFile::parse(bytes).map_err(malformed)?;
        if class.internal_name() != self.class {
            return Ok(bytes.to_vec());
        }
        self.check_absent(&class)?;
        let raw = RawPool::parse(bytes)?;
        let mut builder = PoolBuilder::new(&class.pool, raw.count);
        let (table, entry) = match &self.kind {
            MemberKind::Field {
                name,
                descriptor,
                access,
            } => {
                let name_index = builder.utf8(name)?;
                let descriptor_index = builder.utf8(descriptor)?;
                let mut entry = Vec::with_capacity(8);
                entry.extend_from_slice(&access.to_be_bytes());
                entry.extend_from_slice(&name_index.to_be_bytes());
                entry.extend_from_slice(&descriptor_index.to_be_bytes());
                entry.extend_from_slice(&0u16.to_be_bytes()); // no attributes
                (MemberTable::Fields, entry)
            }
            MemberKind::Method {
                name,
                descriptor,
                callback,
                access,
            } => {
                let name_index = builder.utf8(name)?;
                let descriptor_index = builder.utf8(descriptor)?;
                let code_name = builder.utf8("Code")?;
                let callback_class = builder.class(&callback.class)?;
                let callback_nat = builder.name_and_type(&callback.name, &callback.descriptor)?;
                let callback_index = builder.method_ref(callback_class, callback_nat, false)?;
                let mut code = Vec::new();
                let mut slot = 0u16;
                for arg in method_args(descriptor) {
                    push_load(&mut code, arg, slot)?;
                    slot = slot
                        .checked_add(field_slots(arg).ok_or_else(|| {
                            rejected(format!("unsupported argument type {arg:?}"))
                        })?)
                        .ok_or_else(|| rejected("argument slots overflow"))?;
                }
                code.push(0xB8);
                code.extend_from_slice(&callback_index.to_be_bytes());
                let ret = return_type(descriptor);
                code.push(return_opcode(ret).ok_or_else(|| {
                    rejected(format!("unsupported return type {ret:?}"))
                })?);
                let ret_slots = method_return_slots(descriptor).unwrap_or(0);
                let mut body = Vec::new();
                body.extend_from_slice(&slot.saturating_add(ret_slots).to_be_bytes());
                body.extend_from_slice(&slot.to_be_bytes());
                body.extend_from_slice(&(code.len() as u32).to_be_bytes());
                body.extend_from_slice(&code);
                body.extend_from_slice(&0u16.to_be_bytes()); // exception table
                body.extend_from_slice(&0u16.to_be_bytes()); // code attributes
                let mut entry = Vec::new();
                entry.extend_from_slice(&access.to_be_bytes());
                entry.extend_from_slice(&name_index.to_be_bytes());
                entry.extend_from_slice(&descriptor_index.to_be_bytes());
                entry.extend_from_slice(&1u16.to_be_bytes()); // attributes
                entry.extend_from_slice(&code_name.to_be_bytes());
                entry.extend_from_slice(&(body.len() as u32).to_be_bytes());
                entry.extend_from_slice(&body);
                (MemberTable::Methods, entry)
            }
            MemberKind::Interface { name } => {
                let index = builder.class(name)?;
                (MemberTable::Interfaces, index.to_be_bytes().to_vec())
            }
        };
        let entries = builder.into_entries();
        let out = append_pool(bytes, &entries)?;
        let layout = ClassLayout::parse(&out)?;
        let out = match table {
            MemberTable::Interfaces => insert_table_entry(
                &out,
                layout.interfaces_count_offset,
                layout.interfaces_end,
                &entry,
            ),
            MemberTable::Fields => {
                insert_table_entry(&out, layout.fields_count_offset, layout.fields_end, &entry)
            }
            MemberTable::Methods => {
                insert_table_entry(&out, layout.methods_count_offset, layout.methods_end, &entry)
            }
        };
        ClassFile::parse(&out).map_err(malformed)?;
        if let MemberKind::Method {
            name, descriptor, ..
        } = &self.kind
        {
            let reference = MethodRef {
                class: self.class.clone(),
                name: name.clone(),
                descriptor: descriptor.clone(),
            };
            verify_body(&out, &reference)?;
        }
        Ok(out)
    }
}

/// Offsets of the interfaces/fields/methods tables in a class file.
#[derive(Debug, Clone, Copy)]
struct ClassLayout {
    interfaces_count_offset: usize,
    interfaces_end: usize,
    fields_count_offset: usize,
    fields_end: usize,
    methods_count_offset: usize,
    methods_end: usize,
}

impl ClassLayout {
    fn parse(bytes: &[u8]) -> Result<Self, TransformError> {
        let raw = RawPool::parse(bytes)?;
        let mut cursor = Cursor::new(bytes, raw.end);
        cursor.u2()?; // access flags
        cursor.u2()?; // this class
        cursor.u2()?; // super class
        let interfaces_count_offset = cursor.pos();
        let interfaces = cursor.u2()? as usize;
        cursor.skip(
            interfaces
                .checked_mul(2)
                .ok_or_else(|| malformed("interface table overflows"))?,
        )?;
        let interfaces_end = cursor.pos();
        let fields_count_offset = cursor.pos();
        let fields = cursor.u2()? as usize;
        for _ in 0..fields {
            skip_member(&mut cursor)?;
        }
        let fields_end = cursor.pos();
        let methods_count_offset = cursor.pos();
        let methods = cursor.u2()? as usize;
        for _ in 0..methods {
            skip_member(&mut cursor)?;
        }
        let methods_end = cursor.pos();
        Ok(Self {
            interfaces_count_offset,
            interfaces_end,
            fields_count_offset,
            fields_end,
            methods_count_offset,
            methods_end,
        })
    }
}

fn skip_member(cursor: &mut Cursor<'_>) -> Result<(), TransformError> {
    cursor.u2()?; // access flags
    cursor.u2()?; // name index
    cursor.u2()?; // descriptor index
    skip_attributes(cursor)
}

/// Inserts one encoded table entry at `end` and bumps the `u2` count at `count_offset`.
fn insert_table_entry(bytes: &[u8], count_offset: usize, end: usize, entry: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len() + entry.len());
    out.extend_from_slice(&bytes[..end]);
    out.extend_from_slice(entry);
    out.extend_from_slice(&bytes[end..]);
    let count = u16::from_be_bytes([out[count_offset], out[count_offset + 1]]);
    write_u2(&mut out, count_offset, count.saturating_add(1));
    out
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
    /// Method access flags, as in the class file (needed to know whether slot 0 is `this`).
    pub access_flags: u16,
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
            let access_flags = cursor.u2()?;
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
                        access_flags,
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

fn read_u2(bytes: &[u8], at: usize) -> Result<u16, TransformError> {
    let slice = bytes
        .get(at..at + 2)
        .ok_or_else(|| malformed(format!("missing u2 at offset {at}")))?;
    Ok(u16::from_be_bytes([slice[0], slice[1]]))
}

fn write_u2(bytes: &mut [u8], at: usize, value: u16) {
    bytes[at..at + 2].copy_from_slice(&value.to_be_bytes());
}

fn write_u4(bytes: &mut [u8], at: usize, value: u32) {
    bytes[at..at + 4].copy_from_slice(&value.to_be_bytes());
}

// ---------------------------------------------------------------- method references

/// A symbolic method reference: internal class name, method name, descriptor.
///
/// The text form is `<class>#<method><descriptor>`, e.g.
/// `net/minecraft/client/Minecraft#getMinecraft()Lnet/minecraft/client/Minecraft;`.
/// Dotted class names are normalized to the JVM's slash form.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MethodRef {
    pub class: String,
    pub name: String,
    pub descriptor: String,
}

impl MethodRef {
    pub fn new(
        class: impl Into<String>,
        name: impl Into<String>,
        descriptor: impl Into<String>,
    ) -> Result<Self, TransformError> {
        let class = class.into().trim().replace('.', "/");
        let name = name.into();
        let descriptor = descriptor.into();
        if !is_internal_class_name(&class) {
            return Err(rejected(format!("invalid class name {class:?}")));
        }
        if !is_member_name(&name) {
            return Err(rejected(format!("invalid method name {name:?}")));
        }
        if !is_method_descriptor(&descriptor) {
            return Err(rejected(format!("invalid method descriptor {descriptor:?}")));
        }
        Ok(Self {
            class,
            name,
            descriptor,
        })
    }

    /// Parses the config form `<class>#<method><descriptor>`.
    pub fn parse(spec: &str) -> Result<Self, TransformError> {
        let spec = spec.trim();
        let (class, rest) = spec.split_once('#').ok_or_else(|| {
            rejected(format!("expected <class>#<method><descriptor>, got {spec:?}"))
        })?;
        let open = rest.find('(').ok_or_else(|| {
            rejected(format!(
                "expected <method><descriptor> after '#', got {rest:?}"
            ))
        })?;
        Self::new(class, &rest[..open], &rest[open..])
    }
}

impl fmt::Display for MethodRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}#{}{}", self.class, self.name, self.descriptor)
    }
}

fn is_internal_class_name(value: &str) -> bool {
    !value.is_empty()
        && !value.starts_with('/')
        && !value.ends_with('/')
        && !value.contains("//")
        && value.bytes().all(|b| {
            !matches!(b, b'.' | b';' | b'[' | b'(' | b')' | b'<' | b'>' | b' ' | 0)
        })
}

fn is_member_name(value: &str) -> bool {
    !value.is_empty()
        && !value.contains(['(', ')', '[', ';', '/', '.'])
        && !value.bytes().any(|b| b <= b' ' || b == 0)
}

/// Parses one field type at `at`, advancing past it. False on anything invalid.
fn parse_field_type(desc: &[u8], at: &mut usize) -> bool {
    let Some(&first) = desc.get(*at) else {
        return false;
    };
    match first {
        b'B' | b'C' | b'D' | b'F' | b'I' | b'J' | b'S' | b'Z' => {
            *at += 1;
            true
        }
        b'L' => {
            let Some(end) = desc[*at..].iter().position(|&b| b == b';') else {
                return false;
            };
            if end < 2 {
                return false;
            }
            *at += end + 1;
            true
        }
        b'[' => {
            let mut dims = 0usize;
            while desc.get(*at) == Some(&b'[') {
                *at += 1;
                dims += 1;
            }
            dims <= 255 && parse_field_type(desc, at)
        }
        _ => false,
    }
}

fn is_method_descriptor(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.first() != Some(&b'(') {
        return false;
    }
    let mut at = 1usize;
    loop {
        match bytes.get(at) {
            Some(b')') => {
                at += 1;
                break;
            }
            Some(_) => {
                if !parse_field_type(bytes, &mut at) {
                    return false;
                }
            }
            None => return false,
        }
    }
    if bytes.get(at) == Some(&b'V') {
        return at + 1 == bytes.len();
    }
    parse_field_type(bytes, &mut at) && at == bytes.len()
}

/// Operand-stack slots of one field type: `J`/`D` are 2, everything else 1.
fn field_slots(desc: &str) -> Option<u16> {
    match desc.as_bytes().first()? {
        b'J' | b'D' => Some(2),
        b'B' | b'C' | b'F' | b'I' | b'S' | b'Z' | b'L' | b'[' => Some(1),
        _ => None,
    }
}

fn method_param_slots(desc: &str) -> Option<u16> {
    let bytes = desc.as_bytes();
    if bytes.first() != Some(&b'(') {
        return None;
    }
    let mut at = 1usize;
    let mut slots = 0u16;
    loop {
        match *bytes.get(at)? {
            b')' => return Some(slots),
            _ => {
                let start = at;
                if !parse_field_type(bytes, &mut at) {
                    return None;
                }
                slots = slots.checked_add(if matches!(bytes[start], b'J' | b'D') {
                    2
                } else {
                    1
                })?;
            }
        }
    }
}

fn method_return_slots(desc: &str) -> Option<u16> {
    let close = desc.rfind(')')?;
    let ret = &desc[close + 1..];
    if ret == "V" {
        return Some(0);
    }
    let mut at = 0usize;
    if !parse_field_type(ret.as_bytes(), &mut at) || at != ret.len() {
        return None;
    }
    field_slots(ret)
}

/// Every parameter type of a method descriptor, in order.
fn method_args(desc: &str) -> Vec<&str> {
    let bytes = desc.as_bytes();
    let mut out = Vec::new();
    let mut at = 1usize;
    while let Some(&first) = bytes.get(at) {
        if first == b')' {
            break;
        }
        let start = at;
        if !parse_field_type(bytes, &mut at) {
            break;
        }
        out.push(&desc[start..at]);
    }
    out
}

/// Return type of a method descriptor (`V` included).
fn return_type(desc: &str) -> &str {
    desc.rfind(')').map(|close| &desc[close + 1..]).unwrap_or("V")
}

/// `iload`/`lload`/... for one value type.
fn load_opcode(ty: &str) -> Option<u8> {
    Some(match ty.as_bytes().first()? {
        b'J' => 0x16,
        b'D' => 0x18,
        b'F' => 0x17,
        b'L' | b'[' => 0x19,
        b'I' | b'B' | b'C' | b'S' | b'Z' => 0x15,
        _ => return None,
    })
}

/// `istore`/`lstore`/... for one value type.
fn store_opcode(ty: &str) -> Option<u8> {
    Some(match ty.as_bytes().first()? {
        b'J' => 0x37,
        b'D' => 0x39,
        b'F' => 0x38,
        b'L' | b'[' => 0x3A,
        b'I' | b'B' | b'C' | b'S' | b'Z' => 0x36,
        _ => return None,
    })
}

/// The `*return` opcode for a return type (`V` maps to `return`).
fn return_opcode(ty: &str) -> Option<u8> {
    Some(match ty.as_bytes().first()? {
        b'V' => 0xB1,
        b'J' => 0xAD,
        b'D' => 0xAF,
        b'F' => 0xAE,
        b'L' | b'[' => 0xB0,
        _ => 0xAC,
    })
}

/// One instruction pushing the zero/null default of a type; none for `void`.
fn default_value_opcode(ty: &str) -> Option<u8> {
    Some(match ty.as_bytes().first()? {
        b'V' => return None,
        b'J' => 0x09, // lconst_0
        b'F' => 0x0B, // fconst_0
        b'D' => 0x0E, // dconst_0
        b'L' | b'[' => 0x01, // aconst_null
        _ => 0x03,    // iconst_0
    })
}

fn push_load(out: &mut Vec<u8>, ty: &str, slot: u16) -> Result<(), TransformError> {
    let opcode = load_opcode(ty)
        .ok_or_else(|| rejected(format!("cannot load a value of type {ty:?}")))?;
    let index = u8::try_from(slot)
        .map_err(|_| rejected(format!("local slot {slot} needs the wide form (not supported)")))?;
    out.push(opcode);
    out.push(index);
    Ok(())
}

fn push_store(out: &mut Vec<u8>, ty: &str, slot: u16) -> Result<(), TransformError> {
    let opcode = store_opcode(ty)
        .ok_or_else(|| rejected(format!("cannot store a value of type {ty:?}")))?;
    let index = u8::try_from(slot)
        .map_err(|_| rejected(format!("local slot {slot} needs the wide form (not supported)")))?;
    out.push(opcode);
    out.push(index);
    Ok(())
}

// ---------------------------------------------------------------- code attribute

/// One exception-table entry, offsets absolute in the bytecode array.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct RawException {
    start_pc: u16,
    end_pc: u16,
    handler_pc: u16,
    catch_type: u16,
}

/// One attribute nested inside `Code` (LineNumberTable, StackMapTable, ...).
#[derive(Debug, Clone)]
struct RawCodeAttribute {
    name_index: u16,
    body: Vec<u8>,
}

/// The `Code` attribute of one method, decoded far enough to edit and re-encode.
///
/// Offsets are absolute in the enclosing class file; `code` is the bytecode array
/// itself. Nested attributes keep their raw bodies except the ones the patcher
/// rewrites (`LineNumberTable`, `LocalVariableTable`, `LocalVariableTypeTable`,
/// `StackMapTable`).
#[derive(Debug, Clone)]
struct CodeAttribute {
    max_stack: u16,
    max_locals: u16,
    code: Vec<u8>,
    exceptions: Vec<RawException>,
    attributes: Vec<RawCodeAttribute>,
}

impl CodeAttribute {
    fn parse(bytes: &[u8], edit: &MethodEdit) -> Result<Self, TransformError> {
        let body_end = edit
            .body_offset
            .checked_add(edit.attribute_length as usize)
            .ok_or_else(|| malformed("Code attribute length overflows"))?;
        if body_end > bytes.len() {
            return Err(malformed(format!(
                "Code attribute ends at {body_end}, file is {} bytes",
                bytes.len()
            )));
        }
        let mut cursor = Cursor::new(bytes, edit.body_offset);
        let max_stack = cursor.u2()?;
        let max_locals = cursor.u2()?;
        let code_length = cursor.u4()? as usize;
        if code_length == 0 || code_length > 0xFFFF {
            return Err(malformed(format!(
                "code_length {code_length} outside 1..=65535"
            )));
        }
        let code = cursor.take(code_length)?.to_vec();
        let exception_count = cursor.u2()? as usize;
        if exception_count
            .checked_mul(8)
            .map_or(true, |need| need > cursor.remaining())
        {
            return Err(malformed(format!(
                "exception count {exception_count} cannot fit in {} remaining bytes",
                cursor.remaining()
            )));
        }
        let mut exceptions = Vec::with_capacity(exception_count);
        for _ in 0..exception_count {
            exceptions.push(RawException {
                start_pc: cursor.u2()?,
                end_pc: cursor.u2()?,
                handler_pc: cursor.u2()?,
                catch_type: cursor.u2()?,
            });
        }
        let attribute_count = cursor.u2()? as usize;
        let mut attributes = Vec::with_capacity(attribute_count.min(cursor.remaining() / 6));
        for _ in 0..attribute_count {
            let name_index = cursor.u2()?;
            let length = cursor.u4()? as usize;
            let body = cursor.take(length)?.to_vec();
            attributes.push(RawCodeAttribute { name_index, body });
        }
        if cursor.pos() != body_end {
            return Err(malformed(format!(
                "Code attribute declares {} bytes but its content is {}",
                edit.attribute_length,
                cursor.pos() - edit.body_offset
            )));
        }
        Ok(Self {
            max_stack,
            max_locals,
            code,
            exceptions,
            attributes,
        })
    }

    fn encode(&self) -> Result<Vec<u8>, TransformError> {
        let code_length = u32::try_from(self.code.len())
            .map_err(|_| malformed("code_length does not fit u4"))?;
        let mut out = Vec::new();
        out.extend_from_slice(&self.max_stack.to_be_bytes());
        out.extend_from_slice(&self.max_locals.to_be_bytes());
        out.extend_from_slice(&code_length.to_be_bytes());
        out.extend_from_slice(&self.code);
        out.extend_from_slice(&(self.exceptions.len() as u16).to_be_bytes());
        for entry in &self.exceptions {
            out.extend_from_slice(&entry.start_pc.to_be_bytes());
            out.extend_from_slice(&entry.end_pc.to_be_bytes());
            out.extend_from_slice(&entry.handler_pc.to_be_bytes());
            out.extend_from_slice(&entry.catch_type.to_be_bytes());
        }
        out.extend_from_slice(&(self.attributes.len() as u16).to_be_bytes());
        for attribute in &self.attributes {
            out.extend_from_slice(&attribute.name_index.to_be_bytes());
            out.extend_from_slice(&(attribute.body.len() as u32).to_be_bytes());
            out.extend_from_slice(&attribute.body);
        }
        Ok(out)
    }

    fn find_attr(&self, pool: &ConstantPool, name: &str) -> Option<usize> {
        self.attributes
            .iter()
            .position(|attribute| pool.utf8(attribute.name_index) == Some(name))
    }
}

/// One method ready for editing: the parsed class, its `Code` attribute and the
/// decoded instruction stream.
struct Body {
    class: ClassFile,
    edit: MethodEdit,
    code: CodeAttribute,
    insns: Vec<Insn>,
    lengths: Vec<usize>,
}

fn load_body(bytes: &[u8], method: &MethodRef) -> Result<Body, TransformError> {
    if bytes.len() > MAX_CLASS_BYTES {
        return Err(TransformError::ClassTooLarge {
            len: bytes.len(),
            limit: MAX_CLASS_BYTES,
        });
    }
    let class = ClassFile::parse(bytes).map_err(malformed)?;
    let edit = MethodEdit::find(bytes, &method.name, &method.descriptor)?
        .ok_or_else(|| TransformError::MethodNotFound {
            method: method.to_string(),
        })?;
    let code = CodeAttribute::parse(bytes, &edit)?;
    let insns = bytecode::decode(&code.code).map_err(|error| {
        malformed(format!(
            "invalid bytecode in {}{}: {error}",
            method.name, method.descriptor
        ))
    })?;
    let lengths = instruction_lengths(&insns, code.code.len());
    Ok(Body {
        class,
        edit,
        code,
        insns,
        lengths,
    })
}

/// Encoded length of every instruction: the distance to the next one, or to the end.
fn instruction_lengths(insns: &[Insn], code_len: usize) -> Vec<usize> {
    (0..insns.len())
        .map(|index| {
            let start = insns[index].offset as usize;
            let end = insns
                .get(index + 1)
                .map(|next| next.offset as usize)
                .unwrap_or(code_len);
            end.saturating_sub(start)
        })
        .collect()
}

// ---------------------------------------------------------------- stack map table

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum VerificationType {
    Top,
    Integer,
    Float,
    Double,
    Long,
    Null,
    UninitializedThis,
    Object(u16),
    Uninitialized(u16),
}

impl VerificationType {
    fn slots(self) -> u16 {
        match self {
            VerificationType::Double | VerificationType::Long => 2,
            _ => 1,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum FrameKind {
    Same,
    SameLocals1 { stack: Vec<VerificationType> },
    Chop { removed: u8 },
    Append { locals: Vec<VerificationType> },
    Full { locals: Vec<VerificationType>, stack: Vec<VerificationType> },
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Frame {
    offset: u32,
    kind: FrameKind,
}

impl Frame {
    fn stack_slots(&self) -> u16 {
        match &self.kind {
            FrameKind::SameLocals1 { stack } => stack.iter().map(|t| t.slots()).sum(),
            FrameKind::Full { stack, .. } => stack.iter().map(|t| t.slots()).sum(),
            _ => 0,
        }
    }
}

/// A `StackMapTable` decoded into absolute frame offsets so deltas can be re-encoded.
#[derive(Debug, Clone, PartialEq, Eq)]
struct StackMapTable {
    frames: Vec<Frame>,
}

impl StackMapTable {
    fn parse(body: &[u8]) -> Result<Self, TransformError> {
        let mut cursor = Cursor::new(body, 0);
        let count = cursor.u2()? as usize;
        let mut frames = Vec::with_capacity(count.min(body.len()));
        let mut offset: i64 = -1;
        for _ in 0..count {
            let frame_type = cursor.u1()?;
            let kind = match frame_type {
                0..=63 => {
                    offset += frame_type as i64 + 1;
                    FrameKind::Same
                }
                64..=127 => {
                    offset += (frame_type - 64) as i64 + 1;
                    FrameKind::SameLocals1 {
                        stack: read_verification_types(&mut cursor, 1)?,
                    }
                }
                247 => {
                    offset += cursor.u2()? as i64 + 1;
                    FrameKind::SameLocals1 {
                        stack: read_verification_types(&mut cursor, 1)?,
                    }
                }
                248..=250 => {
                    offset += cursor.u2()? as i64 + 1;
                    FrameKind::Chop {
                        removed: 251 - frame_type,
                    }
                }
                251 => {
                    offset += cursor.u2()? as i64 + 1;
                    FrameKind::Same
                }
                252..=254 => {
                    offset += cursor.u2()? as i64 + 1;
                    FrameKind::Append {
                        locals: read_verification_types(&mut cursor, (frame_type - 251) as usize)?,
                    }
                }
                255 => {
                    offset += cursor.u2()? as i64 + 1;
                    let locals_count = cursor.u2()? as usize;
                    let locals = read_verification_types(&mut cursor, locals_count)?;
                    let stack_count = cursor.u2()? as usize;
                    let stack = read_verification_types(&mut cursor, stack_count)?;
                    FrameKind::Full { locals, stack }
                }
                other => {
                    return Err(malformed(format!(
                        "invalid stack map frame type {other}"
                    )))
                }
            };
            let offset = u32::try_from(offset)
                .map_err(|_| malformed("stack map frame offset does not fit u4"))?;
            frames.push(Frame { offset, kind });
        }
        if cursor.remaining() != 0 {
            return Err(malformed(format!(
                "{} trailing bytes in StackMapTable",
                cursor.remaining()
            )));
        }
        Ok(Self { frames })
    }

    fn encode(&self) -> Result<Vec<u8>, TransformError> {
        let count = u16::try_from(self.frames.len())
            .map_err(|_| malformed("too many stack map frames"))?;
        let mut out = Vec::new();
        out.extend_from_slice(&count.to_be_bytes());
        let mut previous: i64 = -1;
        for frame in &self.frames {
            let delta = frame.offset as i64 - previous - 1;
            if !(0..=u16::MAX as i64).contains(&delta) {
                return Err(malformed(format!(
                    "stack map frame delta {delta} does not fit u2"
                )));
            }
            let delta = delta as u16;
            match &frame.kind {
                FrameKind::Same => {
                    if delta <= 63 {
                        out.push(delta as u8);
                    } else {
                        out.push(251);
                        out.extend_from_slice(&delta.to_be_bytes());
                    }
                }
                FrameKind::SameLocals1 { stack } => {
                    if delta <= 63 {
                        out.push(64 + delta as u8);
                    } else {
                        out.push(247);
                        out.extend_from_slice(&delta.to_be_bytes());
                    }
                    write_verification_types(&mut out, stack);
                }
                FrameKind::Chop { removed } => {
                    if !(1..=3).contains(removed) {
                        return Err(malformed(format!("chop frame removes {removed} locals")));
                    }
                    out.push(251 - removed);
                    out.extend_from_slice(&delta.to_be_bytes());
                }
                FrameKind::Append { locals } => {
                    if locals.is_empty() || locals.len() > 3 {
                        return Err(malformed(format!(
                            "append frame adds {} locals",
                            locals.len()
                        )));
                    }
                    out.push(251 + locals.len() as u8);
                    out.extend_from_slice(&delta.to_be_bytes());
                    write_verification_types(&mut out, locals);
                }
                FrameKind::Full { locals, stack } => {
                    out.push(255);
                    out.extend_from_slice(&delta.to_be_bytes());
                    out.extend_from_slice(&(locals.len() as u16).to_be_bytes());
                    write_verification_types(&mut out, locals);
                    out.extend_from_slice(&(stack.len() as u16).to_be_bytes());
                    write_verification_types(&mut out, stack);
                }
            }
            previous = frame.offset as i64;
        }
        Ok(out)
    }
}

fn read_verification_types(
    cursor: &mut Cursor<'_>,
    count: usize,
) -> Result<Vec<VerificationType>, TransformError> {
    // Every entry is at least one byte: refuse a count the stream cannot back.
    if count > cursor.remaining() {
        return Err(malformed(format!(
            "verification type count {count} cannot fit in {} remaining bytes",
            cursor.remaining()
        )));
    }
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        out.push(match cursor.u1()? {
            0 => VerificationType::Top,
            1 => VerificationType::Integer,
            2 => VerificationType::Float,
            3 => VerificationType::Double,
            4 => VerificationType::Long,
            5 => VerificationType::Null,
            6 => VerificationType::UninitializedThis,
            7 => VerificationType::Object(cursor.u2()?),
            8 => VerificationType::Uninitialized(cursor.u2()?),
            other => {
                return Err(malformed(format!(
                    "invalid verification type {other}"
                )))
            }
        });
    }
    Ok(out)
}

fn write_verification_types(out: &mut Vec<u8>, types: &[VerificationType]) {
    for ty in types {
        match ty {
            VerificationType::Top => out.push(0),
            VerificationType::Integer => out.push(1),
            VerificationType::Float => out.push(2),
            VerificationType::Double => out.push(3),
            VerificationType::Long => out.push(4),
            VerificationType::Null => out.push(5),
            VerificationType::UninitializedThis => out.push(6),
            VerificationType::Object(index) => {
                out.push(7);
                out.extend_from_slice(&index.to_be_bytes());
            }
            VerificationType::Uninitialized(offset) => {
                out.push(8);
                out.extend_from_slice(&offset.to_be_bytes());
            }
        }
    }
}

// ---------------------------------------------------------------- instruction effects

/// Net operand-stack change of one instruction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct StackEffect {
    pop: u16,
    push: u16,
}

/// Why an instruction has no operand-stack effect.
///
/// The two cases are deliberately distinct: a reserved opcode is a fact about the
/// JVM's opcode space, while an operand that does not resolve is a fact about the
/// class (or about code that was spliced in with a wrong pool index). Collapsing
/// both into "unknown" is what made a bad constant-pool index look like a missing
/// getstatic entry.
#[derive(Debug, Clone, PartialEq, Eq)]
enum EffectError {
    /// The opcode has no modelled effect: reserved/undefined opcodes.
    UnsupportedOpcode { opcode: u8, mnemonic: String },
    /// The opcode's effect depends on an operand that did not resolve to the entry
    /// the opcode needs.
    UnresolvedOperand {
        opcode: u8,
        mnemonic: String,
        reason: String,
    },
}

impl EffectError {
    fn unsupported(insn: &Insn) -> Self {
        EffectError::UnsupportedOpcode {
            opcode: insn.opcode,
            mnemonic: insn.mnemonic.to_string(),
        }
    }

    fn operand(insn: &Insn, reason: impl fmt::Display) -> Self {
        EffectError::UnresolvedOperand {
            opcode: insn.opcode,
            mnemonic: insn.mnemonic.to_string(),
            reason: reason.to_string(),
        }
    }

    fn into_transform_error(self) -> TransformError {
        match self {
            EffectError::UnsupportedOpcode { opcode, mnemonic } => {
                TransformError::UnsupportedOpcode { opcode, mnemonic }
            }
            EffectError::UnresolvedOperand {
                opcode,
                mnemonic,
                reason,
            } => TransformError::PatchRejected {
                reason: format!("{mnemonic} (opcode {opcode:#04x}): {reason}"),
            },
        }
    }
}

impl fmt::Display for EffectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EffectError::UnsupportedOpcode { opcode, mnemonic } => {
                write!(f, "opcode {opcode:#04x} ({mnemonic}) is not supported")
            }
            EffectError::UnresolvedOperand {
                opcode,
                mnemonic,
                reason,
            } => write!(f, "{mnemonic} (opcode {opcode:#04x}): {reason}"),
        }
    }
}

fn operand_index(insn: &Insn) -> Option<u16> {
    match insn.operand {
        Operand::U2(index) => Some(index),
        Operand::InvokeInterface { index, .. } => Some(index),
        Operand::InvokeDynamic { index } => Some(index),
        Operand::MultiArray { index, .. } => Some(index),
        _ => None,
    }
}

/// The constant-pool index an invoke instruction calls, if it has one.
fn invoke_operand_index(insn: &Insn) -> Option<u16> {
    match insn.operand {
        Operand::U2(index) if is_invoke(insn.opcode) => Some(index),
        Operand::InvokeInterface { index, .. } => Some(index),
        _ => None,
    }
}

fn is_invoke(opcode: u8) -> bool {
    matches!(opcode, 0xB6..=0xBA)
}

fn is_field_op(opcode: u8) -> bool {
    matches!(opcode, 0xB2..=0xB5)
}

fn is_branch_opcode(opcode: u8) -> bool {
    matches!(opcode, 0x99..=0xA8 | 0xC6..=0xC9)
}

/// Resolves the method descriptor an invoke instruction calls.
fn invoke_descriptor<'p>(insn: &Insn, pool: &'p ConstantPool) -> Option<&'p str> {
    if insn.opcode == 0xBA {
        let Operand::InvokeDynamic { index } = insn.operand else {
            return None;
        };
        return match pool.get(index)? {
            CpEntry::InvokeDynamic(_, nat) => pool.name_and_type(*nat).map(|(_, d)| d),
            _ => None,
        };
    }
    let index = invoke_operand_index(insn)?;
    pool.member_ref(index).map(|(_, _, descriptor, _)| descriptor)
}

/// Resolves the field descriptor a field instruction touches.
fn field_descriptor<'p>(insn: &Insn, pool: &'p ConstantPool) -> Option<&'p str> {
    let index = operand_index(insn)?;
    let (_, _, descriptor, kind) = pool.member_ref(index)?;
    if kind == "field" {
        Some(descriptor)
    } else {
        None
    }
}

fn ldc_slots(pool: &ConstantPool, index: u16) -> Option<u16> {
    match pool.get(index)? {
        CpEntry::Long(_) | CpEntry::Double(_) => Some(2),
        CpEntry::Integer(_)
        | CpEntry::Float(_)
        | CpEntry::String(_)
        | CpEntry::Class(_)
        | CpEntry::MethodType(_)
        | CpEntry::MethodHandle(..) => Some(1),
        CpEntry::Dynamic(_, nat) => pool.name_and_type(*nat).and_then(|(_, d)| field_slots(d)),
        _ => None,
    }
}

/// Operand-stack effect of every defined opcode.
///
/// This is the fixed table the depth analysis and the replacement check share:
/// `J`/`D` values count as two slots, invoke effects come from the callee descriptor,
/// field effects from the field descriptor. An opcode with no modelled effect and an
/// operand that does not resolve are distinct typed errors ([`EffectError`]), so a
/// bad constant-pool index is never reported as a missing opcode.
fn stack_effect(insn: &Insn, pool: &ConstantPool) -> Result<StackEffect, EffectError> {
    let fixed = |pop: u16, push: u16| Ok(StackEffect { pop, push });
    let field_effect_slots = || -> Result<u16, EffectError> {
        let index = operand_index(insn)
            .ok_or_else(|| EffectError::operand(insn, "has no constant-pool operand"))?;
        match pool.member_ref(index) {
            Some((_, _, descriptor, "field")) => field_slots(descriptor).ok_or_else(|| {
                EffectError::operand(insn, format!("field descriptor {descriptor:?} is not a type"))
            }),
            Some((_, _, _, kind)) => Err(EffectError::operand(
                insn,
                format!("operand #{index} is a {kind} reference, not a field"),
            )),
            None => Err(EffectError::operand(
                insn,
                format!("operand #{index} is not a member reference"),
            )),
        }
    };
    let invoke_effect_slots = || -> Result<(u16, u16), EffectError> {
        let descriptor = invoke_descriptor(insn, pool)
            .ok_or_else(|| EffectError::operand(insn, "operand is not a resolvable method reference"))?;
        let args = method_param_slots(descriptor).ok_or_else(|| {
            EffectError::operand(insn, format!("{descriptor:?} is not a method descriptor"))
        })?;
        let ret = method_return_slots(descriptor).ok_or_else(|| {
            EffectError::operand(insn, format!("{descriptor:?} has no valid return type"))
        })?;
        Ok((args, ret))
    };
    match insn.opcode {
        0x00 => fixed(0, 0),                             // nop
        0x01..=0x08 => fixed(0, 1),                      // aconst_null, iconst_*
        0x09..=0x0A => fixed(0, 2),                      // lconst_*
        0x0B..=0x0D => fixed(0, 1),                      // fconst_*
        0x0E..=0x0F => fixed(0, 2),                      // dconst_*
        0x10 | 0x11 => fixed(0, 1),                      // bipush, sipush
        0x12 | 0x13 => {
            let index = operand_index(insn)
                .ok_or_else(|| EffectError::operand(insn, "has no constant-pool operand"))?;
            let push = ldc_slots(pool, index)
                .ok_or_else(|| EffectError::operand(insn, format!("constant #{index} is not loadable")))?;
            // ldc/ldc_w load one-slot constants; J/D are only reachable through ldc2_w.
            if push != 1 {
                return Err(EffectError::operand(
                    insn,
                    format!("constant #{index} is two slots, use ldc2_w"),
                ));
            }
            fixed(0, push)
        }
        0x14 => {
            let index = operand_index(insn)
                .ok_or_else(|| EffectError::operand(insn, "has no constant-pool operand"))?;
            match pool.get(index) {
                Some(CpEntry::Long(_) | CpEntry::Double(_)) => fixed(0, 2),
                _ => Err(EffectError::operand(
                    insn,
                    format!("constant #{index} is not a long/double"),
                )),
            }
        }
        0x15 | 0x17 | 0x19 => fixed(0, 1),               // iload, fload, aload
        0x16 | 0x18 => fixed(0, 2),                      // lload, dload
        0x1A..=0x1D | 0x22..=0x25 | 0x2A..=0x2D => fixed(0, 1), // *load_n
        0x1E..=0x21 | 0x26..=0x29 => fixed(0, 2),
        0x2E | 0x30 | 0x32..=0x35 => fixed(2, 1),        // iaload, faload, aaload, baload, caload, saload
        0x2F | 0x31 => fixed(2, 2),                      // laload, daload
        0x36 | 0x38 | 0x3A => fixed(1, 0),               // istore, fstore, astore
        0x37 | 0x39 => fixed(2, 0),                      // lstore, dstore
        0x3B..=0x3E | 0x43..=0x46 | 0x4B..=0x4E => fixed(1, 0), // *store_n (1 slot)
        0x3F..=0x42 | 0x47..=0x4A => fixed(2, 0),        // *store_n (2 slots)
        0x4F | 0x51 | 0x53..=0x56 => fixed(3, 0),        // iastore, fastore, aastore, bastore, castore, sastore
        0x50 | 0x52 => fixed(4, 0),                      // lastore, dastore
        0x57 => fixed(1, 0),                             // pop (one category-1 value)
        0x58 => fixed(2, 0),                             // pop2 (one category-2 or two category-1)
        0x59 => fixed(1, 2),                             // dup
        0x5A => fixed(2, 3),                             // dup_x1
        0x5B => fixed(3, 4),                             // dup_x2 (both forms are 3 in, 4 out)
        0x5C => fixed(2, 4),                             // dup2 (two category-1 or one category-2)
        0x5D => fixed(3, 5),                             // dup2_x1 (both forms are 3 in, 5 out)
        0x5E => fixed(4, 6),                             // dup2_x2 (all four forms are 4 in, 6 out)
        0x5F => fixed(2, 2),                             // swap (two category-1)
        0x60 | 0x62 | 0x64 | 0x66 | 0x68 | 0x6A | 0x6C | 0x6E | 0x70 | 0x72 => fixed(2, 1),
        0x61 | 0x63 | 0x65 | 0x67 | 0x69 | 0x6B | 0x6D | 0x6F | 0x71 | 0x73 => fixed(4, 2),
        0x74 | 0x76 => fixed(1, 1),                      // ineg, fneg
        0x75 | 0x77 => fixed(2, 2),                      // lneg, dneg
        0x78 | 0x7A | 0x7C | 0x7E | 0x80 | 0x82 => fixed(2, 1), // ishl, ishr, iushr, iand, ior, ixor
        0x79 | 0x7B | 0x7D => fixed(3, 2),               // lshl, lshr, lushr (long shifted by int)
        0x7F | 0x81 | 0x83 => fixed(4, 2),               // land, lor, lxor (two longs)
        0x84 => fixed(0, 0),                             // iinc (local only)
        0x85 | 0x87 | 0x8C | 0x8D => fixed(1, 2),        // i2l, i2d, f2l, f2d
        0x86 | 0x8B | 0x91..=0x93 => fixed(1, 1),        // i2f, f2i, i2b/c/s
        0x88 | 0x89 | 0x8E | 0x90 => fixed(2, 1),        // l2i, l2f, d2i, d2f
        0x8A | 0x8F => fixed(2, 2),                      // l2d, d2l
        0x94 | 0x97 | 0x98 => fixed(4, 1),               // lcmp, dcmpl, dcmpg
        0x95 | 0x96 => fixed(2, 1),                      // fcmpl, fcmpg
        0x99..=0x9E => fixed(1, 0),                      // if*
        0x9F..=0xA6 => fixed(2, 0),                      // if_icmp*, if_acmp*
        0xA7 => fixed(0, 0),                             // goto
        0xA8 => fixed(0, 1),                             // jsr (the analysis rejects subroutines)
        0xA9 => fixed(0, 0),                             // ret (the analysis rejects subroutines)
        0xAA | 0xAB => fixed(1, 0),                      // tableswitch, lookupswitch (padding is the decoder's)
        0xAC | 0xAE | 0xB0 => fixed(1, 0),               // ireturn, freturn, areturn
        0xAD | 0xAF => fixed(2, 0),                      // lreturn, dreturn
        0xB1 => fixed(0, 0),                             // return
        0xB2 => fixed(0, field_effect_slots()?),         // getstatic
        0xB3 => fixed(field_effect_slots()?, 0),         // putstatic
        0xB4 => fixed(1, field_effect_slots()?),         // getfield
        0xB5 => {
            let slots = field_effect_slots()?;
            fixed(slots + 1, 0)                          // putfield (value + objectref)
        }
        0xB6..=0xBA => {
            let (args, ret) = invoke_effect_slots()?;
            let receiver = if matches!(insn.opcode, 0xB8 | 0xBA) { 0 } else { 1 };
            fixed(args + receiver, ret)
        }
        0xBB => fixed(0, 1),                             // new
        0xBC | 0xBD => fixed(1, 1),                      // newarray, anewarray
        0xBE => fixed(1, 1),                             // arraylength
        0xBF => fixed(1, 0),                             // athrow
        0xC0 | 0xC1 => fixed(1, 1),                      // checkcast, instanceof
        0xC2 | 0xC3 => fixed(1, 0),                      // monitorenter, monitorexit
        0xC4 => match insn.operand {
            Operand::Wide { opcode, .. } => match opcode {
                "iload" | "fload" | "aload" => fixed(0, 1),
                "lload" | "dload" => fixed(0, 2),
                "istore" | "fstore" | "astore" => fixed(1, 0),
                "lstore" | "dstore" => fixed(2, 0),
                "iinc" | "ret" => fixed(0, 0),
                other => Err(EffectError::operand(insn, format!("wide {other} is not a wide form"))),
            },
            _ => Err(EffectError::operand(insn, "expected a wide operand")),
        },
        0xC5 => match insn.operand {
            Operand::MultiArray { index, dimensions } => {
                if dimensions == 0 {
                    return Err(EffectError::operand(insn, "zero dimensions"));
                }
                let name = pool.class_name(index).ok_or_else(|| {
                    EffectError::operand(insn, format!("operand #{index} is not a Class entry"))
                })?;
                let available = name.chars().take_while(|c| *c == '[').count();
                if dimensions as usize > available {
                    return Err(EffectError::operand(
                        insn,
                        format!("{name} has {available} dimension(s), {dimensions} requested"),
                    ));
                }
                fixed(dimensions as u16, 1)
            }
            _ => Err(EffectError::operand(insn, "expected a multianewarray operand")),
        },
        0xC6 | 0xC7 => fixed(1, 0),                      // ifnull, ifnonnull
        0xC8 => fixed(0, 0),                             // goto_w
        0xC9 => fixed(0, 1),                             // jsr_w (the analysis rejects subroutines)
        _ => Err(EffectError::unsupported(insn)),        // 0xCA..=0xFF: reserved/undefined
    }
}

/// True for instructions that move control somewhere other than the next byte:
/// branches, switches, returns, `athrow`, `ret`, and the `wide ret` form.
fn is_control_flow(insn: &Insn) -> bool {
    match insn.operand {
        Operand::Wide { opcode, .. } => opcode == "ret",
        _ => matches!(insn.opcode, 0x99..=0xAB | 0xAC..=0xB1 | 0xBF | 0xC6..=0xC9),
    }
}

/// Local variable slots an instruction touches: `(first slot, slots)`.
fn local_access(insn: &Insn) -> Option<(u16, u16)> {
    match insn.operand {
        Operand::U1(index) => match insn.opcode {
            0x15 | 0x17 | 0x19 | 0x36 | 0x38 | 0x3A | 0xA9 => Some((index as u16, 1)),
            0x16 | 0x18 | 0x37 | 0x39 => Some((index as u16, 2)),
            _ => None, // newarray also uses a u1 operand
        },
        Operand::Iinc(index, _) => Some((index as u16, 1)),
        Operand::Wide { opcode, index, .. } => {
            let slots = match opcode {
                "lload" | "dload" | "lstore" | "dstore" => 2,
                "iload" | "fload" | "aload" | "istore" | "fstore" | "astore" | "iinc"
                | "ret" => 1,
                _ => return None,
            };
            Some((index, slots))
        }
        Operand::None => match insn.opcode {
            0x1A..=0x1D => Some(((insn.opcode - 0x1A) as u16, 1)), // iload_n
            0x1E..=0x21 => Some(((insn.opcode - 0x1E) as u16, 2)), // lload_n
            0x22..=0x25 => Some(((insn.opcode - 0x22) as u16, 1)), // fload_n
            0x26..=0x29 => Some(((insn.opcode - 0x26) as u16, 2)), // dload_n
            0x2A..=0x2D => Some(((insn.opcode - 0x2A) as u16, 1)), // aload_n
            0x3B..=0x3E => Some(((insn.opcode - 0x3B) as u16, 1)), // istore_n
            0x3F..=0x42 => Some(((insn.opcode - 0x3F) as u16, 2)), // lstore_n
            0x43..=0x46 => Some(((insn.opcode - 0x43) as u16, 1)), // fstore_n
            0x47..=0x4A => Some(((insn.opcode - 0x47) as u16, 2)), // dstore_n
            0x4B..=0x4E => Some(((insn.opcode - 0x4B) as u16, 1)), // astore_n
            _ => None,
        },
        _ => None,
    }
}

/// True when the instruction writes a local variable slot.
fn local_write(insn: &Insn) -> bool {
    match insn.operand {
        Operand::Wide { opcode, .. } => matches!(opcode, "istore" | "lstore" | "fstore" | "dstore" | "astore" | "iinc"),
        Operand::Iinc(..) => true,
        Operand::U1(_) => matches!(insn.opcode, 0x36..=0x3A),
        Operand::None => matches!(insn.opcode, 0x3B..=0x4E),
        _ => false,
    }
}

fn validate_operand(insn: &Insn, pool: &ConstantPool) -> Result<(), TransformError> {
    let index = operand_index(insn);
    let member = |expected: &str| -> Result<(), TransformError> {
        let index = index.ok_or_else(|| rejected(format!("{} has no operand", insn.mnemonic)))?;
        match pool.member_ref(index) {
            Some((_, _, _, kind)) if kind == expected => Ok(()),
            Some((_, _, _, kind)) => Err(rejected(format!(
                "{} operand #{index} is a {kind} reference, expected {expected}",
                insn.mnemonic
            ))),
            None => Err(rejected(format!(
                "{} operand #{index} is not a member reference",
                insn.mnemonic
            ))),
        }
    };
    let class = || -> Result<(), TransformError> {
        let index = index.ok_or_else(|| rejected(format!("{} has no operand", insn.mnemonic)))?;
        match pool.get(index) {
            Some(CpEntry::Class(_)) => Ok(()),
            _ => Err(rejected(format!(
                "{} operand #{index} is not a Class entry",
                insn.mnemonic
            ))),
        }
    };
    match insn.opcode {
        0x12 | 0x13 | 0x14 => {
            let index = index.ok_or_else(|| rejected("ldc has no operand"))?;
            match pool.get(index) {
                Some(
                    CpEntry::Integer(_)
                    | CpEntry::Float(_)
                    | CpEntry::Long(_)
                    | CpEntry::Double(_)
                    | CpEntry::String(_)
                    | CpEntry::Class(_)
                    | CpEntry::MethodType(_)
                    | CpEntry::MethodHandle(..)
                    | CpEntry::Dynamic(..),
                ) => Ok(()),
                _ => Err(rejected(format!(
                    "ldc operand #{index} is not loadable"
                ))),
            }
        }
        0xB2..=0xB5 => member("field"),
        0xB6..=0xB9 => {
            let index = index.ok_or_else(|| rejected("invoke has no operand"))?;
            match pool.member_ref(index) {
                Some((_, _, _, "method" | "interface")) => Ok(()),
                _ => Err(rejected(format!(
                    "invoke operand #{index} is not a method reference"
                ))),
            }
        }
        0xBA => {
            let index = index.ok_or_else(|| rejected("invokedynamic has no operand"))?;
            match pool.get(index) {
                Some(CpEntry::InvokeDynamic(..)) => Ok(()),
                _ => Err(rejected(format!(
                    "invokedynamic operand #{index} is not an InvokeDynamic entry"
                ))),
            }
        }
        0xBB | 0xBD | 0xC0 | 0xC1 | 0xC5 => class(),
        _ => Ok(()),
    }
}

// ---------------------------------------------------------------- depth analysis

/// Successor shape of one instruction.
enum Successors {
    End,
    Fall,
    Jump(i64),
    Both(i64),
    Switch(Vec<i64>),
}

fn successors(insn: &Insn) -> Successors {
    match &insn.operand {
        Operand::S2(delta) if is_branch_opcode(insn.opcode) => {
            let target = insn.offset as i64 + *delta as i64;
            if matches!(insn.opcode, 0x99..=0xA6 | 0xC6 | 0xC7) {
                Successors::Both(target)
            } else {
                Successors::Jump(target)
            }
        }
        Operand::S4(delta) => Successors::Jump(insn.offset as i64 + *delta as i64),
        Operand::TableSwitch {
            default, targets, ..
        } => {
            let mut out = Vec::with_capacity(targets.len() + 1);
            out.push(insn.offset as i64 + *default as i64);
            out.extend(targets.iter().map(|t| insn.offset as i64 + *t as i64));
            Successors::Switch(out)
        }
        Operand::LookupSwitch { default, pairs } => {
            let mut out = Vec::with_capacity(pairs.len() + 1);
            out.push(insn.offset as i64 + *default as i64);
            out.extend(pairs.iter().map(|(_, t)| insn.offset as i64 + *t as i64));
            Successors::Switch(out)
        }
        _ => match insn.opcode {
            0xAC..=0xB1 | 0xA9 | 0xBF => Successors::End,
            _ => Successors::Fall,
        },
    }
}

/// Stack depth at an instruction, from the JVM's stack-effect table.
///
/// The algorithm is a worklist over the control-flow graph carrying only depths,
/// merging at joins with `max` (an upper bound, which is all `max_stack` needs):
///
/// 1. seed offset 0 with depth 0, every exception handler with depth 1, every
///    `StackMapTable` frame with its declared stack slots;
/// 2. for each queued instruction `(offset, depth)`, require `depth >= pops`, record
///    the peak `depth + max(0, pushes - pops)`, and propagate `depth - pops + pushes`
///    to the successors (fall through, branch targets, switch targets);
/// 3. depths only grow and are bounded by `u16::MAX`, so the walk terminates; a
///    work budget turns a pathological class into an error instead of a hang;
/// 4. instructions no path reaches are scanned linearly assuming the current global
///    maximum depth, which can only over-estimate `max_stack`.
///
/// Merging with `max` is monotone, so convergence depends entirely on the transfer
/// function being exact: a `stack_effect` that pops too few slots makes a loop cycle
/// net-positive and the depth at its head ratchets by that leak on every lap until the
/// budget trips. The budget is a safety net against malformed input, not the mechanism
/// that stops a valid method - a valid method settles in a handful of passes per
/// instruction (see [`analyze_counted`]).
///
/// `max_locals` is the existing value (a floor) raised by every local slot an
/// instruction addresses. `jsr`/`ret` subroutines are rejected rather than modeled.
fn analyze(code: &CodeAttribute, pool: &ConstantPool) -> Result<(u16, u16), TransformError> {
    analyze_counted(code, pool).map(|(max_stack, max_locals, _)| (max_stack, max_locals))
}

/// [`analyze`] with the worklist pass count returned for tests and tuning.
///
/// The iteration count is the number of instructions processed, not queue pushes: a
/// join that receives an equal depth is not re-queued, so a monotone walk visits each
/// `(offset, depth)` pair at most once.
fn analyze_counted(
    code: &CodeAttribute,
    pool: &ConstantPool,
) -> Result<(u16, u16, usize), TransformError> {
    let insns = bytecode::decode(&code.code)
        .map_err(|error| rejected(format!("cannot analyze bytecode: {error}")))?;
    if insns.is_empty() {
        return Err(rejected("empty bytecode"));
    }
    let lengths = instruction_lengths(&insns, code.code.len());
    let mut by_offset: HashMap<u32, usize> = HashMap::with_capacity(insns.len());
    for (index, insn) in insns.iter().enumerate() {
        by_offset.insert(insn.offset, index);
    }
    for insn in &insns {
        let named = match insn.operand {
            Operand::Wide { opcode: "ret", .. } => Some((insn.opcode, "wide ret".to_string())),
            _ if matches!(insn.opcode, 0xA8 | 0xA9 | 0xC9) => {
                Some((insn.opcode, insn.mnemonic.to_string()))
            }
            _ => None,
        };
        if let Some((opcode, mnemonic)) = named {
            return Err(TransformError::UnsupportedOpcode { opcode, mnemonic });
        }
    }

    let code_len = code.code.len();
    let mut depth: Vec<Option<u32>> = vec![None; code_len];
    let mut queue: VecDeque<u32> = VecDeque::new();
    let seed = |depth: &mut Vec<Option<u32>>, queue: &mut VecDeque<u32>, offset: u32, value: u32| {
        if let Some(slot) = depth.get_mut(offset as usize) {
            if slot.map_or(true, |old| old < value) {
                *slot = Some(value);
                queue.push_back(offset);
            }
        }
    };

    seed(&mut depth, &mut queue, 0, 0);
    for entry in &code.exceptions {
        seed(&mut depth, &mut queue, entry.handler_pc as u32, 1);
    }
    if let Some(index) = code.find_attr(pool, "StackMapTable") {
        let table = StackMapTable::parse(&code.attributes[index].body)?;
        for frame in &table.frames {
            seed(&mut depth, &mut queue, frame.offset, frame.stack_slots() as u32);
        }
    }

    let mut max_stack = 0u32;
    let mut budget = 16usize.saturating_mul(code_len).saturating_add(4096);
    let mut iterations = 0usize;
    while let Some(offset) = queue.pop_front() {
        iterations += 1;
        budget = budget
            .checked_sub(1)
            .ok_or_else(|| rejected("stack depth analysis did not converge"))?;
        let Some(&index) = by_offset.get(&offset) else {
            return Err(rejected(format!(
                "control flow reaches offset {offset}, which is not an instruction"
            )));
        };
        let insn = &insns[index];
        let current = depth[offset as usize].unwrap_or(0);
        let effect = stack_effect(insn, pool).map_err(|error| match error {
            EffectError::UnresolvedOperand {
                mnemonic, reason, ..
            } => rejected(format!("at offset {offset}: {mnemonic}: {reason}")),
            other => other.into_transform_error(),
        })?;
        if current < effect.pop as u32 {
            return Err(rejected(format!(
                "stack underflow at offset {offset} ({} needs {}, has {current})",
                insn.mnemonic, effect.pop
            )));
        }
        let after = current - effect.pop as u32 + effect.push as u32;
        if after > u16::MAX as u32 {
            return Err(rejected(format!(
                "stack depth {} at offset {offset} does not fit u2",
                after
            )));
        }
        max_stack = max_stack.max(current + (effect.push as u32).saturating_sub(effect.pop as u32));
        let next = offset as usize + lengths[index];
        match successors(insn) {
            Successors::End => {}
            Successors::Fall => seed(&mut depth, &mut queue, next as u32, after),
            Successors::Jump(target) => {
                let target = checked_target(target, code_len, &by_offset)?;
                seed(&mut depth, &mut queue, target, after);
            }
            Successors::Both(target) => {
                let target = checked_target(target, code_len, &by_offset)?;
                seed(&mut depth, &mut queue, target, after);
                seed(&mut depth, &mut queue, next as u32, after);
            }
            Successors::Switch(targets) => {
                for target in targets {
                    let target = checked_target(target, code_len, &by_offset)?;
                    seed(&mut depth, &mut queue, target, after);
                }
            }
        }
    }

    // Dead instructions are not reached by the walk above; assume they run at
    // the highest depth seen so the result stays an over-estimate.
    for insn in &insns {
        if depth[insn.offset as usize].is_some() {
            continue;
        }
        if let Ok(effect) = stack_effect(insn, pool) {
            max_stack = max_stack
                .max(effect.pop as u32)
                .saturating_add((effect.push as u32).saturating_sub(effect.pop as u32));
        }
    }

    let mut max_locals = code.max_locals as u32;
    for insn in &insns {
        if let Some((index, slots)) = local_access(insn) {
            max_locals = max_locals.max(index as u32 + slots as u32);
        }
    }
    if max_locals > u16::MAX as u32 {
        return Err(rejected(format!(
            "max_locals {max_locals} does not fit u2"
        )));
    }
    let max_stack = u16::try_from(max_stack)
        .map_err(|_| rejected(format!("max_stack {max_stack} does not fit u2")))?;
    Ok((max_stack, max_locals as u16, iterations))
}

fn checked_target(
    target: i64,
    code_len: usize,
    by_offset: &HashMap<u32, usize>,
) -> Result<u32, TransformError> {
    if target < 0 || target as usize >= code_len {
        return Err(rejected(format!(
            "branch target {target} outside 0..{code_len}"
        )));
    }
    let target = target as u32;
    if !by_offset.contains_key(&target) {
        return Err(rejected(format!(
            "branch target {target} is not an instruction"
        )));
    }
    Ok(target)
}

// ---------------------------------------------------------------- method patcher

/// Maximum number of body edits one method may receive in a patcher session.
pub const MAX_PATCHES_PER_METHOD: usize = 32;
/// Maximum number of bytes one method body may grow by across insertions.
pub const MAX_INSERT_BYTES: usize = 4096;

/// One straight-line sequence spliced before an instruction.
#[derive(Debug, Clone)]
struct Insertion {
    at: usize,
    code: Vec<u8>,
    /// Operand-stack slots already present at `at` that the code may consume.
    stack_floor: u16,
    /// Whether the code may park values in freshly allocated locals (ModifyArg).
    allow_fresh_locals: bool,
}

/// One method body being edited, with caps tracked across edits.
///
/// Every operation re-parses the current bytes, applies one edit, re-encodes the
/// `Code` attribute, then re-parses the result with `ojbs-decomp` and runs
/// [`verify_body`] before the edit is kept. A rejected edit leaves the bytes exactly
/// as they were, so a caller can continue or hand back [`finish`](Self::finish).
/// The rule layer turns an error into "keep the original class" and logs it once.
pub struct MethodPatcher {
    bytes: Vec<u8>,
    method: MethodRef,
    patches: usize,
    inserted_bytes: usize,
}

impl MethodPatcher {
    pub fn new(bytes: &[u8], method: MethodRef) -> Result<Self, TransformError> {
        let body = load_body(bytes, &method)?;
        let own = body.class.internal_name();
        if method.class != own {
            return Err(rejected(format!(
                "method {method} is not declared in class {own}"
            )));
        }
        Ok(Self {
            bytes: bytes.to_vec(),
            method,
            patches: 0,
            inserted_bytes: 0,
        })
    }

    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub fn patches(&self) -> usize {
        self.patches
    }

    pub fn inserted_bytes(&self) -> usize {
        self.inserted_bytes
    }

    pub fn finish(self) -> Vec<u8> {
        self.bytes
    }

    /// Replaces the instruction at `at_offset` with one instruction of the same
    /// encoded length and the same operand-stack effect.
    ///
    /// Checks, all required:
    /// - exactly one instruction decodes from `new_opcode_and_operands`;
    /// - its encoded length equals the old instruction's, so no later offset moves
    ///   and every branch target, exception range, debug entry and frame stays valid;
    /// - neither the old nor the new instruction transfers control (branches,
    ///   switches, returns, `athrow`, `ret`): a blind replacement cannot preserve
    ///   their target or reachability;
    /// - the stack effects match exactly (pops and pushes, `J`/`D` = two slots);
    /// - if either side is an invoke, both are invokes with the same descriptor; if
    ///   either side is a field access, both are field accesses with the same field
    ///   descriptor;
    /// - the new instruction's constant-pool operand has the tag its opcode needs.
    ///
    /// This is structurally frame-preserving. It is not the JVM's type checker: the
    /// replacement must also be type-compatible with the values on the stack there,
    /// which is the caller's responsibility.
    pub fn replace_instruction(
        &mut self,
        at_offset: u32,
        new_opcode_and_operands: &[u8],
    ) -> Result<(), TransformError> {
        if self.patches >= MAX_PATCHES_PER_METHOD {
            return Err(TransformError::TooManyPatches {
                limit: MAX_PATCHES_PER_METHOD,
            });
        }
        let body = load_body(&self.bytes, &self.method)?;
        let pool = &body.class.pool;
        let index = body
            .insns
            .iter()
            .position(|insn| insn.offset == at_offset)
            .ok_or_else(|| rejected(format!("no instruction starts at offset {at_offset}")))?;
        let old = &body.insns[index];
        let old_len = body.lengths[index];
        let new_insns = bytecode::decode(new_opcode_and_operands)
            .map_err(|error| rejected(format!("replacement does not decode: {error}")))?;
        if new_insns.len() != 1 || new_opcode_and_operands.len() != old_len {
            return Err(rejected(format!(
                "replacement must be exactly one instruction of {old_len} byte(s)"
            )));
        }
        let new = &new_insns[0];
        if is_control_flow(old) || is_control_flow(new) {
            return Err(rejected(
                "control-flow instructions are never replaced",
            ));
        }
        let old_effect = stack_effect(old, pool).map_err(EffectError::into_transform_error)?;
        let new_effect = stack_effect(new, pool).map_err(EffectError::into_transform_error)?;
        if old_effect != new_effect {
            return Err(rejected(format!(
                "stack effect differs: {} pops {} pushes {}, {} pops {} pushes {}",
                old.mnemonic,
                old_effect.pop,
                old_effect.push,
                new.mnemonic,
                new_effect.pop,
                new_effect.push
            )));
        }
        if is_invoke(old.opcode) || is_invoke(new.opcode) {
            let old_desc = invoke_descriptor(old, pool);
            let new_desc = invoke_descriptor(new, pool);
            if !(is_invoke(old.opcode) && is_invoke(new.opcode))
                || old_desc.is_none()
                || old_desc != new_desc
            {
                return Err(rejected(
                    "an invoke may only be replaced by an invoke with the same descriptor",
                ));
            }
        }
        if is_field_op(old.opcode) || is_field_op(new.opcode) {
            let old_desc = field_descriptor(old, pool);
            let new_desc = field_descriptor(new, pool);
            if !(is_field_op(old.opcode) && is_field_op(new.opcode))
                || old_desc.is_none()
                || old_desc != new_desc
            {
                return Err(rejected(
                    "a field access may only be replaced by one with the same field descriptor",
                ));
            }
        }
        validate_operand(new, pool)?;

        let start = at_offset as usize;
        let range = start..start + old_len;
        if &body.code.code[range.clone()] == new_opcode_and_operands {
            return Ok(());
        }
        let mut code = body.code;
        code.code[range].copy_from_slice(new_opcode_and_operands);
        let (stack, locals) = analyze(&code, pool)?;
        code.max_stack = code.max_stack.max(stack);
        code.max_locals = code.max_locals.max(locals);
        let out = splice_code(&self.bytes, &body.edit, &code)?;
        verify_body(&out, &self.method)?;
        self.bytes = out;
        self.patches += 1;
        Ok(())
    }

    /// Inserts straight-line, stack-neutral code before the instruction at an
    /// existing `StackMapTable` frame boundary.
    ///
    /// Requirements:
    /// - `frame_offset` is exactly one existing frame offset (the implicit initial
    ///   frame at offset 0 does not count: there must be a `StackMapTable` entry);
    /// - the inserted code decodes, contains no control flow, never pops below its
    ///   insertion point (it may only consume values it pushed itself), ends with a
    ///   net stack effect of zero, writes no local, and only reads locals the frame
    ///   defines as non-`Top`;
    /// - no `tableswitch`/`lookupswitch` starts at or after the insertion point
    ///   (their alignment padding depends on their own offset);
    /// - the total inserted bytes stay under [`MAX_INSERT_BYTES`].
    ///
    /// The frame at the insertion point stays where it is: it describes the state
    /// the inserted code runs under, and straight-line balanced code leaves that
    /// state unchanged for the instruction that follows. Later frames, exception
    /// table entries (offsets strictly past the point; an entry exactly at it keeps
    /// covering the inserted code), line numbers and local-variable ranges are
    /// re-encoded around the shift; every branch delta is recomputed from its
    /// remapped absolute target, so a branch to the insertion point keeps executing
    /// the inserted code (the frame is already there) instead of jumping past it.
    ///
    /// Like [`replace_instruction`](Self::replace_instruction), the check is on
    /// slots and local indices, not on verification types: the inserted code must
    /// still be type-correct at that point in the method.
    pub fn insert_before_frame(
        &mut self,
        frame_offset: u32,
        inserted: &[u8],
    ) -> Result<(), TransformError> {
        self.insert_checked(
            vec![Insertion {
                at: frame_offset as usize,
                code: inserted.to_vec(),
                stack_floor: 0,
                allow_fresh_locals: false,
            }],
            &[],
            None,
            true,
        )
    }

    /// Inserts straight-line code before the instruction at `at`, at any instruction
    /// boundary - not only an existing `StackMapTable` frame.
    ///
    /// `stack_floor` is the number of operand-stack slots already present at `at`
    /// that the code may consume: height accounting starts there and the code must
    /// end at the same height. It may not write the method's existing locals and may
    /// only read argument slots; every other requirement of
    /// [`insert_before_frame`](Self::insert_before_frame) applies, and no new frame
    /// is emitted (the insertion is straight-line).
    pub fn insert_code(
        &mut self,
        at: u32,
        inserted: &[u8],
        stack_floor: u16,
    ) -> Result<(), TransformError> {
        self.insert_checked(
            vec![Insertion {
                at: at as usize,
                code: inserted.to_vec(),
                stack_floor,
                allow_fresh_locals: false,
            }],
            &[],
            None,
            false,
        )
    }

    /// Inserts several independent straight-line sequences in one pass, each before
    /// the instruction at its offset.
    ///
    /// Offsets must be distinct instruction starts inside the body; each sequence
    /// satisfies the rules of [`insert_code`](Self::insert_code) with its own
    /// `stack_floor`. Branches, switches, exception ranges, line numbers, local
    /// variable ranges and frames are remapped once around all insertions.
    pub fn insert_many(
        &mut self,
        insertions: &[(u32, Vec<u8>, u16)],
    ) -> Result<(), TransformError> {
        self.insert_many_with(insertions, false)
    }

    /// [`insert_many`](Self::insert_many) for sequences that park a value in a fresh
    /// local (a slot at or past `max_locals`) before reading it back - the
    /// ModifyReturnValue shuffle.
    fn insert_many_parking(
        &mut self,
        insertions: &[(u32, Vec<u8>, u16)],
    ) -> Result<(), TransformError> {
        self.insert_many_with(insertions, true)
    }

    fn insert_many_with(
        &mut self,
        insertions: &[(u32, Vec<u8>, u16)],
        allow_fresh_locals: bool,
    ) -> Result<(), TransformError> {
        let mut prepared: Vec<Insertion> = insertions
            .iter()
            .map(|(at, code, floor)| Insertion {
                at: *at as usize,
                code: code.clone(),
                stack_floor: *floor,
                allow_fresh_locals,
            })
            .collect();
        prepared.sort_by_key(|insertion| insertion.at);
        self.insert_checked(prepared, &[], None, false)
    }

    /// Puts one sequence at the head of the method with a new full frame at
    /// `frame_at` (an offset inside `code`), so a branch inside the inserted code has
    /// a target. `stack_map_name` is the constant-pool index of the `StackMapTable`
    /// Utf8 entry, used only when the method has no stack map yet.
    fn insert_cancellable_head(
        &mut self,
        code: &[u8],
        frame_at: usize,
        frame: FrameKind,
        stack_map_name: u16,
    ) -> Result<(), TransformError> {
        self.insert_checked(
            vec![Insertion {
                at: 0,
                code: code.to_vec(),
                stack_floor: 0,
                allow_fresh_locals: false,
            }],
            &[(frame_at, frame)],
            Some(stack_map_name),
            false,
        )
    }

    fn insert_checked(
        &mut self,
        mut insertions: Vec<Insertion>,
        extra_frames: &[(usize, FrameKind)],
        stack_map_name: Option<u16>,
        require_frame: bool,
    ) -> Result<(), TransformError> {
        if self.patches.saturating_add(insertions.len()) > MAX_PATCHES_PER_METHOD {
            return Err(TransformError::TooManyPatches {
                limit: MAX_PATCHES_PER_METHOD,
            });
        }
        if insertions.is_empty() {
            return Err(rejected("no insertion was requested"));
        }
        if insertions.iter().any(|insertion| insertion.code.is_empty()) {
            return Err(rejected("inserted code is empty"));
        }
        let added_total: usize = insertions.iter().map(|insertion| insertion.code.len()).sum();
        let total = self.inserted_bytes.saturating_add(added_total);
        if total > MAX_INSERT_BYTES {
            return Err(TransformError::InsertTooLarge {
                len: total,
                limit: MAX_INSERT_BYTES,
            });
        }
        let body = load_body(&self.bytes, &self.method)?;
        let mut code = body.code;
        let pool = &body.class.pool;
        let code_len = code.code.len();

        // Sorted, distinct, real instruction starts: everything below assumes it.
        insertions.sort_by_key(|insertion| insertion.at);
        for pair in insertions.windows(2) {
            if pair[0].at == pair[1].at {
                return Err(rejected(format!("two insertions at offset {}", pair[0].at)));
            }
        }
        let starts: HashSet<u32> = body.insns.iter().map(|insn| insn.offset).collect();
        for insertion in &insertions {
            if insertion.at >= code_len {
                return Err(rejected(format!(
                    "insertion offset {} is past the method body",
                    insertion.at
                )));
            }
            if !starts.contains(&(insertion.at as u32)) {
                return Err(rejected(format!(
                    "offset {} is not an instruction start",
                    insertion.at
                )));
            }
        }

        let table = match code.find_attr(pool, "StackMapTable") {
            Some(index) => Some((index, StackMapTable::parse(&code.attributes[index].body)?)),
            None => None,
        };
        for insertion in &insertions {
            // The cancellable-head template carries its own forward branch and early
            // return, generated from the target descriptor rather than config, so the
            // straight-line checker does not apply to it. Frame insertion, offset
            // re-encoding and the structural verification below still run.
            if !extra_frames.is_empty() {
                break;
            }
            let at = insertion.at;
            let locals = if require_frame {
                let frames = table
                    .as_ref()
                    .map(|(_, table)| table)
                    .ok_or_else(|| rejected("method has no StackMapTable"))?;
                let frame_index = frames
                    .frames
                    .iter()
                    .position(|frame| frame.offset as usize == at)
                    .ok_or_else(|| {
                        rejected(format!(
                            "offset {at} is not an existing StackMapTable frame boundary"
                        ))
                    })?;
                frame_locals(&frames.frames, frame_index, &initial_locals(&body.edit, &self.method))
            } else {
                initial_locals(&body.edit, &self.method)
            };
            check_inserted(
                &insertion.code,
                pool,
                &locals,
                insertion.stack_floor,
                insertion.allow_fresh_locals,
            )?;
        }
        if !extra_frames.is_empty() && table.is_none() && stack_map_name.is_none() {
            return Err(rejected("new frames need a StackMapTable name index"));
        }

        let insns = &body.insns;
        if insns.iter().any(|insn| {
            matches!(insn.opcode, 0xAA | 0xAB)
                && insertions
                    .iter()
                    .any(|insertion| insn.offset as usize >= insertion.at)
        }) {
            return Err(rejected(
                "insertion before a tableswitch/lookupswitch would change its alignment padding",
            ));
        }
        let new_len = code_len + added_total;
        if new_len > 0xFFFF {
            return Err(rejected("code_length would exceed 65535"));
        }

        // Cumulative shift of an absolute offset. Strictly-before for branch targets,
        // exception entries, frames and local-variable range ends (an offset exactly at
        // an insertion keeps pointing at the inserted code); at-or-before for line
        // numbers and local-variable range starts (they describe the instruction that
        // moved).
        let shift_before = |offset: i64| -> i64 {
            let mut shifted = offset;
            for insertion in &insertions {
                if (insertion.at as i64) < offset {
                    shifted += insertion.code.len() as i64;
                }
            }
            shifted
        };
        let shift_at_or_before = |offset: i64| -> i64 {
            let mut shifted = offset;
            for insertion in &insertions {
                if (insertion.at as i64) <= offset {
                    shifted += insertion.code.len() as i64;
                }
            }
            shifted
        };

        // New body: instruction by instruction, splicing each sequence before its
        // instruction.
        let mut new_code = Vec::with_capacity(new_len);
        let mut pending = insertions.iter().peekable();
        for (index, insn) in insns.iter().enumerate() {
            let position = insn.offset as usize;
            while let Some(insertion) = pending.peek() {
                if insertion.at != position {
                    break;
                }
                new_code.extend_from_slice(&insertion.code);
                pending.next();
            }
            new_code.extend_from_slice(&code.code[position..position + body.lengths[index]]);
        }

        for insn in insns {
            let position = insn.offset as usize;
            let new_position = shift_at_or_before(position as i64) as usize;
            match &insn.operand {
                Operand::S2(delta) if is_branch_opcode(insn.opcode) => {
                    let target = position as i64 + *delta as i64;
                    let new_target = shift_before(target);
                    let new_delta = i16::try_from(new_target - new_position as i64)
                        .map_err(|_| rejected("branch offset overflows i16"))?;
                    write_u2(&mut new_code, new_position + 1, new_delta as u16);
                }
                Operand::S4(delta) => {
                    let target = position as i64 + *delta as i64;
                    let new_target = shift_before(target);
                    let new_delta = i32::try_from(new_target - new_position as i64)
                        .map_err(|_| rejected("branch offset overflows i32"))?;
                    write_u4(&mut new_code, new_position + 1, new_delta as u32);
                }
                Operand::TableSwitch { .. } | Operand::LookupSwitch { .. } => {
                    rewrite_switch_at(&mut new_code, insn, new_position, &shift_before)?;
                }
                _ => {}
            }
        }

        for entry in &mut code.exceptions {
            entry.start_pc = remap_u16(entry.start_pc, &shift_before)?;
            entry.end_pc = remap_u16(entry.end_pc, &shift_before)?;
            entry.handler_pc = remap_u16(entry.handler_pc, &shift_before)?;
        }

        if let Some(index) = code.find_attr(pool, "LineNumberTable") {
            let mut numbers = code.attributes[index].body.clone();
            let count = read_u2(&numbers, 0)? as usize;
            for entry in 0..count {
                let at_entry = 2 + entry * 4;
                let start = read_u2(&numbers, at_entry)?;
                write_u2(&mut numbers, at_entry, remap_u16(start, &shift_at_or_before)?);
            }
            code.attributes[index].body = numbers;
        }
        for name in ["LocalVariableTable", "LocalVariableTypeTable"] {
            if let Some(index) = code.find_attr(pool, name) {
                let mut variables = code.attributes[index].body.clone();
                let count = read_u2(&variables, 0)? as usize;
                for entry in 0..count {
                    let at_entry = 2 + entry * 10;
                    let start = read_u2(&variables, at_entry)? as i64;
                    let end = start + read_u2(&variables, at_entry + 2)? as i64;
                    // A range follows the same label semantics as ASM: an insertion
                    // at its start moves the start (the variable's first
                    // instruction moved), an insertion at its end stays outside it
                    // (the range ends where the inserted code begins), and one
                    // strictly inside extends it (the variable is still live across
                    // the inserted code).
                    let (new_start, new_end) = if end > start {
                        (shift_at_or_before(start), shift_before(end))
                    } else {
                        let shifted = shift_at_or_before(start);
                        (shifted, shifted)
                    };
                    if new_end < new_start || new_end > new_len as i64 {
                        return Err(rejected(format!(
                            "local variable range {start}..{end} does not survive the insertion"
                        )));
                    }
                    let new_length = u16::try_from(new_end - new_start)
                        .map_err(|_| rejected("local variable length does not fit u2"))?;
                    let new_start = u16::try_from(new_start)
                        .map_err(|_| rejected("local variable offset does not fit u2"))?;
                    write_u2(&mut variables, at_entry, new_start);
                    write_u2(&mut variables, at_entry + 2, new_length);
                }
                code.attributes[index].body = variables;
            }
        }

        if let Some((table_index, mut map)) = table {
            for frame in &mut map.frames {
                frame.offset = remap_u32(frame.offset, &shift_before)?;
            }
            for (relative, kind) in extra_frames {
                let offset = (insertions[0].at + relative) as u32;
                let position = map
                    .frames
                    .iter()
                    .position(|frame| frame.offset > offset)
                    .unwrap_or(map.frames.len());
                map.frames.insert(
                    position,
                    Frame {
                        offset,
                        kind: kind.clone(),
                    },
                );
            }
            code.attributes[table_index].body = map.encode()?;
        } else if !extra_frames.is_empty() {
            let mut map = StackMapTable { frames: Vec::new() };
            for (relative, kind) in extra_frames {
                map.frames.push(Frame {
                    offset: *relative as u32,
                    kind: kind.clone(),
                });
            }
            map.frames.sort_by_key(|frame| frame.offset);
            code.attributes.push(RawCodeAttribute {
                name_index: stack_map_name.expect("checked above"),
                body: map.encode()?,
            });
        }
        code.code = new_code;
        let (stack, locals_needed) = analyze(&code, pool)?;
        code.max_stack = code.max_stack.max(stack);
        code.max_locals = code.max_locals.max(locals_needed);
        let out = splice_code(&self.bytes, &body.edit, &code)?;
        verify_body(&out, &self.method)?;
        self.bytes = out;
        self.patches += insertions.len();
        self.inserted_bytes += added_total;
        Ok(())
    }

    /// Retargets every invoke of `from` in this method to `to`.
    ///
    /// The descriptor must be identical: that is what makes the edit
    /// frame-preserving, since the operand stack shape at the call site cannot
    /// change. (Identical *slot* counts are not enough - the verifier checks types,
    /// and this unit does not resolve the class hierarchy.) The entry kind
    /// (`Methodref` vs `InterfaceMethodref`) follows the call site, not the target.
    ///
    /// If the called `Methodref` is referenced only by these call sites, its
    /// constant-pool entry is rewritten in place and the operands stay untouched.
    /// Otherwise a new `Methodref` is appended (reusing any existing
    /// class/NameAndType constants) and only this method's operands are retargeted,
    /// so other callers of the old entry keep calling it. Classes with `Dynamic` or
    /// `InvokeDynamic` entries always take the append path because a bootstrap
    /// argument could reference the `Methodref` in a way this code does not count.
    pub fn redirect_invocation(
        &mut self,
        from: &MethodRef,
        to: &MethodRef,
    ) -> Result<(), TransformError> {
        if from == to {
            return Ok(());
        }
        if from.descriptor != to.descriptor {
            return Err(rejected(format!(
                "descriptor mismatch: {from} and {to} have different stack shapes"
            )));
        }
        let body = load_body(&self.bytes, &self.method)?;
        let pool = &body.class.pool;
        let sites: Vec<u16> = body
            .insns
            .iter()
            .filter_map(|insn| {
                let index = invoke_operand_index(insn)?;
                let (class, name, descriptor, kind) = pool.member_ref(index)?;
                if kind == "field" {
                    return None;
                }
                (class == from.class && name == from.name && descriptor == from.descriptor)
                    .then_some(index)
            })
            .collect();
        if sites.is_empty() {
            return Ok(());
        }
        if self.patches + sites.len() > MAX_PATCHES_PER_METHOD {
            return Err(TransformError::TooManyPatches {
                limit: MAX_PATCHES_PER_METHOD,
            });
        }
        let mut distinct = sites.clone();
        distinct.sort_unstable();
        distinct.dedup();

        let raw = RawPool::parse(&self.bytes)?;
        let in_place = distinct.len() == 1
            && methodref_reference_count(&body.class, raw.count, distinct[0]) == sites.len()
            && !has_dynamic_constants(&body.class, raw.count);

        let mut builder = PoolBuilder::new(pool, raw.count);
        let target_class = builder.class(&to.class)?;
        let target_nat = builder.name_and_type(&to.name, &to.descriptor)?;
        let mut target_ref = None;
        if !in_place {
            let interface = distinct.iter().any(|&index| {
                matches!(pool.get(index), Some(CpEntry::InterfaceMethodRef(..)))
            });
            target_ref = Some(builder.method_ref(target_class, target_nat, interface)?);
        }
        let entries = builder.into_entries();
        let mut out = append_pool(&self.bytes, &entries)?;

        if in_place {
            let rewritten = RawPool::parse(&out)?;
            let entry = rewritten
                .entries
                .iter()
                .find(|entry| entry.index == distinct[0])
                .ok_or_else(|| malformed("method reference vanished during rewrite"))?;
            let at = entry.offset;
            write_u2(&mut out, at + 1, target_class);
            write_u2(&mut out, at + 3, target_nat);
            ClassFile::parse(&out).map_err(malformed)?;
            verify_body(&out, &self.method)?;
        } else {
            let target = target_ref.expect("target reference allocated");
            let patched = load_body(&out, &self.method)?;
            let target_pool = &patched.class.pool;
            let mut edited = patched.code;
            for insn in &patched.insns {
                let Some(index) = invoke_operand_index(insn) else {
                    continue;
                };
                let Some((class, name, descriptor, kind)) = target_pool.member_ref(index) else {
                    continue;
                };
                if kind == "field"
                    || class != from.class
                    || name != from.name
                    || descriptor != from.descriptor
                {
                    continue;
                }
                write_u2(&mut edited.code, insn.offset as usize + 1, target);
            }
            let (stack, locals) = analyze(&edited, target_pool)?;
            edited.max_stack = edited.max_stack.max(stack);
            edited.max_locals = edited.max_locals.max(locals);
            out = splice_code(&out, &patched.edit, &edited)?;
            verify_body(&out, &self.method)?;
        }
        self.bytes = out;
        self.patches += sites.len();
        Ok(())
    }

    /// Rewrites one INVOKE (virtual/special/static), FIELD get/put site to a
    /// `invokestatic` of `to`.
    ///
    /// The stack shape must be identical: `to`'s parameter slots equal what the site
    /// pops (receiver included) and its return slots equal what the site pushes. The
    /// opcode and the constant-pool operand are rewritten in place, so no offset
    /// moves. `new` is refused: the JVM requires the uninitialized object to be
    /// initialized by its `<init>` call, which a factory cannot satisfy.
    pub fn redirect_member(&mut self, at_offset: u32, to: &MethodRef) -> Result<(), TransformError> {
        if self.patches >= MAX_PATCHES_PER_METHOD {
            return Err(TransformError::TooManyPatches {
                limit: MAX_PATCHES_PER_METHOD,
            });
        }
        let body = load_body(&self.bytes, &self.method)?;
        let pool = &body.class.pool;
        let insn = body
            .insns
            .iter()
            .find(|insn| insn.offset == at_offset)
            .ok_or_else(|| rejected(format!("no instruction starts at offset {at_offset}")))?;
        if insn.opcode == 0xBB {
            return Err(rejected(
                "redirect at new is not supported: the JVM requires the uninitialized object to be initialized by <init>",
            ));
        }
        if !matches!(insn.opcode, 0xB2..=0xB8) {
            return Err(rejected(format!(
                "{} is not a redirectable member access",
                insn.mnemonic
            )));
        }
        let old_effect = stack_effect(insn, pool).map_err(EffectError::into_transform_error)?;
        let new_effect = StackEffect {
            pop: method_param_slots(&to.descriptor).ok_or_else(|| {
                rejected(format!("invalid callback descriptor {:?}", to.descriptor))
            })?,
            push: method_return_slots(&to.descriptor).ok_or_else(|| {
                rejected(format!("invalid callback descriptor {:?}", to.descriptor))
            })?,
        };
        if old_effect != new_effect {
            return Err(rejected(format!(
                "stack shape differs: {} pops {} pushes {}, callback pops {} pushes {}",
                insn.mnemonic, old_effect.pop, old_effect.push, new_effect.pop, new_effect.push
            )));
        }
        let raw = RawPool::parse(&self.bytes)?;
        let mut builder = PoolBuilder::new(pool, raw.count);
        let class_index = builder.class(&to.class)?;
        let nat = builder.name_and_type(&to.name, &to.descriptor)?;
        let target = builder.method_ref(class_index, nat, false)?;
        let entries = builder.into_entries();
        let mut out = append_pool(&self.bytes, &entries)?;

        let patched = load_body(&out, &self.method)?;
        let position = patched
            .insns
            .iter()
            .position(|insn| insn.offset == at_offset)
            .ok_or_else(|| malformed("instruction vanished during redirect"))?;
        if patched.lengths[position] != 3 {
            return Err(rejected(
                "redirect needs a three-byte instruction (invoke/field/new)",
            ));
        }
        let mut code = patched.code;
        code.code[at_offset as usize] = 0xB8; // invokestatic
        write_u2(&mut code.code, at_offset as usize + 1, target);
        let (stack, locals) = analyze(&code, &patched.class.pool)?;
        code.max_stack = code.max_stack.max(stack);
        code.max_locals = code.max_locals.max(locals);
        out = splice_code(&out, &patched.edit, &code)?;
        verify_body(&out, &self.method)?;
        self.bytes = out;
        self.patches += 1;
        Ok(())
    }

    /// Rewrites a `new <class>; dup; invokespecial <class>.<init>()V` triple to construct
    /// `replacement` instead.
    ///
    /// Both constant-pool operands are rewritten in place - the `new` Class entry and the
    /// `<init>` Methodref - so no instruction moves and the operand stack shape is
    /// unchanged. `replacement` must extend the original class and declare a no-arg
    /// constructor; like [`redirect_invocation`](Self::redirect_invocation), this unit
    /// cannot resolve the class hierarchy, so the caller owns that requirement. A branch
    /// into the middle of the triple is refused (the uninitialized object would be
    /// re-initialized on one path).
    pub fn retarget_constructor(
        &mut self,
        at_new: u32,
        replacement_class: u16,
        replacement_init: u16,
    ) -> Result<(), TransformError> {
        if self.patches >= MAX_PATCHES_PER_METHOD {
            return Err(TransformError::TooManyPatches {
                limit: MAX_PATCHES_PER_METHOD,
            });
        }
        let body = load_body(&self.bytes, &self.method)?;
        let pool = &body.class.pool;
        let position = body
            .insns
            .iter()
            .position(|insn| insn.offset == at_new)
            .ok_or_else(|| rejected(format!("no instruction starts at offset {at_new}")))?;
        let new = &body.insns[position];
        let dup = body
            .insns
            .get(position + 1)
            .ok_or_else(|| rejected("new is not followed by dup; invokespecial"))?;
        let init = body
            .insns
            .get(position + 2)
            .ok_or_else(|| rejected("new is not followed by dup; invokespecial"))?;
        if new.opcode != 0xBB || dup.opcode != 0x59 || init.opcode != 0xB7 {
            return Err(rejected("expected new; dup; invokespecial"));
        }
        let original = operand_index(new)
            .and_then(|index| pool.class_name(index))
            .ok_or_else(|| rejected("new operand is not a class reference"))?;
        let init_index = operand_index(init)
            .ok_or_else(|| rejected("invokespecial has no operand"))?;
        match pool.member_ref(init_index) {
            Some((owner, "<init>", "()V", "method")) if owner == original => {}
            _ => {
                return Err(rejected(
                    "the constructor does not belong to the allocated class or is not ()V",
                ))
            }
        }
        match pool.get(replacement_class) {
            Some(CpEntry::Class(_)) => {}
            _ => return Err(rejected("replacement class index is not a Class entry")),
        }
        match pool.member_ref(replacement_init) {
            Some((_, "<init>", "()V", "method")) => {}
            _ => return Err(rejected("replacement constructor is not a Methodref <init>()V")),
        }
        for insn in &body.insns {
            for target in branch_targets(insn) {
                if target == dup.offset as i64 || target == init.offset as i64 {
                    return Err(rejected(
                        "a branch targets the middle of the constructor sequence",
                    ));
                }
            }
        }
        let mut code = body.code;
        write_u2(&mut code.code, at_new as usize + 1, replacement_class);
        write_u2(&mut code.code, init.offset as usize + 1, replacement_init);
        let (stack, locals) = analyze(&code, pool)?;
        code.max_stack = code.max_stack.max(stack);
        code.max_locals = code.max_locals.max(locals);
        let out = splice_code(&self.bytes, &body.edit, &code)?;
        verify_body(&out, &self.method)?;
        self.bytes = out;
        self.patches += 1;
        Ok(())
    }

    /// Replaces one argument of the invoke at `at` with `callback(arg)`: arguments
    /// pushed above it are parked in fresh locals, the callback replaces it, then they
    /// are reloaded. `callback_index` must name a `(<arg>)<arg>` method in the pool.
    pub fn modify_argument(
        &mut self,
        at: u32,
        arg_index: usize,
        callback_index: u16,
    ) -> Result<(), TransformError> {
        let body = load_body(&self.bytes, &self.method)?;
        let pool = &body.class.pool;
        let insn = body
            .insns
            .iter()
            .find(|insn| insn.offset == at)
            .ok_or_else(|| rejected(format!("no instruction starts at offset {at}")))?;
        let descriptor = invoke_descriptor(insn, pool)
            .ok_or_else(|| rejected("modify-arg needs an invoke with a resolvable descriptor"))?
            .to_string();
        let args = method_args(&descriptor);
        let arg = *args.get(arg_index).ok_or_else(|| {
            rejected(format!("argument {arg_index} does not exist in {descriptor}"))
        })?;
        let expected = format!("({arg}){arg}");
        let actual = pool
            .member_ref(callback_index)
            .map(|(_, _, descriptor, _)| descriptor.to_string());
        if actual.as_deref() != Some(expected.as_str()) {
            return Err(rejected(format!(
                "callback descriptor {actual:?} does not match the argument type {expected}"
            )));
        }
        let mut code = Vec::new();
        let mut fresh = body.code.max_locals;
        let mut stored: Vec<(&str, u16)> = Vec::new();
        for ty in args[arg_index + 1..].iter().rev() {
            push_store(&mut code, ty, fresh)?;
            stored.push((ty, fresh));
            fresh = fresh
                .checked_add(field_slots(ty).unwrap_or(1))
                .ok_or_else(|| rejected("fresh local slots overflow"))?;
        }
        code.push(0xB8);
        code.extend_from_slice(&callback_index.to_be_bytes());
        for (ty, slot) in stored.iter().rev() {
            push_load(&mut code, ty, *slot)?;
        }
        let floor = method_param_slots(&descriptor).unwrap_or(0)
            + if matches!(insn.opcode, 0xB8 | 0xBA) {
                0
            } else {
                1
            };
        self.insert_checked(
            vec![Insertion {
                at: at as usize,
                code,
                stack_floor: floor,
                allow_fresh_locals: true,
            }],
            &[],
            None,
            false,
        )
    }

    /// Replaces the whole method body with `[load args][invokestatic callback]
    /// [return]`, dropping the original code, exception table and stack map.
    ///
    /// `callback_index` must name a method whose descriptor matches the target's
    /// arguments and return type (`this` included only when `takes_receiver`). Must be
    /// the first edit on the patcher; the result is re-parsed and re-verified.
    pub fn overwrite_with_callback(
        &mut self,
        callback_index: u16,
        takes_receiver: bool,
    ) -> Result<(), TransformError> {
        if self.patches > 0 {
            return Err(rejected("overwrite must be the first edit of a method"));
        }
        let body = load_body(&self.bytes, &self.method)?;
        let pool = &body.class.pool;
        let instance = body.edit.access_flags & ojbs_decomp::classfile::ACC_STATIC == 0;
        if takes_receiver && !instance {
            return Err(rejected("a static method has no receiver"));
        }
        let mut code = Vec::new();
        let mut slot = 0u16;
        if instance {
            if takes_receiver {
                push_load(&mut code, &format!("L{};", body.class.internal_name()), 0)?;
            }
            slot = 1;
        }
        for arg in method_args(&self.method.descriptor) {
            push_load(&mut code, arg, slot)?;
            slot = slot
                .checked_add(field_slots(arg).unwrap_or(1))
                .ok_or_else(|| rejected("argument slots overflow"))?;
        }
        code.push(0xB8);
        code.extend_from_slice(&callback_index.to_be_bytes());
        let ret = return_type(&self.method.descriptor);
        code.push(
            return_opcode(ret)
                .ok_or_else(|| rejected(format!("unsupported return type {ret:?}")))?,
        );
        let mut replacement = CodeAttribute {
            max_stack: 0,
            max_locals: 0,
            code,
            exceptions: Vec::new(),
            attributes: Vec::new(),
        };
        let (stack, locals) = analyze(&replacement, pool)?;
        replacement.max_stack = stack;
        replacement.max_locals = locals.max(slot);
        let out = splice_code(&self.bytes, &body.edit, &replacement)?;
        verify_body(&out, &self.method)?;
        self.bytes = out;
        self.patches += 1;
        Ok(())
    }
}

/// One-shot form of [`MethodPatcher::replace_instruction`].
pub fn replace_instruction(
    bytes: &[u8],
    method: &MethodRef,
    at_offset: u32,
    new_opcode_and_operands: &[u8],
) -> Result<Vec<u8>, TransformError> {
    let mut patcher = MethodPatcher::new(bytes, method.clone())?;
    patcher.replace_instruction(at_offset, new_opcode_and_operands)?;
    Ok(patcher.finish())
}

/// One-shot form of [`MethodPatcher::redirect_invocation`].
pub fn redirect_invocation(
    bytes: &[u8],
    method: &MethodRef,
    from: &MethodRef,
    to: &MethodRef,
) -> Result<Vec<u8>, TransformError> {
    let mut patcher = MethodPatcher::new(bytes, method.clone())?;
    patcher.redirect_invocation(from, to)?;
    Ok(patcher.finish())
}

/// One-shot form of [`MethodPatcher::insert_before_frame`].
pub fn insert_before_frame(
    bytes: &[u8],
    method: &MethodRef,
    frame_offset: u32,
    inserted: &[u8],
) -> Result<Vec<u8>, TransformError> {
    let mut patcher = MethodPatcher::new(bytes, method.clone())?;
    patcher.insert_before_frame(frame_offset, inserted)?;
    Ok(patcher.finish())
}

fn remap_u16(value: u16, shift: &dyn Fn(i64) -> i64) -> Result<u16, TransformError> {
    u16::try_from(shift(value as i64))
        .map_err(|_| rejected(format!("offset {value} does not fit u2")))
}

fn remap_u32(value: u32, shift: &dyn Fn(i64) -> i64) -> Result<u32, TransformError> {
    u32::try_from(shift(value as i64))
        .map_err(|_| rejected(format!("offset {value} does not fit u4")))
}

/// Rewrites a switch's default and case offsets after an insertion moved it.
fn rewrite_switch_at(
    code: &mut [u8],
    insn: &Insn,
    new_position: usize,
    shift: &dyn Fn(i64) -> i64,
) -> Result<(), TransformError> {
    let position = insn.offset as usize;
    let pad = (4 - ((new_position + 1) % 4)) % 4;
    let base = new_position + 1 + pad;
    let rewrite = |delta: i32| -> Result<i32, TransformError> {
        let target = position as i64 + delta as i64;
        let new_target = shift(target);
        i32::try_from(new_target - new_position as i64)
            .map_err(|_| rejected("switch offset overflows i32"))
    };
    match &insn.operand {
        Operand::TableSwitch {
            default, targets, ..
        } => {
            write_u4(code, base, rewrite(*default)? as u32);
            for (index, target) in targets.iter().enumerate() {
                write_u4(code, base + 12 + index * 4, rewrite(*target)? as u32);
            }
        }
        Operand::LookupSwitch { default, pairs } => {
            write_u4(code, base, rewrite(*default)? as u32);
            for (index, (_, target)) in pairs.iter().enumerate() {
                write_u4(code, base + 8 + index * 8 + 4, rewrite(*target)? as u32);
            }
        }
        _ => {}
    }
    Ok(())
}

/// The frame's locals with the method's implicit initial locals as the base.
fn frame_locals(
    frames: &[Frame],
    index: usize,
    initial: &[VerificationType],
) -> Vec<VerificationType> {
    let mut locals = initial.to_vec();
    for (position, frame) in frames.iter().enumerate() {
        match &frame.kind {
            FrameKind::Same | FrameKind::SameLocals1 { .. } => {}
            FrameKind::Chop { removed } => {
                for _ in 0..*removed {
                    locals.pop();
                }
            }
            FrameKind::Append { locals: added } => locals.extend(added.iter().copied()),
            FrameKind::Full { locals: full, .. } => locals = full.clone(),
        }
        if position == index {
            break;
        }
    }
    locals
}

/// Initial locals of a method: `this` (unless static) followed by the arguments.
fn initial_locals(edit: &MethodEdit, method: &MethodRef) -> Vec<VerificationType> {
    let mut locals = Vec::new();
    if edit.access_flags & ojbs_decomp::classfile::ACC_STATIC == 0 {
        locals.push(VerificationType::Object(0));
    }
    let bytes = method.descriptor.as_bytes();
    let mut at = 1usize;
    while let Some(&first) = bytes.get(at) {
        if first == b')' {
            break;
        }
        let start = at;
        if !parse_field_type(bytes, &mut at) {
            break;
        }
        locals.push(match bytes[start] {
            b'J' => VerificationType::Long,
            b'D' => VerificationType::Double,
            b'F' => VerificationType::Float,
            b'B' | b'C' | b'I' | b'S' | b'Z' => VerificationType::Integer,
            _ => VerificationType::Object(0),
        });
    }
    locals
}

/// Per-slot "defined by the frame" flags; `Long`/`Double` define both slots.
fn usable_slots(locals: &[VerificationType]) -> Vec<bool> {
    let mut out = Vec::new();
    for ty in locals {
        for _ in 0..ty.slots() {
            out.push(*ty != VerificationType::Top);
        }
    }
    out
}

/// Validates code that will run at an insertion point.
///
/// `stack_floor` is the number of slots already on the operand stack that the code
/// may consume; the code must end at the same height. `allow_fresh_locals` permits
/// parking values in slots at or beyond `locals.len()` as long as they are written
/// before they are read (ModifyArg's shuffle).
fn check_inserted(
    inserted: &[u8],
    pool: &ConstantPool,
    locals: &[VerificationType],
    stack_floor: u16,
    allow_fresh_locals: bool,
) -> Result<(), TransformError> {
    let usable = usable_slots(locals);
    let insns = bytecode::decode(inserted)
        .map_err(|error| rejected(format!("inserted code does not decode: {error}")))?;
    if insns.is_empty() {
        return Err(rejected("inserted code is empty"));
    }
    let mut written: HashSet<u16> = HashSet::new();
    let mut height = stack_floor;
    for insn in &insns {
        if is_control_flow(insn) {
            return Err(rejected(format!(
                "inserted code may not contain control flow ({})",
                insn.mnemonic
            )));
        }
        let effect = stack_effect(insn, pool).map_err(EffectError::into_transform_error)?;
        if height < effect.pop {
            return Err(rejected(format!(
                "inserted code ({}) consumes the stack below its insertion point",
                insn.mnemonic
            )));
        }
        height = height - effect.pop + effect.push;
        if let Some((index, slots)) = local_access(insn) {
            let range = index..index.saturating_add(slots);
            if local_write(insn) {
                if !allow_fresh_locals || range.clone().any(|slot| (slot as usize) < usable.len()) {
                    return Err(rejected(format!("inserted code writes local {index}")));
                }
                written.extend(range);
                continue;
            }
            for slot in range {
                let defined = usable.get(slot as usize).copied().unwrap_or(false)
                    || written.contains(&slot);
                if !defined {
                    return Err(rejected(format!(
                        "inserted code reads local {slot}, which is not defined"
                    )));
                }
            }
        }
        validate_operand(insn, pool)?;
    }
    if height != stack_floor {
        return Err(rejected(format!(
            "inserted code leaves {height} stack slot(s), expected {stack_floor}"
        )));
    }
    Ok(())
}

// ---------------------------------------------------------------- class splicing

/// Replaces the `Code` attribute body and fixes the attribute length.
fn splice_code(
    bytes: &[u8],
    edit: &MethodEdit,
    code: &CodeAttribute,
) -> Result<Vec<u8>, TransformError> {
    let body = code.encode()?;
    let end = edit
        .attribute_offset
        .checked_add(6)
        .and_then(|n| n.checked_add(edit.attribute_length as usize))
        .ok_or_else(|| malformed("Code attribute range overflows"))?;
    if end > bytes.len() {
        return Err(malformed("Code attribute ends past the class file"));
    }
    let new_length = u32::try_from(body.len()).map_err(|_| TransformError::OutputTooLarge {
        len: usize::MAX,
        limit: MAX_OUT_BYTES,
    })?;
    let new_size = bytes.len() - edit.attribute_length as usize + body.len();
    if new_size > MAX_OUT_BYTES {
        return Err(TransformError::OutputTooLarge {
            len: new_size,
            limit: MAX_OUT_BYTES,
        });
    }
    let mut out = Vec::with_capacity(new_size);
    out.extend_from_slice(&bytes[..edit.attribute_offset]);
    out.extend_from_slice(&bytes[edit.attribute_offset..edit.attribute_offset + 2]);
    out.extend_from_slice(&new_length.to_be_bytes());
    out.extend_from_slice(&body);
    out.extend_from_slice(&bytes[end..]);
    Ok(out)
}

/// Structural verification of one patched method, run before any edit is kept:
/// the class re-parses, every branch/switch target and exception range endpoint is
/// an instruction start inside the body, stack map frames are strictly increasing
/// and land on instruction starts, and `max_stack`/`max_locals` cover the depth
/// analysis. It is not the JVM verifier - no type inference runs here - but it
/// catches every offset-table inconsistency the patcher can introduce.
fn verify_body(bytes: &[u8], method: &MethodRef) -> Result<(), TransformError> {
    let class = ClassFile::parse(bytes).map_err(malformed)?;
    let edit = MethodEdit::find(bytes, &method.name, &method.descriptor)?
        .ok_or_else(|| TransformError::MethodNotFound {
            method: method.to_string(),
        })?;
    let code = CodeAttribute::parse(bytes, &edit)?;
    let insns = bytecode::decode(&code.code)
        .map_err(|error| verify_failed(format!("bytecode does not decode: {error}")))?;
    let starts: HashSet<u32> = insns.iter().map(|insn| insn.offset).collect();
    let code_len = code.code.len() as u32;
    for insn in &insns {
        for target in branch_targets(insn) {
            if target < 0 || target as u32 >= code_len || !starts.contains(&(target as u32)) {
                return Err(verify_failed(format!(
                    "branch at {} targets {target}, which is not an instruction",
                    insn.offset
                )));
            }
        }
    }
    for entry in &code.exceptions {
        if entry.start_pc >= entry.end_pc || entry.end_pc as u32 > code_len {
            return Err(verify_failed(format!(
                "exception range {}..{} is invalid",
                entry.start_pc, entry.end_pc
            )));
        }
        if !starts.contains(&(entry.start_pc as u32)) {
            return Err(verify_failed(format!(
                "exception start {} is not an instruction",
                entry.start_pc
            )));
        }
        if entry.end_pc as u32 != code_len && !starts.contains(&(entry.end_pc as u32)) {
            return Err(verify_failed(format!(
                "exception end {} is not an instruction",
                entry.end_pc
            )));
        }
        if !starts.contains(&(entry.handler_pc as u32)) {
            return Err(verify_failed(format!(
                "exception handler {} is not an instruction",
                entry.handler_pc
            )));
        }
    }
    if let Some(index) = code.find_attr(&class.pool, "StackMapTable") {
        let table = StackMapTable::parse(&code.attributes[index].body)?;
        let mut previous: Option<u32> = None;
        for frame in &table.frames {
            if let Some(prev) = previous {
                if frame.offset <= prev {
                    return Err(verify_failed(format!(
                        "stack map frames are not strictly increasing: {prev} then {}",
                        frame.offset
                    )));
                }
            }
            if !starts.contains(&frame.offset) {
                return Err(verify_failed(format!(
                    "stack map frame at {} is not an instruction",
                    frame.offset
                )));
            }
            previous = Some(frame.offset);
        }
    }
    let (max_stack, max_locals) = analyze(&code, &class.pool)?;
    if code.max_stack < max_stack {
        return Err(verify_failed(format!(
            "max_stack {} is below the analyzed {max_stack}",
            code.max_stack
        )));
    }
    if code.max_locals < max_locals {
        return Err(verify_failed(format!(
            "max_locals {} is below the analyzed {max_locals}",
            code.max_locals
        )));
    }
    Ok(())
}

fn branch_targets(insn: &Insn) -> Vec<i64> {
    match &insn.operand {
        Operand::S2(delta) if is_branch_opcode(insn.opcode) => {
            vec![insn.offset as i64 + *delta as i64]
        }
        Operand::S4(delta) => vec![insn.offset as i64 + *delta as i64],
        Operand::TableSwitch {
            default, targets, ..
        } => {
            let mut out = Vec::with_capacity(targets.len() + 1);
            out.push(insn.offset as i64 + *default as i64);
            out.extend(targets.iter().map(|t| insn.offset as i64 + *t as i64));
            out
        }
        Operand::LookupSwitch { default, pairs } => {
            let mut out = Vec::with_capacity(pairs.len() + 1);
            out.push(insn.offset as i64 + *default as i64);
            out.extend(pairs.iter().map(|(_, t)| insn.offset as i64 + *t as i64));
            out
        }
        _ => Vec::new(),
    }
}

// ---------------------------------------------------------------- constant-pool growth

/// Appends encoded constant-pool entries after the existing ones and returns the
/// rewritten class. Every cross-reference in a class file is an index, so shifting
/// the sections after the pool is safe; all offsets are recomputed by re-parsing.
fn append_pool(bytes: &[u8], entries: &[Vec<u8>]) -> Result<Vec<u8>, TransformError> {
    if entries.is_empty() {
        return Ok(bytes.to_vec());
    }
    let raw = RawPool::parse(bytes)?;
    let added: usize = entries.iter().map(Vec::len).sum();
    let capacity = bytes
        .len()
        .checked_add(added)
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
    let new_count = raw
        .count
        .checked_add(entries.len() as u16)
        .ok_or(TransformError::ConstantPoolFull)?;
    let mut out = Vec::with_capacity(capacity);
    out.extend_from_slice(&bytes[..raw.count_offset]);
    out.extend_from_slice(&new_count.to_be_bytes());
    out.extend_from_slice(&bytes[raw.count_offset + 2..raw.end]);
    for entry in entries {
        out.extend_from_slice(entry);
    }
    out.extend_from_slice(&bytes[raw.end..]);
    ClassFile::parse(&out).map_err(malformed)?;
    Ok(out)
}

/// Allocates constant-pool entries for one redirect, reusing existing ones.
struct PoolBuilder<'a> {
    pool: &'a ConstantPool,
    count: u16,
    cache: HashMap<String, u16>,
    entries: Vec<Vec<u8>>,
}

impl<'a> PoolBuilder<'a> {
    fn new(pool: &'a ConstantPool, count: u16) -> Self {
        Self {
            pool,
            count,
            cache: HashMap::new(),
            entries: Vec::new(),
        }
    }

    fn next_index(&self) -> Result<u16, TransformError> {
        let index = self.count as usize + self.entries.len();
        if index >= u16::MAX as usize {
            return Err(TransformError::ConstantPoolFull);
        }
        Ok(index as u16)
    }

    fn utf8(&mut self, value: &str) -> Result<u16, TransformError> {
        let key = format!("utf8:{value}");
        if let Some(&index) = self.cache.get(&key) {
            return Ok(index);
        }
        for index in 1..self.count {
            if self.pool.utf8(index) == Some(value) {
                self.cache.insert(key, index);
                return Ok(index);
            }
        }
        let encoded = encode_modified_utf8(value);
        if encoded.len() > u16::MAX as usize {
            return Err(TransformError::StringTooLong {
                len: encoded.len(),
            });
        }
        let index = self.next_index()?;
        let mut entry = vec![CP_UTF8];
        entry.extend_from_slice(&(encoded.len() as u16).to_be_bytes());
        entry.extend_from_slice(&encoded);
        self.entries.push(entry);
        self.cache.insert(key, index);
        Ok(index)
    }

    fn class(&mut self, internal_name: &str) -> Result<u16, TransformError> {
        let key = format!("class:{internal_name}");
        if let Some(&index) = self.cache.get(&key) {
            return Ok(index);
        }
        for index in 1..self.count {
            if self.pool.class_name(index) == Some(internal_name) {
                self.cache.insert(key, index);
                return Ok(index);
            }
        }
        let name = self.utf8(internal_name)?;
        let index = self.next_index()?;
        let mut entry = vec![7u8];
        entry.extend_from_slice(&name.to_be_bytes());
        self.entries.push(entry);
        self.cache.insert(key, index);
        Ok(index)
    }

    fn name_and_type(&mut self, name: &str, descriptor: &str) -> Result<u16, TransformError> {
        let key = format!("nat:{name}:{descriptor}");
        if let Some(&index) = self.cache.get(&key) {
            return Ok(index);
        }
        for index in 1..self.count {
            if self.pool.name_and_type(index) == Some((name, descriptor)) {
                self.cache.insert(key, index);
                return Ok(index);
            }
        }
        let name = self.utf8(name)?;
        let descriptor = self.utf8(descriptor)?;
        let index = self.next_index()?;
        let mut entry = vec![12u8];
        entry.extend_from_slice(&name.to_be_bytes());
        entry.extend_from_slice(&descriptor.to_be_bytes());
        self.entries.push(entry);
        self.cache.insert(key, index);
        Ok(index)
    }

    fn method_ref(
        &mut self,
        class: u16,
        nat: u16,
        interface: bool,
    ) -> Result<u16, TransformError> {
        let key = format!("ref:{}:{class}:{nat}", interface as u8);
        if let Some(&index) = self.cache.get(&key) {
            return Ok(index);
        }
        for index in 1..self.count {
            match self.pool.get(index) {
                Some(CpEntry::MethodRef(c, n)) if !interface && *c == class && *n == nat => {
                    self.cache.insert(key, index);
                    return Ok(index);
                }
                Some(CpEntry::InterfaceMethodRef(c, n)) if interface && *c == class && *n == nat => {
                    self.cache.insert(key, index);
                    return Ok(index);
                }
                _ => {}
            }
        }
        let index = self.next_index()?;
        let mut entry = vec![if interface { 11u8 } else { 10u8 }];
        entry.extend_from_slice(&class.to_be_bytes());
        entry.extend_from_slice(&nat.to_be_bytes());
        self.entries.push(entry);
        self.cache.insert(key, index);
        Ok(index)
    }

    fn into_entries(self) -> Vec<Vec<u8>> {
        self.entries
    }
}

/// Direct references to one `Methodref`: invoke operands in every method plus
/// `MethodHandle` targets. Bootstrap arguments are not counted; callers avoid the
/// in-place rewrite when the pool has `Dynamic`/`InvokeDynamic` entries.
fn methodref_reference_count(class: &ClassFile, count: u16, index: u16) -> usize {
    let mut refs = 0usize;
    for method in &class.methods {
        if let Some(code) = &method.code {
            for insn in &code.instructions {
                if invoke_operand_index(insn) == Some(index) {
                    refs += 1;
                }
            }
        }
    }
    for entry in 1..count {
        if let Some(CpEntry::MethodHandle(_, target)) = class.pool.get(entry) {
            if *target == index {
                refs += 1;
            }
        }
    }
    refs
}

fn has_dynamic_constants(class: &ClassFile, count: u16) -> bool {
    (1..count).any(|index| {
        matches!(
            class.pool.get(index),
            Some(CpEntry::Dynamic(..) | CpEntry::InvokeDynamic(..))
        )
    })
}

// ---------------------------------------------------------------- rule arming

/// One rule spec plus the rules-file line it came from (`None` for `transform=` entries).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleLine {
    /// 1-based line in the rules file, when the spec came from one.
    pub line: Option<usize>,
    /// Rule text without the trailing newline.
    pub spec: String,
}

impl RuleLine {
    pub fn new(line: Option<usize>, spec: impl Into<String>) -> Self {
        Self {
            line,
            spec: spec.into(),
        }
    }
}

/// Splits a rules file into rule lines.
///
/// Blank lines and lines whose first non-space character is `#` are dropped. `#` inside a
/// rule is the class/method separator (`ave#av()V`), so inline comment stripping would
/// corrupt specs - only whole-line comments are comments.
pub fn parse_rules_text(text: &str) -> Vec<RuleLine> {
    text.lines()
        .enumerate()
        .filter_map(|(index, raw)| {
            let spec = raw.trim();
            if spec.is_empty() || spec.starts_with('#') {
                return None;
            }
            Some(RuleLine::new(Some(index + 1), spec))
        })
        .collect()
}

/// One rule that made it into the registry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArmedRule {
    pub line: Option<usize>,
    pub spec: String,
    pub class: Option<String>,
    pub callback: Option<String>,
}

/// One rule that was dropped, with the reason. Never fatal: the VM keeps running.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkippedRule {
    pub line: Option<usize>,
    pub spec: String,
    pub reason: String,
}

/// Armed/skipped counters for one target class.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ClassArming {
    pub armed: usize,
    pub skipped: usize,
}

/// Result of arming a rule set: what went in, what stayed out and why.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ArmingReport {
    pub armed: Vec<ArmedRule>,
    pub skipped: Vec<SkippedRule>,
    /// Per target class counters, sorted.
    pub per_class: BTreeMap<String, ClassArming>,
    pub max_rules: usize,
    pub max_transforms_per_class: usize,
}

impl ArmingReport {
    pub fn armed_count(&self) -> usize {
        self.armed.len()
    }

    pub fn skipped_count(&self) -> usize {
        self.skipped.len()
    }

    /// Distinct target classes named by armed or skipped rules.
    pub fn classes(&self) -> usize {
        self.per_class.len()
    }

    fn arm(&mut self, entry: &RuleLine, class: Option<String>, callback: Option<String>) {
        if let Some(class) = &class {
            self.per_class.entry(class.clone()).or_default().armed += 1;
        }
        self.armed.push(ArmedRule {
            line: entry.line,
            spec: entry.spec.clone(),
            class,
            callback,
        });
    }

    fn skip(&mut self, entry: &RuleLine, reason: impl Into<String>) {
        if let Some(class) = spec_class(&entry.spec) {
            self.per_class.entry(class).or_default().skipped += 1;
        }
        self.skipped.push(SkippedRule {
            line: entry.line,
            spec: entry.spec.clone(),
            reason: reason.into(),
        });
    }

    /// Bounded log lines: one summary, one per class, then every skipped rule
    /// (capped at [`MAX_LOGGED_HITS`] followed by a count of the rest).
    pub fn summary_lines(&self) -> Vec<String> {
        let mut lines = Vec::new();
        lines.push(format!(
            "rules: armed={} skipped={} classes={} cap={} per-class={}",
            self.armed_count(),
            self.skipped_count(),
            self.classes(),
            self.max_rules,
            self.max_transforms_per_class
        ));
        for (class, counts) in &self.per_class {
            lines.push(format!(
                "rules class={class} armed={} skipped={}",
                counts.armed, counts.skipped
            ));
        }
        for skipped in self.skipped.iter().take(MAX_LOGGED_HITS) {
            lines.push(format!(
                "rules skipped line={} reason={} spec={}",
                skipped
                    .line
                    .map(|n| n.to_string())
                    .unwrap_or_else(|| "-".into()),
                skipped.reason,
                bounded_name(&skipped.spec)
            ));
        }
        if self.skipped.len() > MAX_LOGGED_HITS {
            lines.push(format!(
                "rules skipped ... {} more",
                self.skipped.len() - MAX_LOGGED_HITS
            ));
        }
        lines
    }
}

/// Best-effort target class of a rule spec, for the per-class tally of skipped rules.
fn spec_class(spec: &str) -> Option<String> {
    let rest = spec
        .strip_prefix("mixin=")
        .or_else(|| spec.strip_prefix("member="))
        .or_else(|| spec.strip_prefix("redirect="))
        .or_else(|| spec.strip_prefix("redirect:"))?;
    let class = rest.split(['#', ':']).next()?.trim();
    if class.is_empty() || class.contains([' ', '(', '@']) {
        return None;
    }
    Some(normalize_class(class))
}

/// `public static` method names declared by the callback host, parsed once.
pub fn helper_callback_names() -> &'static HashSet<String> {
    static NAMES: OnceLock<HashSet<String>> = OnceLock::new();
    NAMES.get_or_init(|| scan_public_static_methods(HELPER_HOOKS_SOURCE))
}

/// Simple type names declared by the helper sources, parsed once.
fn helper_type_names() -> &'static HashSet<String> {
    static NAMES: OnceLock<HashSet<String>> = OnceLock::new();
    NAMES.get_or_init(|| {
        let mut names = HashSet::new();
        for source in HELPER_SOURCES {
            names.extend(scan_type_declarations(source));
        }
        names
    })
}

/// Names of `public static <type> <name>(...)` declarations in a Java source.
///
/// Fields (`public static final int X = ...;`) are rejected because the text between
/// `public static` and the first `(` contains `;` or `=`.
fn scan_public_static_methods(source: &str) -> HashSet<String> {
    const MARK: &str = "public static";
    let mut names = HashSet::new();
    let mut rest = source;
    while let Some(found) = rest.find(MARK) {
        rest = &rest[found + MARK.len()..];
        let Some(open) = rest.find('(') else {
            break;
        };
        let head = &rest[..open];
        if head.contains(';') || head.contains('=') {
            continue;
        }
        let name: String = head
            .trim_end()
            .chars()
            .rev()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        if !name.is_empty()
            && name
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        {
            names.insert(name);
        }
    }
    names
}

/// Simple names declared with `class`, `interface` or `enum` in a Java source.
fn scan_type_declarations(source: &str) -> HashSet<String> {
    let mut names = HashSet::new();
    for keyword in ["class ", "interface ", "enum "] {
        let mut rest = source;
        while let Some(found) = rest.find(keyword) {
            rest = &rest[found + keyword.len()..];
            let name: String = rest
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect();
            if !name.is_empty() && name.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) {
                names.insert(name);
            }
        }
    }
    names
}

/// Arms a rule set without ever failing.
///
/// A malformed spec, a callback the helper does not declare, an interface the helper does
/// not define, a duplicate rule or a full registry becomes one [`SkippedRule`] with the
/// reason; everything else is registered in order. Nothing here can abort the VM, and the
/// registry caps stay in force ([`Limits`]): a rule past the cap is skipped, not armed.
///
/// `member=` field/method rules have no external target to check here - their class is
/// validated when it loads, and a duplicate member fails that one class closed.
pub fn arm_rules(lines: &[RuleLine]) -> (RuleRegistry, ArmingReport) {
    let mut registry = RuleRegistry::new();
    let limits = registry.limits();
    let mut report = ArmingReport {
        max_rules: limits.max_rules,
        max_transforms_per_class: limits.max_transforms_per_class,
        ..ArmingReport::default()
    };
    let callbacks = helper_callback_names();
    let types = helper_type_names();
    for entry in lines {
        if entry.spec.trim().is_empty() {
            continue;
        }
        let parsed = match parse_rule_spec(&entry.spec) {
            Ok(parsed) => parsed,
            Err(error) => {
                report.skip(entry, format!("malformed: {error}"));
                continue;
            }
        };
        if let Some((class, name)) = &parsed.callback {
            if class == "ojbs/Hooks" && !callbacks.contains(name) {
                report.skip(
                    entry,
                    format!("callback ojbs.Hooks.{name} is not declared in Hooks.java"),
                );
                continue;
            }
        }
        if let Some(interface) = &parsed.interface {
            if let Some(simple) = interface.strip_prefix("ojbs/") {
                if !types.contains(simple) {
                    report.skip(
                        entry,
                        format!("interface {interface} is not declared by the helper sources"),
                    );
                    continue;
                }
            }
        }
        let class = parsed.class.clone();
        let callback = parsed
            .callback
            .as_ref()
            .map(|(class, name)| format!("{class}#{name}"));
        match registry.register(parsed.rule) {
            Ok(()) => report.arm(entry, class, callback),
            Err(error) => report.skip(entry, error.to_string()),
        }
    }
    (registry, report)
}

// ---------------------------------------------------------------- built-in registry

/// One parsed rule plus the metadata arming needs to validate it.
struct ParsedRule {
    rule: Box<dyn TransformRule>,
    /// Target class, when the rule names one.
    class: Option<String>,
    /// Static callback as `(class, method)`, when the rule calls one.
    callback: Option<(String, String)>,
    /// Interface a `member=#interface:` rule merges.
    interface: Option<String>,
}

/// Parses one `transform=` / rules-file spec into a rule.
fn parse_rule_spec(spec: &str) -> Result<ParsedRule, TransformError> {
    let spec = spec.trim();
    let none = |rule: Box<dyn TransformRule>| ParsedRule {
        rule,
        class: None,
        callback: None,
        interface: None,
    };
    if spec == "noop" {
        return Ok(none(Box::new(NoopRule::default())));
    }
    if let Some(replacement) = spec.strip_prefix("string:") {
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
        return Ok(none(Box::new(StringConstantRule::new(
            format!("string:{from}=>{to}"),
            from,
            to,
        ))));
    }
    if let Some(redirect) = spec
        .strip_prefix("redirect=")
        .or_else(|| spec.strip_prefix("redirect:"))
    {
        let (from, to) = redirect.split_once('=').ok_or_else(|| TransformError::RuleFailed {
            rule: "redirect".to_string(),
            reason: format!(
                "expected redirect:<class>#<method><desc>=<class>#<method><desc>, got {spec:?}"
            ),
        })?;
        let from = MethodRef::parse(from)?;
        let to = MethodRef::parse(to)?;
        if from.descriptor != to.descriptor {
            return Err(TransformError::RuleFailed {
                rule: "redirect".to_string(),
                reason: format!(
                    "descriptor mismatch: {from} and {to} must have the same descriptor"
                ),
            });
        }
        return Ok(ParsedRule {
            class: Some(from.class.clone()),
            rule: Box::new(RedirectRule::new(from, to)),
            callback: None,
            interface: None,
        });
    }
    if let Some(mixin) = spec.strip_prefix("mixin=") {
        let mixin = MixinRule::parse(mixin)?;
        return Ok(ParsedRule {
            class: Some(mixin.target.class.clone()),
            callback: Some((mixin.callback.class.clone(), mixin.callback.name.clone())),
            rule: Box::new(mixin),
            interface: None,
        });
    }
    if let Some(member) = spec.strip_prefix("member=") {
        let member = MemberRule::parse(member)?;
        let class = member.class.clone();
        let (callback, interface) = match &member.kind {
            MemberKind::Method { callback, .. } => {
                (Some((callback.class.clone(), callback.name.clone())), None)
            }
            MemberKind::Interface { name } => (None, Some(name.clone())),
            MemberKind::Field { .. } => (None, None),
        };
        return Ok(ParsedRule {
            rule: Box::new(member),
            class: Some(class),
            callback,
            interface,
        });
    }
    if let Some(unit) = spec.strip_prefix("unit=") {
        return Ok(none(Box::new(UnitRule::parse(unit)?)));
    }
    Err(TransformError::UnknownRule {
        name: spec.to_string(),
    })
}

/// Resolve `transform=` entries into a registry.
///
/// Accepted specs:
/// - `noop` - identity rule;
/// - `string:<from>=><to>` - exact String constant replacement;
/// - `redirect:<class>#<method><desc>=<class>#<method><desc>` - retarget invocations
///   inside one class (see [`RedirectRule`]);
/// - `mixin:<class>#<method><desc>:<point>:<callback>[:<options>]` - one declarative
///   method edit (see [`MixinRule`] and the module docs);
/// - `member=<class>#field|method|interface:...` - one schema addition (see
///   [`MemberRule`]);
/// - `unit=<name>[:key=value...]` - one stage-wide pass (see [`UnitRule`] and the module
///   docs): `random`, `gl-guard` or `gson-fix`.
///
/// Entries are applied in the order written. Unknown or malformed specs are an error; the
/// caller logs it once and runs without transforms. [`arm_rules`] is the lenient variant
/// used for the Lunar rule file: it skips what cannot bind and keeps the rest.
//
// The agent arms rules through `arm_rules`; this strict parser stays as the small,
// testable API for callers that want a hard error on the first bad spec.
#[allow(dead_code)]
pub fn build_registry(specs: &[String]) -> Result<RuleRegistry, TransformError> {
    let mut registry = RuleRegistry::new();
    for spec in specs {
        let spec = spec.trim();
        if spec.is_empty() {
            continue;
        }
        registry.register(parse_rule_spec(spec)?.rule)?;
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
        assert_eq!(limits.max_transforms_per_class, 16);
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
        let cap = Limits::default().max_transforms_per_class;
        // A chain of cap+1 replacements: each rule consumes the previous rule's output.
        let mut chain: Vec<(String, String)> = Vec::with_capacity(cap + 1);
        let mut previous = BRAND.to_string();
        for index in 0..=cap {
            let next = format!("a{index}");
            chain.push((previous, next.clone()));
            previous = next;
        }
        let rules = chain
            .iter()
            .enumerate()
            .map(|(index, (from, to))| {
                Box::new(StringConstantRule::new(format!("r{index}"), from.clone(), to.clone()))
                    as Box<dyn TransformRule>
            })
            .collect();
        let t = transformer(rules);
        let out = t.transform("OjbsHelper", &bytes).expect("changed");
        assert!(
            has_string(&out, &format!("a{}", cap - 1)),
            "the last transform inside the cap ran"
        );
        assert!(
            !has_string(&out, &format!("a{cap}")),
            "the transform past the cap did not"
        );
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

    // ------------------------------------------------------------ method patcher

    const BOOT: &str = "ojbs/ingame/Boot";

    fn fixture(relative: &str) -> Vec<u8> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../java/ojbs-helper/out")
            .join(relative);
        std::fs::read(&path)
            .unwrap_or_else(|error| panic!("read fixture {}: {error}", path.display()))
    }

    fn boot_class() -> Vec<u8> {
        fixture("ojbs/ingame/Boot.class")
    }

    /// Constant-pool index of a `Fieldref`, resolved from the class itself:
    /// pool indices move whenever the Java fixture is recompiled, so a test that
    /// hardcodes one starts testing a different entry.
    fn field_ref_index(bytes: &[u8], owner: &str, name: &str, descriptor: &str) -> u16 {
        let class = ClassFile::parse(bytes).expect("parse class");
        (1..pool_count(bytes))
            .find(|&index| {
                matches!(
                    class.pool.member_ref(index),
                    Some((class_name, field, desc, "field"))
                        if class_name == owner && field == name && desc == descriptor
                )
            })
            .unwrap_or_else(|| panic!("no field ref {owner}.{name}:{descriptor}"))
    }

    fn method_ref(class: &str, name: &str, descriptor: &str) -> MethodRef {
        MethodRef::new(class, name, descriptor).expect("method ref")
    }

    fn code_of(bytes: &[u8], name: &str, descriptor: &str) -> (ClassFile, MethodEdit, CodeAttribute) {
        let class = ClassFile::parse(bytes).expect("parse class");
        let edit = MethodEdit::find(bytes, name, descriptor)
            .expect("method walk")
            .expect("method exists");
        let code = CodeAttribute::parse(bytes, &edit).expect("code attribute");
        (class, edit, code)
    }

    fn instructions(bytes: &[u8], name: &str, descriptor: &str) -> Vec<Insn> {
        let class = ClassFile::parse(bytes).expect("parse class");
        class
            .method(name, descriptor)
            .and_then(|method| method.code.as_ref())
            .map(|code| code.instructions.clone())
            .unwrap_or_else(|| panic!("no code for {name}{descriptor}"))
    }

    fn disassembly(bytes: &[u8], name: &str, descriptor: &str) -> Vec<String> {
        instructions(bytes, name, descriptor)
            .iter()
            .map(|insn| format!("{}: {} {:?}", insn.offset, insn.mnemonic, insn.operand))
            .collect()
    }

    fn instruction_offset(bytes: &[u8], name: &str, descriptor: &str, mnemonic: &str) -> u32 {
        instructions(bytes, name, descriptor)
            .iter()
            .find(|insn| insn.mnemonic == mnemonic)
            .unwrap_or_else(|| panic!("{mnemonic} not in {name}{descriptor}"))
            .offset
    }

    fn invoke_targets(bytes: &[u8], name: &str, descriptor: &str) -> Vec<MethodRef> {
        let class = ClassFile::parse(bytes).expect("parse class");
        instructions(bytes, name, descriptor)
            .iter()
            .filter_map(|insn| {
                let index = invoke_operand_index(insn)?;
                let (class_name, method, descriptor, kind) = class.pool.member_ref(index)?;
                if kind == "field" {
                    return None;
                }
                Some(MethodRef {
                    class: class_name.to_string(),
                    name: method.to_string(),
                    descriptor: descriptor.to_string(),
                })
            })
            .collect()
    }

    fn stack_map_of(bytes: &[u8], name: &str, descriptor: &str) -> StackMapTable {
        let (class, _, code) = code_of(bytes, name, descriptor);
        let index = code
            .find_attr(&class.pool, "StackMapTable")
            .expect("stack map table");
        StackMapTable::parse(&code.attributes[index].body).expect("parse stack map")
    }

    fn branch_pairs(bytes: &[u8], name: &str, descriptor: &str) -> Vec<(u32, i64)> {
        let mut out = Vec::new();
        for insn in instructions(bytes, name, descriptor) {
            for target in branch_targets(&insn) {
                out.push((insn.offset, target));
            }
        }
        out
    }

    #[test]
    fn every_helper_method_analyzes_and_verifies() {
        for relative in [
            "OjbsHelper.class",
            "OjbsWorld.class",
            "OjbsScreen.class",
            "ojbs/ingame/Boot.class",
        ] {
            let bytes = fixture(relative);
            let class = ClassFile::parse(&bytes).expect("parse class");
            for method in &class.methods {
                if method.code.is_none() {
                    continue;
                }
                let reference = MethodRef {
                    class: class.internal_name(),
                    name: method.name.clone(),
                    descriptor: method.descriptor.clone(),
                };
                verify_body(&bytes, &reference).unwrap_or_else(|error| {
                    panic!("{relative} {}{}: {error}", method.name, method.descriptor)
                });
            }
        }
    }

    /// The real method that used to trip the work budget: a loop with branches and
    /// merges, `long`/`double` work and an exception handler. Its depth walk must
    /// converge quickly and stay well inside the safety-net budget.
    #[test]
    fn hud_potion_lines_depth_analysis_converges() {
        let bytes = fixture("OjbsHelper.class");
        let class = ClassFile::parse(&bytes).expect("parse class");
        let method = class
            .methods
            .iter()
            .find(|method| method.name == "hudPotionLines")
            .expect("hudPotionLines exists");
        let (class, _, code) = code_of(&bytes, &method.name, &method.descriptor);
        let insn_count = bytecode::decode(&code.code).expect("decodes").len();
        let (max_stack, _, iterations) =
            analyze_counted(&code, &class.pool).expect("depth analysis converges");
        // javac's declared max_stack is exact for its own codegen, so agreement is
        // evidence the walk computed the true peak and not just an upper bound.
        assert_eq!(max_stack, code.max_stack);
        // Measured: one pass per instruction (244 for 244). A convergent walk re-visits
        // an instruction only when a join first sees a shallower depth; twice is slack.
        assert!(
            iterations <= 2 * insn_count,
            "{iterations} passes for {insn_count} instructions"
        );
        let reference = MethodRef {
            class: class.internal_name(),
            name: method.name.clone(),
            descriptor: method.descriptor.clone(),
        };
        verify_body(&bytes, &reference).expect("the analyzed method verifies");
    }

    /// Opcode effects for the long bitwise family: `land`, `lor` and `lxor` pop two
    /// longs (four slots) and push one. Modelling them like a shift (`pop 3`) leaks one
    /// slot per traversal of any loop that contains them - the `hudPotionLines` bug.
    #[test]
    fn long_bitwise_ops_pop_two_longs() {
        let class = ClassFile::parse(&fixture("OjbsHelper.class")).expect("parse class");
        let effect = |opcode: u8| {
            let insn = Insn {
                offset: 0,
                opcode,
                mnemonic: "op",
                operand: Operand::None,
            };
            let effect = stack_effect(&insn, &class.pool).expect("known effect");
            (effect.pop, effect.push)
        };
        for opcode in [0x7Fu8, 0x81, 0x83] {
            assert_eq!(effect(opcode), (4, 2), "long bitwise opcode {opcode:#04x}");
        }
        for opcode in [0x79u8, 0x7B, 0x7D] {
            assert_eq!(effect(opcode), (3, 2), "long shift opcode {opcode:#04x}");
        }
        for opcode in [0x78u8, 0x7A, 0x7C, 0x7E, 0x80, 0x82] {
            assert_eq!(effect(opcode), (2, 1), "int bitwise opcode {opcode:#04x}");
        }
    }

    fn insn(opcode: u8, operand: Operand) -> Insn {
        Insn {
            offset: 0,
            opcode,
            mnemonic: bytecode::mnemonic(opcode),
            operand,
        }
    }

    /// Field instructions take their slot counts from the field descriptor,
    /// not from the opcode: a `J`/`D` field is two slots, everything else one.
    #[test]
    fn field_ops_take_slots_from_the_field_descriptor() {
        let mut writer = TestClass::new("ojbs/test/Fields");
        let int_field = writer.field_ref("ojbs/test/Owner", "small", "I");
        let long_field = writer.field_ref("ojbs/test/Owner", "wide", "J");
        let object_field = writer.field_ref("ojbs/test/Owner", "ref", "[Ljava/lang/String;");
        let bytes = writer.encode();
        let class = ClassFile::parse(&bytes).expect("parse class");
        let effect = |opcode: u8, index: u16| {
            let effect =
                stack_effect(&insn(opcode, Operand::U2(index)), &class.pool).expect("known effect");
            (effect.pop, effect.push)
        };
        assert_eq!(effect(0xB2, int_field), (0, 1), "getstatic I");
        assert_eq!(effect(0xB2, long_field), (0, 2), "getstatic J");
        assert_eq!(effect(0xB2, object_field), (0, 1), "getstatic [Ljava/lang/String;");
        assert_eq!(effect(0xB3, int_field), (1, 0), "putstatic I");
        assert_eq!(effect(0xB3, long_field), (2, 0), "putstatic J");
        assert_eq!(effect(0xB4, int_field), (1, 1), "getfield I");
        assert_eq!(effect(0xB4, long_field), (1, 2), "getfield J");
        assert_eq!(effect(0xB5, int_field), (2, 0), "putfield I (value + objectref)");
        assert_eq!(effect(0xB5, long_field), (3, 0), "putfield J (value + objectref)");
    }

    /// An operand that does not resolve is a typed error naming the opcode and the
    /// operand - never a guessed effect and never a bare "unknown".
    #[test]
    fn unresolvable_operand_is_a_typed_error() {
        let bytes = boot_class();
        let class = ClassFile::parse(&bytes).expect("parse class");
        let string_index = (1..pool_count(&bytes))
            .find(|&index| class.pool.string_value(index).is_some())
            .expect("a String entry");
        match stack_effect(&insn(0xB2, Operand::U2(string_index)), &class.pool) {
            Err(EffectError::UnresolvedOperand {
                opcode,
                mnemonic,
                reason,
            }) => {
                assert_eq!(opcode, 0xB2);
                assert_eq!(mnemonic, "getstatic");
                assert!(reason.contains(&format!("#{string_index}")), "{reason}");
            }
            other => panic!("expected a named operand error, got {other:?}"),
        }
        match stack_effect(&insn(0xB2, Operand::U2(u16::MAX)), &class.pool) {
            Err(EffectError::UnresolvedOperand { reason, .. }) => {
                assert!(reason.contains("not a member reference"), "{reason}");
            }
            other => panic!("expected a named operand error, got {other:?}"),
        }
        // The reserved opcode space is a named unsupported error.
        assert_eq!(
            stack_effect(&insn(0xCA, Operand::None), &class.pool),
            Err(EffectError::UnsupportedOpcode {
                opcode: 0xCA,
                mnemonic: bytecode::mnemonic(0xCA).to_string(),
            })
        );
    }

    /// `ldc`/`ldc_w` load one-slot constants only and `ldc2_w` only two-slot ones;
    /// a mismatched constant is a malformed instruction, not a silent guess.
    #[test]
    fn ldc_checks_the_constant_width() {
        let mut writer = TestClass::new("ojbs/test/Constants");
        let int = writer.push({
            let mut entry = vec![3u8];
            entry.extend_from_slice(&7i32.to_be_bytes());
            entry
        });
        let long = writer.push_wide({
            let mut entry = vec![5u8];
            entry.extend_from_slice(&7i64.to_be_bytes());
            entry
        });
        let bytes = writer.encode();
        let class = ClassFile::parse(&bytes).expect("parse class");
        let effect = |opcode: u8, index: u16| {
            stack_effect(&insn(opcode, Operand::U2(index)), &class.pool).map(|e| (e.pop, e.push))
        };
        assert_eq!(effect(0x12, int), Ok((0, 1)), "ldc int");
        assert_eq!(effect(0x14, long), Ok((0, 2)), "ldc2_w long");
        assert!(matches!(
            effect(0x12, long),
            Err(EffectError::UnresolvedOperand { .. })
        ));
        assert!(matches!(
            effect(0x14, int),
            Err(EffectError::UnresolvedOperand { .. })
        ));
    }

    /// The dup family in slots. A category-2 value is exactly two slots, so the
    /// effect of every form is form-independent:
    /// `dup2` duplicates two slots (two category-1 values or one category-2),
    /// `dup2_x1` moves three (form 1: three cat-1; form 2: cat-2 under cat-1),
    /// `dup2_x2` moves four (all four cat-1/cat-2 arrangements), `dup_x2` has the
    /// two forms cat-1 trio and cat-2 under cat-1 - all three in, four out.
    #[test]
    fn dup_family_counts_category_two_values_as_two_slots() {
        let class = ClassFile::parse(&fixture("OjbsHelper.class")).expect("parse class");
        let effect = |opcode: u8| {
            let effect = stack_effect(&insn(opcode, Operand::None), &class.pool).expect("known");
            (effect.pop, effect.push)
        };
        assert_eq!(effect(0x57), (1, 0), "pop");
        assert_eq!(effect(0x58), (2, 0), "pop2 (one cat-2 or two cat-1)");
        assert_eq!(effect(0x59), (1, 2), "dup");
        assert_eq!(effect(0x5A), (2, 3), "dup_x1");
        assert_eq!(effect(0x5B), (3, 4), "dup_x2 (both forms)");
        assert_eq!(effect(0x5C), (2, 4), "dup2 (two cat-1 or one cat-2)");
        assert_eq!(effect(0x5D), (3, 5), "dup2_x1 (both forms)");
        assert_eq!(effect(0x5E), (4, 6), "dup2_x2 (all four forms)");
        assert_eq!(effect(0x5F), (2, 2), "swap");

        // End to end: a long (two slots) survives dup2 and two pop2s.
        let inserted = [0x09u8, 0x5C, 0x58, 0x58]; // lconst_0; dup2; pop2; pop2
        check_inserted(&inserted, &class.pool, &[], 0, false).expect("balanced dup of a long");
    }

    /// One pool entry for every operand-taking opcode, so the exhaustive walk can
    /// hand each opcode a real operand.
    struct OpcodePool {
        bytes: Vec<u8>,
        int: u16,
        long: u16,
        class: u16,
        multi: u16,
        field: u16,
        method: u16,
        interface: u16,
        dynamic: u16,
    }

    fn opcode_pool() -> OpcodePool {
        let mut writer = TestClass::new("ojbs/test/OpcodePool");
        let int = writer.push({
            let mut entry = vec![3u8];
            entry.extend_from_slice(&1i32.to_be_bytes());
            entry
        });
        let long = writer.push_wide({
            let mut entry = vec![5u8];
            entry.extend_from_slice(&1i64.to_be_bytes());
            entry
        });
        let class = writer.class("ojbs/test/Target");
        let multi = writer.class("[[I");
        let field = writer.field_ref("ojbs/test/Owner", "wide", "J");
        let method = writer.method_ref("ojbs/test/Owner", "call", "(JI)D");
        let interface = writer.interface_ref("ojbs/test/Ifc", "run", "(I)V");
        let dynamic = writer.invoke_dynamic("boot", "(J)Ljava/lang/Object;");
        OpcodePool {
            bytes: writer.encode(),
            int,
            long,
            class,
            multi,
            field,
            method,
            interface,
            dynamic,
        }
    }

    fn opcode_insn(opcode: u8, pool: &OpcodePool) -> Insn {
        let operand = match opcode {
            0x12 | 0x13 => Operand::U2(pool.int),
            0x14 => Operand::U2(pool.long),
            0x15..=0x19 | 0x36..=0x3A | 0xA9 | 0xBC => Operand::U1(0),
            0x84 => Operand::Iinc(0, 1),
            0x99..=0xA8 | 0xC6 | 0xC7 => Operand::S2(0),
            0xAA => Operand::TableSwitch {
                default: 0,
                low: 0,
                high: 1,
                targets: vec![0, 0],
            },
            0xAB => Operand::LookupSwitch {
                default: 0,
                pairs: vec![(0, 0)],
            },
            0xB2..=0xB5 => Operand::U2(pool.field),
            0xB6..=0xB8 => Operand::U2(pool.method),
            0xB9 => Operand::InvokeInterface {
                index: pool.interface,
                count: 2,
            },
            0xBA => Operand::InvokeDynamic {
                index: pool.dynamic,
            },
            0xBB | 0xBD | 0xC0 | 0xC1 => Operand::U2(pool.class),
            0xC4 => Operand::Wide {
                opcode: "iload",
                index: 300,
                constant: None,
            },
            0xC5 => Operand::MultiArray {
                index: pool.multi,
                dimensions: 2,
            },
            0xC8 | 0xC9 => Operand::S4(0),
            _ => Operand::None,
        };
        insn(opcode, operand)
    }

    /// Exhaustive table check: every defined opcode (0x00..=0xC9) has an effect with
    /// a real operand, and every opcode in the reserved space is a named
    /// `UnsupportedOpcode` error - no opcode returns a bare "unknown".
    #[test]
    fn every_opcode_has_an_effect_or_a_named_unsupported_error() {
        let pool = opcode_pool();
        let class = ClassFile::parse(&pool.bytes).expect("parse pool class");
        let mut supported = 0usize;
        for opcode in 0..=0xC9u8 {
            match stack_effect(&opcode_insn(opcode, &pool), &class.pool) {
                Ok(effect) => {
                    assert!(effect.pop <= 4, "{opcode:#04x} pops {}", effect.pop);
                    assert!(effect.push <= 6, "{opcode:#04x} pushes {}", effect.push);
                    supported += 1;
                }
                Err(EffectError::UnresolvedOperand { mnemonic, reason, .. }) => {
                    panic!("opcode {opcode:#04x} ({mnemonic}) has no resolvable operand: {reason}")
                }
                Err(EffectError::UnsupportedOpcode { mnemonic, .. }) => {
                    panic!("defined opcode {opcode:#04x} ({mnemonic}) reported unsupported")
                }
            }
        }
        assert_eq!(supported, bytecode::OPCODE_COUNT);

        for opcode in 0xCA..=0xFFu8 {
            assert!(
                matches!(
                    stack_effect(&opcode_insn(opcode, &pool), &class.pool),
                    Err(EffectError::UnsupportedOpcode { .. })
                ),
                "reserved opcode {opcode:#04x}"
            );
        }

        // Every `wide` form the decoder can produce is modelled.
        for form in [
            "iload", "lload", "fload", "dload", "aload", "istore", "lstore", "fstore", "dstore",
            "astore", "iinc", "ret",
        ] {
            let wide = insn(
                0xC4,
                Operand::Wide {
                    opcode: form,
                    index: 300,
                    constant: Some(1),
                },
            );
            assert!(
                stack_effect(&wide, &class.pool).is_ok(),
                "wide {form} has no effect"
            );
        }
    }

    /// A loop doing long bitwise work plus a double round-trip, with an exception
    /// handler covering the body. With `land` modelled as popping three slots the loop
    /// head ratcheted one slot per lap until the work budget tripped.
    fn long_loop_class() -> Vec<u8> {
        let mut class = TestClass::new("ojbs/test/LongLoop");
        let mut code = Vec::new();
        code.extend_from_slice(&[0x09, 0x37, 0x01]); // lconst_0; lstore 1
        // 3: loop head
        code.extend_from_slice(&[0x16, 0x01, 0x09, 0x7F, 0x37, 0x01]); // lload 1; lconst_0; land; lstore 1
        code.extend_from_slice(&[0x18, 0x03, 0x39, 0x03]); // dload 3; dstore 3
        code.extend_from_slice(&[0x84, 0x00, 0x01]); // iinc 0, 1
        code.extend_from_slice(&[0x15, 0x00, 0x10, 0x0A]); // iload 0; bipush 10
        code.extend_from_slice(&[0xA1, 0xFF, 0xEF]); // if_icmplt 3
        code.push(0xB1); // return
        let handler = code.len() as u16;
        code.extend_from_slice(&[0x4E, 0x09, 0x37, 0x01, 0xB1]); // astore_3; lconst_0; lstore 1; return
        let method = class.add_method(0x0009, "spin", "()V", code, 4, 5);
        class.add_exception(method, 3, 23, handler);
        class.encode()
    }

    #[test]
    fn depth_analysis_converges_on_long_loop_with_handler() {
        let bytes = long_loop_class();
        let (class, _, code) = code_of(&bytes, "spin", "()V");
        let insn_count = bytecode::decode(&code.code).expect("decodes").len();
        let (max_stack, max_locals, iterations) =
            analyze_counted(&code, &class.pool).expect("depth analysis converges");
        assert_eq!(max_stack, 4);
        assert_eq!(max_locals, 5);
        // Measured: one pass per instruction (17 for 17), including the loop lap and
        // the exception-handler entry.
        assert!(
            iterations <= 2 * insn_count,
            "{iterations} passes for {insn_count} instructions"
        );
    }

    #[test]
    fn replace_instruction_patches_a_real_method() {
        let bytes = boot_class();
        let method = method_ref(BOOT, "setBeam", "(IIIIZ)Z");
        let offset = instruction_offset(&bytes, "setBeam", "(IIIIZ)Z", "iconst_0");
        let before = disassembly(&bytes, "setBeam", "(IIIIZ)Z");
        let out = replace_instruction(&bytes, &method, offset, &[0x04]).expect("patch");
        let after = disassembly(&out, "setBeam", "(IIIIZ)Z");
        assert_eq!(before.len(), after.len(), "no instruction added or removed");
        let mut changed = 0;
        for (old, new) in before.iter().zip(&after) {
            if old.starts_with(&format!("{offset}: ")) {
                assert!(new.contains("iconst_1"), "{new}");
                changed += 1;
            } else {
                assert_eq!(old, new, "every other instruction is untouched");
            }
        }
        assert_eq!(changed, 1);
        verify_body(&out, &method).expect("still verifies");
        assert_eq!(
            disassembly(&out, "ready", "()Z"),
            disassembly(&bytes, "ready", "()Z"),
            "other methods are untouched"
        );
    }

    #[test]
    fn replace_instruction_rejects_unsafe_replacements() {
        let bytes = boot_class();
        let method = method_ref(BOOT, "setBeam", "(IIIIZ)Z");
        let iconst = instruction_offset(&bytes, "setBeam", "(IIIIZ)Z", "iconst_0");
        let getstatic = instruction_offset(&bytes, "setBeam", "(IIIIZ)Z", "getstatic");
        let branch = instructions(&bytes, "setBeam", "(IIIIZ)Z")
            .into_iter()
            .find(|insn| insn.mnemonic.starts_with("if"))
            .expect("setBeam branches")
            .offset;
        // Different encoded length.
        assert!(matches!(
            replace_instruction(&bytes, &method, iconst, &[0x10, 0x07]),
            Err(TransformError::PatchRejected { .. })
        ));
        // Different stack effect.
        assert!(matches!(
            replace_instruction(&bytes, &method, iconst, &[0xB1]),
            Err(TransformError::PatchRejected { .. })
        ));
        // Control flow is never replaced.
        assert!(matches!(
            replace_instruction(&bytes, &method, branch, &[0x03]),
            Err(TransformError::PatchRejected { .. })
        ));
        // Unknown opcode.
        assert!(matches!(
            replace_instruction(&bytes, &method, iconst, &[0xCA]),
            Err(TransformError::PatchRejected { .. })
        ));
        // Offset in the middle of an instruction.
        assert!(matches!(
            replace_instruction(&bytes, &method, getstatic + 1, &[0x00]),
            Err(TransformError::PatchRejected { .. })
        ));
    }

    #[test]
    fn method_patcher_caps_and_keeps_noop_edits_free() {
        let bytes = boot_class();
        let method = method_ref(BOOT, "setBeam", "(IIIIZ)Z");
        let offset = instruction_offset(&bytes, "setBeam", "(IIIIZ)Z", "iconst_0");
        let mut patcher = MethodPatcher::new(&bytes, method.clone()).expect("patcher");
        patcher.replace_instruction(offset, &[0x04]).expect("first");
        let after_first = patcher.bytes().to_vec();
        assert_eq!(patcher.patches(), 1);
        patcher.replace_instruction(offset, &[0x04]).expect("identical");
        assert_eq!(patcher.patches(), 1, "an identical replacement is a no-op");
        assert_eq!(patcher.bytes(), &after_first[..]);
        for round in 0..(MAX_PATCHES_PER_METHOD - 1) {
            let opcode = if round % 2 == 0 { 0x03 } else { 0x04 };
            patcher
                .replace_instruction(offset, &[opcode])
                .expect("within cap");
        }
        assert_eq!(patcher.patches(), MAX_PATCHES_PER_METHOD);
        assert!(matches!(
            patcher.replace_instruction(offset, &[0x03]),
            Err(TransformError::TooManyPatches { .. })
        ));
        let out = patcher.finish();
        verify_body(&out, &method).expect("still verifies");
    }

    #[test]
    fn stack_map_tables_round_trip() {
        for relative in [
            "OjbsHelper.class",
            "OjbsWorld.class",
            "OjbsScreen.class",
            "ojbs/ingame/Boot.class",
        ] {
            let bytes = fixture(relative);
            let class = ClassFile::parse(&bytes).expect("parse class");
            let mut tables = 0;
            for method in &class.methods {
                if method.code.is_none() {
                    continue;
                }
                let edit = MethodEdit::find(&bytes, &method.name, &method.descriptor)
                    .expect("walk")
                    .expect("method");
                let code = CodeAttribute::parse(&bytes, &edit).expect("code");
                let Some(index) = code.find_attr(&class.pool, "StackMapTable") else {
                    continue;
                };
                let table = StackMapTable::parse(&code.attributes[index].body).expect("parse");
                assert_eq!(
                    table.encode().expect("encode"),
                    code.attributes[index].body,
                    "{relative} {}{}",
                    method.name,
                    method.descriptor
                );
                tables += 1;
            }
            assert!(tables > 0, "{relative} has stack maps");
        }
    }

    #[test]
    fn stack_map_promotes_to_extended_form_when_delta_grows() {
        let mut table = StackMapTable {
            frames: vec![Frame {
                offset: 5,
                kind: FrameKind::Same,
            }],
        };
        assert_eq!(table.encode().expect("encode"), vec![0, 1, 5]);
        table.frames[0].offset = 300;
        let encoded = table.encode().expect("encode");
        assert_eq!(encoded, vec![0, 1, 251, 0x01, 0x2C]);
        assert_eq!(StackMapTable::parse(&encoded).expect("parse").frames[0].offset, 300);
    }

    #[test]
    fn insert_before_frame_shifts_everything_after_it() {
        let bytes = boot_class();
        let method = method_ref(BOOT, "onFrame", ON_FRAME);
        let table = stack_map_of(&bytes, "onFrame", ON_FRAME);
        let at = table.frames[0].offset as usize;
        let (class, _, code) = code_of(&bytes, "onFrame", ON_FRAME);
        let old_lines = class
            .method("onFrame", ON_FRAME)
            .and_then(|m| m.code.as_ref())
            .expect("code")
            .line_numbers
            .clone();
        let old_pairs = branch_pairs(&bytes, "onFrame", ON_FRAME);
        let old_len = code.code.len();
        let ready = field_ref_index(&bytes, BOOT, "ready", "Z").to_be_bytes();
        let inserted = [0xB2u8, ready[0], ready[1], 0x57]; // getstatic ready:Z; pop
        let out = insert_before_frame(&bytes, &method, at as u32, &inserted).expect("insert");
        let (_, _, new_code) = code_of(&out, "onFrame", ON_FRAME);
        assert_eq!(new_code.code.len(), old_len + inserted.len());

        let old_insns = instructions(&bytes, "onFrame", ON_FRAME);
        let position = old_insns
            .iter()
            .position(|insn| insn.offset as usize == at)
            .expect("frame is an instruction");
        let mut expected: Vec<&str> = old_insns.iter().map(|insn| insn.mnemonic).collect();
        expected.insert(position, "getstatic");
        expected.insert(position + 1, "pop");
        let actual: Vec<&str> = instructions(&out, "onFrame", ON_FRAME)
            .iter()
            .map(|insn| insn.mnemonic)
            .collect();
        assert_eq!(actual, expected);

        let expected_pairs: Vec<(u32, i64)> = old_pairs
            .iter()
            .map(|&(position, target)| {
                (
                    if position as usize >= at {
                        position + inserted.len() as u32
                    } else {
                        position
                    },
                    if target as usize > at {
                        target + inserted.len() as i64
                    } else {
                        target
                    },
                )
            })
            .collect();
        assert_eq!(branch_pairs(&out, "onFrame", ON_FRAME), expected_pairs);

        let expected_frames: Vec<u32> = table
            .frames
            .iter()
            .map(|frame| {
                if frame.offset as usize > at {
                    frame.offset + inserted.len() as u32
                } else {
                    frame.offset
                }
            })
            .collect();
        assert_eq!(
            stack_map_of(&out, "onFrame", ON_FRAME)
                .frames
                .iter()
                .map(|frame| frame.offset)
                .collect::<Vec<_>>(),
            expected_frames
        );

        let expected_exceptions: Vec<RawException> = code
            .exceptions
            .iter()
            .map(|entry| RawException {
                start_pc: if entry.start_pc as usize > at {
                    entry.start_pc + inserted.len() as u16
                } else {
                    entry.start_pc
                },
                end_pc: if entry.end_pc as usize > at {
                    entry.end_pc + inserted.len() as u16
                } else {
                    entry.end_pc
                },
                handler_pc: if entry.handler_pc as usize > at {
                    entry.handler_pc + inserted.len() as u16
                } else {
                    entry.handler_pc
                },
                catch_type: entry.catch_type,
            })
            .collect();
        assert_eq!(new_code.exceptions, expected_exceptions);

        let new_class = ClassFile::parse(&out).expect("parse");
        let new_lines = new_class
            .method("onFrame", ON_FRAME)
            .and_then(|m| m.code.as_ref())
            .expect("code")
            .line_numbers
            .clone();
        let expected_lines: Vec<(u16, u16)> = old_lines
            .iter()
            .map(|&(start, line)| {
                (
                    if start as usize >= at {
                        start + inserted.len() as u16
                    } else {
                        start
                    },
                    line,
                )
            })
            .collect();
        assert_eq!(new_lines, expected_lines);
        verify_body(&out, &method).expect("verifies");
    }

    #[test]
    fn insert_remaps_switches_that_do_not_move() {
        // iconst_0; pop: balanced, touches no local.
        let inserted = [0x03u8, 0x57];
        for relative in [
            "OjbsHelper.class",
            "OjbsWorld.class",
            "OjbsScreen.class",
            "ojbs/ingame/Boot.class",
        ] {
            let bytes = fixture(relative);
            let class = ClassFile::parse(&bytes).expect("parse class");
            for method in &class.methods {
                if method.code.is_none() {
                    continue;
                }
                let (_, _, code) = code_of(&bytes, &method.name, &method.descriptor);
                let Some(table_index) = code.find_attr(&class.pool, "StackMapTable") else {
                    continue;
                };
                let table =
                    StackMapTable::parse(&code.attributes[table_index].body).expect("parse");
                let insns = instructions(&bytes, &method.name, &method.descriptor);
                let Some(switch) = insns
                    .iter()
                    .find(|insn| matches!(insn.opcode, 0xAA | 0xAB))
                else {
                    continue;
                };
                let Some(frame) = table.frames.iter().find(|frame| frame.offset > switch.offset)
                else {
                    continue;
                };
                let reference = MethodRef {
                    class: class.internal_name(),
                    name: method.name.clone(),
                    descriptor: method.descriptor.clone(),
                };
                let at = frame.offset as usize;
                let old_pairs = branch_pairs(&bytes, &method.name, &method.descriptor);
                let out = insert_before_frame(&bytes, &reference, frame.offset, &inserted)
                    .expect("insert");
                let expected: Vec<(u32, i64)> = old_pairs
                    .iter()
                    .map(|&(position, target)| {
                        (
                            if position as usize >= at {
                                position + inserted.len() as u32
                            } else {
                                position
                            },
                            if target as usize > at {
                                target + inserted.len() as i64
                            } else {
                                target
                            },
                        )
                    })
                    .collect();
                assert_eq!(
                    branch_pairs(&out, &method.name, &method.descriptor),
                    expected,
                    "{relative} {}{}: switch offsets remapped in place",
                    method.name,
                    method.descriptor
                );
                verify_body(&out, &reference).expect("verifies");
                return;
            }
        }
        panic!("no fixture method has a switch before a frame");
    }

    #[test]
    fn pool_builder_reuses_existing_entries() {
        let bytes = helper_class();
        let class = ClassFile::parse(&bytes).expect("parse class");
        let raw = RawPool::parse(&bytes).expect("raw pool");
        let (existing, index) = (1..raw.count)
            .find_map(|index| match class.pool.get(index) {
                Some(CpEntry::MethodRef(..)) => class
                    .pool
                    .member_ref(index)
                    .map(|(c, n, d, _)| (MethodRef::new(c, n, d).expect("ref"), index)),
                _ => None,
            })
            .expect("a Methodref");
        let mut builder = PoolBuilder::new(&class.pool, raw.count);
        let class_index = builder.class(&existing.class).expect("class");
        let nat = builder
            .name_and_type(&existing.name, &existing.descriptor)
            .expect("nat");
        let rebuilt = builder.method_ref(class_index, nat, false).expect("ref");
        assert!(
            builder.into_entries().is_empty(),
            "every needed entry already exists"
        );
        assert_eq!(rebuilt, index);
    }

    #[test]
    fn insert_rejects_unsafe_code_and_places() {
        let bytes = boot_class();
        let method = method_ref(BOOT, "onFrame", ON_FRAME);
        let at = stack_map_of(&bytes, "onFrame", ON_FRAME).frames[0].offset as usize;
        // Not a frame boundary.
        assert!(matches!(
            insert_before_frame(&bytes, &method, 0, &[0xB2, 0x00, 0x07, 0x57]),
            Err(TransformError::PatchRejected { .. })
        ));
        // Unbalanced (leaves one slot).
        assert!(matches!(
            insert_before_frame(&bytes, &method, at as u32, &[0x03]),
            Err(TransformError::PatchRejected { .. })
        ));
        // Control flow.
        assert!(matches!(
            insert_before_frame(&bytes, &method, at as u32, &[0xA7, 0x00, 0x04]),
            Err(TransformError::PatchRejected { .. })
        ));
        // Consumes the stack below the insertion point.
        assert!(matches!(
            insert_before_frame(&bytes, &method, at as u32, &[0x57]),
            Err(TransformError::PatchRejected { .. })
        ));
        // Writes a local.
        assert!(matches!(
            insert_before_frame(&bytes, &method, at as u32, &[0x03, 0x3C, 0x1B, 0x57]),
            Err(TransformError::PatchRejected { .. })
        ));
        // Reads a local the frame does not define.
        assert!(matches!(
            insert_before_frame(&bytes, &method, at as u32, &[0x15, 0x05, 0x57]),
            Err(TransformError::PatchRejected { .. })
        ));
        // Over the insertion cap.
        let too_big = vec![0u8; MAX_INSERT_BYTES + 1];
        assert!(matches!(
            insert_before_frame(&bytes, &method, at as u32, &too_big),
            Err(TransformError::InsertTooLarge { .. })
        ));
    }

    #[test]
    fn insert_cap_accumulates_across_edits() {
        let bytes = boot_class();
        let method = method_ref(BOOT, "onFrame", ON_FRAME);
        let at = stack_map_of(&bytes, "onFrame", ON_FRAME).frames[0].offset;
        // 128 balanced bytes per edit: 31 edits fit under both caps, the 32nd
        // crosses MAX_INSERT_BYTES (31 * 128 + 129 = 4097).
        let ready = field_ref_index(&bytes, BOOT, "ready", "Z").to_be_bytes();
        let chunk: Vec<u8> = std::iter::repeat([0xB2u8, ready[0], ready[1], 0x57])
            .take(32)
            .flatten()
            .collect();
        assert_eq!(chunk.len(), 128);
        let mut patcher = MethodPatcher::new(&bytes, method.clone()).expect("patcher");
        for _ in 0..31 {
            patcher.insert_before_frame(at, &chunk).expect("within cap");
        }
        assert_eq!(patcher.inserted_bytes(), 31 * 128);
        let mut over = chunk.clone();
        over.push(0x00); // nop: still balanced
        assert_eq!(over.len(), 129);
        let before = patcher.bytes().to_vec();
        assert!(matches!(
            patcher.insert_before_frame(at, &over),
            Err(TransformError::InsertTooLarge { .. })
        ));
        assert_eq!(patcher.bytes(), &before[..], "a rejected edit changes nothing");
        verify_body(&before, &method).expect("verifies");
    }

    #[test]
    fn redirect_shared_methodref_retargets_only_this_method() {
        let bytes = boot_class();
        let method = method_ref(BOOT, "onFrame", ON_FRAME);
        let from = invoke_targets(&bytes, "onFrame", ON_FRAME)
            .into_iter()
            .find(|target| target.class == "java/lang/reflect/Method" && target.name == "invoke")
            .expect("onFrame calls Method.invoke");
        let to = MethodRef::new("ojbs/test/Hooks", "invoke", &from.descriptor).expect("target");
        let out = redirect_invocation(&bytes, &method, &from, &to).expect("redirect");
        assert!(invoke_targets(&out, "onFrame", ON_FRAME).contains(&to));
        assert!(!invoke_targets(&out, "onFrame", ON_FRAME).contains(&from));
        assert!(
            invoke_targets(&out, "openMenu", ON_FRAME).contains(&from),
            "the other caller keeps the old target"
        );
        assert!(out.len() > bytes.len(), "a new Methodref had to be appended");
        verify_body(&out, &method).expect("verifies");
    }

    #[test]
    fn redirect_rewrites_an_exclusive_methodref_in_place() {
        let mut checked = 0;
        for relative in ["OjbsHelper.class", "OjbsWorld.class", "ojbs/ingame/Boot.class"] {
            let bytes = fixture(relative);
            let class = ClassFile::parse(&bytes).expect("parse class");
            let count = pool_count(&bytes);
            if has_dynamic_constants(&class, count) {
                continue;
            }
            let mut references: Vec<(MethodRef, u16)> = Vec::new();
            for index in 1..count {
                if let Some((class_name, name, descriptor, kind)) = class.pool.member_ref(index) {
                    if kind == "field" {
                        continue;
                    }
                    references.push((
                        MethodRef {
                            class: class_name.to_string(),
                            name: name.to_string(),
                            descriptor: descriptor.to_string(),
                        },
                        index,
                    ));
                }
            }
            let mut invokes: HashMap<u16, usize> = HashMap::new();
            for method in &class.methods {
                if let Some(code) = &method.code {
                    for insn in &code.instructions {
                        if let Some(index) = invoke_operand_index(insn) {
                            *invokes.entry(index).or_insert(0) += 1;
                        }
                    }
                }
            }
            let exclusive = references.iter().find(|(_, index)| {
                invokes.get(index).copied() == Some(1)
                    && methodref_reference_count(&class, count, *index) == 1
            });
            let Some((from, from_index)) = exclusive else {
                continue;
            };
            let Some(to) = references
                .iter()
                .find(|(reference, index)| {
                    reference.descriptor == from.descriptor && index != from_index
                })
                .map(|(reference, _)| reference.clone())
            else {
                continue;
            };
            let (caller_name, caller_desc) = class
                .methods
                .iter()
                .find_map(|method| {
                    let code = method.code.as_ref()?;
                    code.instructions
                        .iter()
                        .any(|insn| invoke_operand_index(insn) == Some(*from_index))
                        .then(|| (method.name.clone(), method.descriptor.clone()))
                })
                .expect("caller");
            let method = MethodRef {
                class: class.internal_name(),
                name: caller_name,
                descriptor: caller_desc,
            };
            let before_count = pool_count(&bytes);
            let out = redirect_invocation(&bytes, &method, from, &to).expect("redirect");
            assert_eq!(
                pool_count(&out),
                before_count,
                "in-place rewrite adds no pool entries"
            );
            let targets = invoke_targets(&out, &method.name, &method.descriptor);
            assert!(targets.contains(&to));
            assert!(!targets.contains(from));
            verify_body(&out, &method).expect("verifies");
            checked += 1;
        }
        assert!(checked > 0, "at least one fixture has an exclusive call");
    }

    #[test]
    fn redirect_rejects_descriptor_mismatch() {
        let bytes = boot_class();
        let method = method_ref(BOOT, "onFrame", ON_FRAME);
        let from = invoke_targets(&bytes, "onFrame", ON_FRAME)
            .into_iter()
            .find(|target| target.class == "java/lang/reflect/Method")
            .expect("call");
        let to = MethodRef::new("ojbs/test/Hooks", "length", "()I").expect("target");
        assert!(matches!(
            redirect_invocation(&bytes, &method, &from, &to),
            Err(TransformError::PatchRejected { .. })
        ));
        assert!(matches!(
            build_registry(&[format!("redirect:{from}={to}")]),
            Err(TransformError::RuleFailed { .. })
        ));
    }

    #[test]
    fn redirect_rule_applies_through_the_transformer() {
        let bytes = helper_class();
        let from = method_ref(
            "OjbsHelper",
            "sanitizeModRow",
            "(Ljava/lang/String;)Ljava/lang/String;",
        );
        let to = method_ref(
            "ojbs/test/Hooks",
            "sanitize",
            "(Ljava/lang/String;)Ljava/lang/String;",
        );
        let spec = format!("redirect={from}={to}");
        let registry = build_registry(&[spec]).expect("registry");
        assert_eq!(registry.len(), 1);
        let rule = &registry.rules()[0];
        let helper = ClassInfo::parse(&bytes).expect("info");
        assert!(rule.matches(&helper));
        let boot = ClassInfo::parse(&boot_class()).expect("info");
        assert!(!rule.matches(&boot), "the rule is exact to the named class");

        let callers: Vec<(String, String)> = ClassFile::parse(&bytes)
            .expect("parse")
            .methods
            .iter()
            .filter(|method| method.code.is_some())
            .filter(|method| {
                invoke_targets(&bytes, &method.name, &method.descriptor).contains(&from)
            })
            .map(|method| (method.name.clone(), method.descriptor.clone()))
            .collect();
        assert!(!callers.is_empty(), "the fixture calls sanitizeModRow");

        let transformer = Transformer::new(registry);
        let out = transformer.transform("OjbsHelper", &bytes).expect("changed");
        for (name, descriptor) in &callers {
            let targets = invoke_targets(&out, name, descriptor);
            assert!(!targets.contains(&from), "{name}{descriptor} still calls the old target");
            assert!(targets.contains(&to), "{name}{descriptor} calls the new target");
        }
        assert_eq!(transformer.transform("OjbsHelper", &out), None, "idempotent");
    }

    #[test]
    fn redirect_specs_parse_and_reject_garbage() {
        let good = format!("redirect={BOOT}#onFrame{ON_FRAME}=ojbs/test/Hooks#onFrame{ON_FRAME}");
        assert_eq!(build_registry(&[good]).expect("registry").len(), 1);
        assert!(matches!(
            build_registry(&[format!("redirect={BOOT}#onFrame{ON_FRAME}")]),
            Err(TransformError::RuleFailed { .. })
        ));
        assert!(matches!(
            build_registry(&["redirect=no-hash=whatever".to_string()]),
            Err(TransformError::PatchRejected { .. })
        ));
        assert!(matches!(
            build_registry(&[format!(
                "redirect={BOOT}#onFrame{ON_FRAME}=ojbs/test/Hooks#bad()I"
            )]),
            Err(TransformError::RuleFailed { .. })
        ));
    }

    #[test]
    fn patcher_rejects_a_method_from_another_class() {
        let bytes = boot_class();
        assert!(matches!(
            MethodPatcher::new(&bytes, method_ref("OjbsHelper", "onFrame", ON_FRAME)),
            Err(TransformError::PatchRejected { .. })
        ));
        assert!(matches!(
            MethodPatcher::new(&bytes, method_ref(BOOT, "noSuchMethod", "()V")),
            Err(TransformError::MethodNotFound { .. })
        ));
    }

    #[test]
    fn verify_rejects_a_branch_pointing_into_an_instruction() {
        let bytes = boot_class();
        let method = method_ref(BOOT, "onFrame", ON_FRAME);
        let (_, edit, _) = code_of(&bytes, "onFrame", ON_FRAME);
        let branch = instructions(&bytes, "onFrame", ON_FRAME)
            .into_iter()
            .find(|insn| matches!(insn.operand, Operand::S2(_) if is_branch_opcode(insn.opcode)))
            .expect("branch");
        let mut broken = bytes.clone();
        let delta_at = edit.code_offset + branch.offset as usize + 1;
        // Delta 1 lands one byte into the instruction: never an instruction start.
        broken[delta_at..delta_at + 2].copy_from_slice(&1i16.to_be_bytes());
        assert!(matches!(
            verify_body(&broken, &method),
            Err(TransformError::VerifyFailed { .. })
        ));
    }

    #[test]
    fn method_refs_parse_and_validate() {
        let reference = MethodRef::parse(
            "net.minecraft.client.Minecraft#getMinecraft()Lnet/minecraft/client/Minecraft;",
        )
        .expect("parse");
        assert_eq!(reference.class, "net/minecraft/client/Minecraft");
        assert_eq!(reference.name, "getMinecraft");
        assert_eq!(reference.descriptor, "()Lnet/minecraft/client/Minecraft;");
        assert_eq!(
            reference.to_string(),
            "net/minecraft/client/Minecraft#getMinecraft()Lnet/minecraft/client/Minecraft;"
        );
        assert!(MethodRef::parse("no-hash").is_err());
        assert!(MethodRef::parse("a/b/C#m").is_err());
        assert!(MethodRef::parse("a/b/C#m(").is_err());
        assert!(MethodRef::parse("a/b/C#m([)V").is_err());
        assert!(MethodRef::parse("a/b/C#m()Q").is_err());
    }

    // ------------------------------------------------------------ injection points

    /// Pool laid out by hand so every index in the matcher tests is explicit:
    /// 1 Utf8 ave, 2 Class, 3 Utf8 a, 4 Utf8 (I)V, 5 NameAndType, 6 Methodref,
    /// 7 Utf8 x, 8 Utf8 I, 9 NameAndType, 10 Fieldref, 11 Utf8 java/lang/StringBuilder,
    /// 12 Class, 13 Utf8 hello, 14 String, 15 Integer 7.
    fn matching_pool() -> ConstantPool {
        let entries = [
            CpEntry::Utf8("ave".to_string()),
            CpEntry::Class(1),
            CpEntry::Utf8("a".to_string()),
            CpEntry::Utf8("(I)V".to_string()),
            CpEntry::NameAndType(3, 4),
            CpEntry::MethodRef(2, 5),
            CpEntry::Utf8("x".to_string()),
            CpEntry::Utf8("I".to_string()),
            CpEntry::NameAndType(7, 8),
            CpEntry::FieldRef(2, 9),
            CpEntry::Utf8("java/lang/StringBuilder".to_string()),
            CpEntry::Class(11),
            CpEntry::Utf8("hello".to_string()),
            CpEntry::String(13),
            CpEntry::Integer(7),
        ];
        let mut pool = ConstantPool::default();
        for entry in entries {
            pool.push(entry).expect("pool slot");
        }
        pool
    }

    /// invokestatic ave.a(I)V; getfield ave.x:I; putstatic ave.x:I; new StringBuilder;
    /// ldc "hello"; ldc 7; iconst_3; return.
    fn matching_code() -> Vec<u8> {
        vec![
            0xB8, 0x00, 0x06, // 0: invokestatic #6
            0xB4, 0x00, 0x0A, // 3: getfield #10
            0xB3, 0x00, 0x0A, // 6: putstatic #10
            0xBB, 0x00, 0x0C, // 9: new #12
            0x12, 0x0E, // 12: ldc #14 (String "hello")
            0x12, 0x0F, // 14: ldc #15 (Integer 7)
            0x06, // 16: iconst_3
            0xB1, // 17: return
        ]
    }

    fn matching_insns() -> Vec<Insn> {
        bytecode::decode(&matching_code()).expect("synthetic code decodes")
    }

    fn member(class: &str, name: &str, descriptor: &str) -> MemberRef {
        MemberRef::new(class, name, descriptor).expect("member ref")
    }

    #[test]
    fn injection_point_matches_invoke_field_new_and_constants() {
        let pool = matching_pool();
        let insns = matching_insns();
        let invoke = InjectionPoint::Invoke {
            target: member("ave", "a", "(I)V"),
            ordinal: None,
        };
        assert_eq!(invoke.match_offsets(&insns, &pool, "t").expect("match"), vec![0]);

        let field = InjectionPoint::Field {
            target: member("ave", "x", "I"),
            access: FieldAccess::Any,
            ordinal: None,
        };
        assert_eq!(field.match_offsets(&insns, &pool, "t").expect("match"), vec![3, 6]);
        let get = InjectionPoint::Field {
            target: member("ave", "x", "I"),
            access: FieldAccess::Get,
            ordinal: None,
        };
        assert_eq!(get.match_offsets(&insns, &pool, "t").expect("match"), vec![3]);
        let put = InjectionPoint::Field {
            target: member("ave", "x", "I"),
            access: FieldAccess::Put,
            ordinal: None,
        };
        assert_eq!(put.match_offsets(&insns, &pool, "t").expect("match"), vec![6]);
        let second = InjectionPoint::Field {
            target: member("ave", "x", "I"),
            access: FieldAccess::Any,
            ordinal: Some(1),
        };
        assert_eq!(second.match_offsets(&insns, &pool, "t").expect("match"), vec![6]);

        let new = InjectionPoint::New {
            ty: "java/lang/StringBuilder".to_string(),
            ordinal: None,
        };
        assert_eq!(new.match_offsets(&insns, &pool, "t").expect("match"), vec![9]);

        let string = InjectionPoint::Constant {
            value: ConstantValue::String("hello".to_string()),
            ordinal: None,
        };
        assert_eq!(string.match_offsets(&insns, &pool, "t").expect("match"), vec![12]);
        let integer = InjectionPoint::Constant {
            value: ConstantValue::Int(7),
            ordinal: None,
        };
        assert_eq!(integer.match_offsets(&insns, &pool, "t").expect("match"), vec![14]);
        let small = InjectionPoint::Constant {
            value: ConstantValue::Int(3),
            ordinal: None,
        };
        assert_eq!(small.match_offsets(&insns, &pool, "t").expect("match"), vec![16]);

        // Owner filter, name filter and ordinal all narrow the same walk.
        let other_owner = InjectionPoint::Invoke {
            target: member("java/lang/String", "a", "(I)V"),
            ordinal: None,
        };
        assert!(other_owner.match_offsets(&insns, &pool, "t").expect("match").is_empty());
        let no_ordinal = InjectionPoint::Invoke {
            target: member("ave", "a", "(I)V"),
            ordinal: Some(1),
        };
        assert!(no_ordinal.match_offsets(&insns, &pool, "t").expect("match").is_empty());
    }

    #[test]
    fn injection_point_matches_head_tail_and_returns() {
        let pool = matching_pool();
        let insns = matching_insns();
        assert_eq!(
            InjectionPoint::Head.match_offsets(&insns, &pool, "t").expect("head"),
            vec![0]
        );
        assert_eq!(
            InjectionPoint::Tail.match_offsets(&insns, &pool, "t").expect("tail"),
            vec![17]
        );
        assert_eq!(
            InjectionPoint::Return { ordinal: None }
                .match_offsets(&insns, &pool, "t")
                .expect("returns"),
            vec![17]
        );

        // A real method with several returns: the ordinal picks the n-th.
        let bytes = boot_class();
        let all = InjectionPoint::Return { ordinal: None }
            .match_offsets(
                &instructions(&bytes, "onFrame", ON_FRAME),
                &ClassFile::parse(&bytes).expect("class").pool,
                "t",
            )
            .expect("returns");
        assert!(all.len() > 1, "the fixture returns more than once");
        for (index, offset) in all.iter().enumerate() {
            let one = InjectionPoint::Return { ordinal: Some(index) }
                .match_offsets(
                    &instructions(&bytes, "onFrame", ON_FRAME),
                    &ClassFile::parse(&bytes).expect("class").pool,
                    "t",
                )
                .expect("return ordinal");
            assert_eq!(one, vec![*offset]);
        }
    }

    #[test]
    fn injection_point_scan_is_bounded() {
        let insns: Vec<Insn> = (0..=MAX_INSN_SCAN as u32)
            .map(|offset| Insn {
                offset,
                opcode: 0x00,
                mnemonic: "nop",
                operand: Operand::None,
            })
            .collect();
        assert!(matches!(
            InjectionPoint::Head.match_offsets(&insns, &matching_pool(), "bounded"),
            Err(TransformError::RuleFailed { .. })
        ));
    }

    // ------------------------------------------------------------ mixin rule parsing

    #[test]
    fn mixin_specs_parse_and_reject_garbage() {
        for spec in [
            "ave#h()V:head:OjbsHooks.onFrame",
            "ave:h:()V:head:OjbsHooks.onFrame",
            "ave:h:()V:invoke:ave.a(I)V:OjbsHooks.redirect",
            "ave#h()V:tail:OjbsHooks.onTail",
            "ave#h()V:return:OjbsHooks.onReturn:mode=return",
            "ave#h()V:return:2:OjbsHooks.onReturn:mode=return",
            "ave#h()V:invoke:ave.a(I)V:OjbsHooks.redirect",
            "ave#h()V:invoke:ave#a(I)V:0:OjbsHooks.redirect",
            "ave#h()V:field:ave#x:I:get:OjbsHooks.onField:mode=redirect",
            "ave#h()V:constant:\"hello\":OjbsHooks.onConstant:mode=constant",
            "ave#h()V:new:java/lang/StringBuilder:OjbsHooks.onCreate",
            "ave#h()V:head:OjbsHooks.before:this=true",
            "ave#h()V:head:OjbsHooks.onBeam:cancellable=true",
        ] {
            let rule = MixinRule::parse(spec).unwrap_or_else(|error| panic!("{spec}: {error}"));
            assert!(rule.name().starts_with("mixin:"), "{spec}");
        }
        for spec in [
            "ave#h()V:nope:OjbsHooks.x",                              // unknown point
            "ave#h()V:head",                                          // no callback
            "ave#h()V:head:OjbsHooks.x:mode=frobnicate",               // unknown mode
            "ave#h()V:head:OjbsHooks.x:ordinal=2",                     // head takes no ordinal
            "ave#h()V:return:OjbsHooks.x:mode=arg",                    // arg needs an index
            "ave#h()V:head:OjbsHooks.x:cancellable=true:mode=redirect", // cancellable is inject-only
            "ave#h()V:head:OjbsHooks.x:unknown=1",                     // unknown option
            "no-hash:head:OjbsHooks.x",                                // bad target
            "ave#h()V:field:ave#x:not-a-type:OjbsHooks.x",             // bad field descriptor
        ] {
            assert!(MixinRule::parse(spec).is_err(), "{spec} should be rejected");
        }
        assert!(matches!(
            build_registry(&["mixin=ave#h()V:head:OjbsHooks.x".to_string()]),
            Ok(registry) if registry.len() == 1
        ));
    }

    fn mixin(spec: &str) -> MixinRule {
        MixinRule::parse(spec).unwrap_or_else(|error| panic!("parse {spec}: {error}"))
    }

    /// `(offset, descriptor)` of every invokestatic to `class.name` in one method.
    fn callback_calls(
        bytes: &[u8],
        method: &str,
        descriptor: &str,
        class: &str,
        name: &str,
    ) -> Vec<(u32, String)> {
        let parsed = ClassFile::parse(bytes).expect("parse class");
        let Some(code) = parsed.method(method, descriptor).and_then(|m| m.code.as_ref()) else {
            return Vec::new();
        };
        code.instructions
            .iter()
            .filter_map(|insn| {
                let index = invoke_operand_index(insn)?;
                let (owner, called, desc, _) = parsed.pool.member_ref(index)?;
                (owner == class && called == name).then(|| (insn.offset, desc.to_string()))
            })
            .collect()
    }

    /// Instruction index of the first invoke of `target` in a method.
    fn invoke_position(
        bytes: &[u8],
        method: &str,
        descriptor: &str,
        target: &MethodRef,
    ) -> Option<usize> {
        let parsed = ClassFile::parse(bytes).expect("parse class");
        let code = parsed.method(method, descriptor)?.code.as_ref()?;
        code.instructions.iter().position(|insn| {
            let Some(index) = invoke_operand_index(insn) else {
                return false;
            };
            parsed.pool.member_ref(index)
                == Some((target.class.as_str(), target.name.as_str(), target.descriptor.as_str(), "method"))
        })
    }

    fn first_field_access(
        bytes: &[u8],
        method: &str,
        descriptor: &str,
    ) -> Option<(u32, MemberRef, FieldAccess)> {
        let parsed = ClassFile::parse(bytes).expect("parse class");
        let code = parsed.method(method, descriptor)?.code.as_ref()?;
        for insn in &code.instructions {
            if !is_field_op(insn.opcode) {
                continue;
            }
            let index = operand_index(insn)?;
            let (class, name, desc, _) = parsed.pool.member_ref(index)?;
            let access = if matches!(insn.opcode, 0xB2 | 0xB4) {
                FieldAccess::Get
            } else {
                FieldAccess::Put
            };
            return Some((
                insn.offset,
                MemberRef::new(class, name, desc).expect("field ref"),
                access,
            ));
        }
        None
    }

    fn first_new(bytes: &[u8]) -> Option<(String, String, String)> {
        let parsed = ClassFile::parse(bytes).expect("parse class");
        for method in &parsed.methods {
            let Some(code) = &method.code else { continue };
            for insn in &code.instructions {
                if insn.opcode != 0xBB {
                    continue;
                }
                let ty = parsed.pool.class_name(operand_index(insn)?)?;
                return Some((method.name.clone(), method.descriptor.clone(), ty.to_string()));
            }
        }
        None
    }

    fn first_string_constant(bytes: &[u8], wanted: &str) -> Option<(String, String, u32)> {
        let parsed = ClassFile::parse(bytes).expect("parse class");
        for method in &parsed.methods {
            let Some(code) = &method.code else { continue };
            for insn in &code.instructions {
                if !matches!(insn.opcode, 0x12 | 0x13) {
                    continue;
                }
                let Some(index) = operand_index(insn) else { continue };
                if parsed.pool.string_value(index) == Some(wanted) {
                    return Some((method.name.clone(), method.descriptor.clone(), insn.offset));
                }
            }
        }
        None
    }

    // ------------------------------------------------------------ mixin rule modes

    #[test]
    fn inject_head_inserts_callback_at_entry() {
        let bytes = boot_class();
        let method = method_ref(BOOT, "onFrame", ON_FRAME);
        let rule = mixin(&format!("{BOOT}#onFrame{ON_FRAME}:head:OjbsHooks.beforeFrame"));
        let out = rule.transform(&bytes).expect("inject");
        let calls = callback_calls(&out, "onFrame", ON_FRAME, "OjbsHooks", "beforeFrame");
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].1, ON_FRAME, "callback takes the target's arguments");
        let insns = instructions(&out, "onFrame", ON_FRAME);
        assert_eq!(insns[0].mnemonic, "aload", "argument load first");
        assert_eq!(insns[1].mnemonic, "invokestatic");
        verify_body(&out, &method).expect("still verifies");
    }

    #[test]
    fn inject_at_return_hits_every_return() {
        let bytes = boot_class();
        let method = method_ref(BOOT, "onFrame", ON_FRAME);
        let returns = instructions(&bytes, "onFrame", ON_FRAME)
            .iter()
            .filter(|insn| is_return_opcode(insn.opcode))
            .count();
        assert!(returns > 1);
        let rule = mixin(&format!("{BOOT}#onFrame{ON_FRAME}:return:OjbsHooks.onReturn"));
        let out = rule.transform(&bytes).expect("inject");
        let calls = callback_calls(&out, "onFrame", ON_FRAME, "OjbsHooks", "onReturn");
        assert_eq!(calls.len(), returns);
        // Every callback call is immediately followed by the return it guards.
        let insns = instructions(&out, "onFrame", ON_FRAME);
        for (offset, _) in &calls {
            let position = insns.iter().position(|insn| insn.offset == *offset).expect("call");
            assert!(
                is_return_opcode(insns[position + 1].opcode),
                "call at {offset} is followed by a return"
            );
        }
        verify_body(&out, &method).expect("still verifies");
    }

    #[test]
    fn inject_cancellable_head_emits_branch_and_frame() {
        let bytes = boot_class();
        let descriptor = "(IIIIZ)Z";
        let method = method_ref(BOOT, "setBeam", descriptor);
        let before = stack_map_of(&bytes, "setBeam", descriptor).frames.len();
        let rule = mixin(&format!(
            "{BOOT}#setBeam{descriptor}:head:OjbsHooks.onBeam:cancellable=true"
        ));
        let out = rule.transform(&bytes).expect("inject");
        let insns = instructions(&out, "setBeam", descriptor);
        assert!(insns.iter().any(|insn| insn.mnemonic == "ifeq"), "cancel branch");
        assert!(insns.iter().any(|insn| insn.mnemonic == "ireturn"), "early return");
        let calls = callback_calls(&out, "setBeam", descriptor, "OjbsHooks", "onBeam");
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].1, "(IIIIZ)Z", "boolean callback over the target args");
        let after = stack_map_of(&out, "setBeam", descriptor);
        assert_eq!(after.frames.len(), before + 1, "one frame for the early-exit label");
        verify_body(&out, &method).expect("still verifies");
    }

    #[test]
    fn inject_at_invoke_lands_before_the_call() {
        let bytes = boot_class();
        let from = invoke_targets(&bytes, "onFrame", ON_FRAME)
            .into_iter()
            .find(|target| target.class == "java/lang/reflect/Method" && target.name == "invoke")
            .expect("onFrame calls Method.invoke");
        let rule = mixin(&format!(
            "{BOOT}#onFrame{ON_FRAME}:invoke:{from}:OjbsHooks.beforeInvoke"
        ));
        let out = rule.transform(&bytes).expect("inject");
        let position = invoke_position(&out, "onFrame", ON_FRAME, &from).expect("call still there");
        let insns = instructions(&out, "onFrame", ON_FRAME);
        assert_eq!(insns[position - 1].mnemonic, "invokestatic");
        let calls = callback_calls(&out, "onFrame", ON_FRAME, "OjbsHooks", "beforeInvoke");
        assert_eq!(calls.len(), 1);
        verify_body(&out, &method_ref(BOOT, "onFrame", ON_FRAME)).expect("still verifies");
    }

    #[test]
    fn redirect_invoke_point_retargets_the_call() {
        let bytes = boot_class();
        let from = invoke_targets(&bytes, "onFrame", ON_FRAME)
            .into_iter()
            .find(|target| target.class == "java/lang/reflect/Method" && target.name == "invoke")
            .expect("onFrame calls Method.invoke");
        let rule = mixin(&format!(
            "{BOOT}#onFrame{ON_FRAME}:invoke:{from}:OjbsHooks.invoke:mode=redirect"
        ));
        let out = rule.transform(&bytes).expect("redirect");
        let expected = MethodRef::new(
            "OjbsHooks",
            "invoke",
            "(Ljava/lang/reflect/Method;Ljava/lang/Object;[Ljava/lang/Object;)Ljava/lang/Object;",
        )
        .expect("callback ref");
        let targets = invoke_targets(&out, "onFrame", ON_FRAME);
        assert!(targets.contains(&expected), "receiver folded into the callback");
        assert!(!targets.contains(&from));
        verify_body(&out, &method_ref(BOOT, "onFrame", ON_FRAME)).expect("still verifies");
    }

    #[test]
    fn redirect_field_point_rewrites_the_access() {
        let bytes = boot_class();
        let (offset, target, access) =
            first_field_access(&bytes, "onFrame", ON_FRAME).expect("onFrame reads a field");
        let access_text = match access {
            FieldAccess::Get => "get",
            FieldAccess::Put => "put",
            FieldAccess::Any => "get",
        };
        let rule = mixin(&format!(
            "{BOOT}#onFrame{ON_FRAME}:field:{target}:{access_text}:OjbsHooks.onField:mode=redirect"
        ));
        let out = rule.transform(&bytes).expect("redirect");
        let insns = instructions(&out, "onFrame", ON_FRAME);
        let position = insns.iter().position(|insn| insn.offset == offset).expect("site");
        assert_eq!(insns[position].mnemonic, "invokestatic");
        let calls = callback_calls(&out, "onFrame", ON_FRAME, "OjbsHooks", "onField");
        assert_eq!(calls.len(), 1);
        verify_body(&out, &method_ref(BOOT, "onFrame", ON_FRAME)).expect("still verifies");
    }

    #[test]
    fn modify_return_value_wraps_every_return() {
        let bytes = boot_class();
        let descriptor = "(IIIIZ)Z";
        let rule = mixin(&format!(
            "{BOOT}#setBeam{descriptor}:return:OjbsHooks.onBeamReturn:mode=return"
        ));
        let out = rule.transform(&bytes).expect("modify return");
        let calls = callback_calls(&out, "setBeam", descriptor, "OjbsHooks", "onBeamReturn");
        assert!(!calls.is_empty());
        for (_, desc) in &calls {
            assert_eq!(desc, "(IIIIZZ)Z", "args plus the return value");
        }
        let insns = instructions(&out, "setBeam", descriptor);
        for (offset, _) in &calls {
            let position = insns.iter().position(|insn| insn.offset == *offset).expect("call");
            assert_eq!(insns[position + 1].mnemonic, "ireturn");
        }
        verify_body(&out, &method_ref(BOOT, "setBeam", descriptor)).expect("still verifies");
    }

    // ------------------------------------------------------------ local variable ranges

    /// Reads `LocalVariableTable` entries back as
    /// `(start, length, name, descriptor, slot)`.
    fn local_variables(
        bytes: &[u8],
        name: &str,
        descriptor: &str,
    ) -> Vec<(u16, u16, String, String, u16)> {
        let (class, _, code) = code_of(bytes, name, descriptor);
        let Some(index) = code.find_attr(&class.pool, "LocalVariableTable") else {
            return Vec::new();
        };
        let body = &code.attributes[index].body;
        let count = read_u2(body, 0).expect("count") as usize;
        let mut out = Vec::with_capacity(count);
        for entry in 0..count {
            let at = 2 + entry * 10;
            let read = |offset: usize| read_u2(body, at + offset).expect("u2");
            out.push((
                read(0),
                read(2),
                class.pool.utf8(read(4)).unwrap_or("?").to_string(),
                class.pool.utf8(read(6)).unwrap_or("?").to_string(),
                read(8),
            ));
        }
        out
    }

    /// One-method synthetic target: body, caps and `LocalVariableTable` entries.
    fn class_with_locals(
        name: &str,
        method: &str,
        descriptor: &str,
        code: Vec<u8>,
        max_stack: u16,
        max_locals: u16,
        locals: &[(u16, u16, &str, &str, u16)],
    ) -> Vec<u8> {
        let mut class = TestClass::new(name);
        let index = class.add_method(0x0001, method, descriptor, code, max_stack, max_locals);
        for local in locals {
            class.add_local(index, local.0, local.1, local.2, local.3, local.4);
        }
        class.encode()
    }

    /// `bjl.a(Lpr;)Z`: `flag = 1; return flag;` with parameter ranges that span the
    /// return instruction - the shape a javac `-g` build emits.
    fn can_render_name_class() -> Vec<u8> {
        class_with_locals(
            "bjl",
            "a",
            "(Lpr;)Z",
            vec![0x04, 0x3C, 0x1B, 0xAC], // iconst_1; istore_2; iload_2; ireturn
            1,
            3,
            &[
                (0, 4, "this", "Lbjl;", 0),
                (0, 4, "entity", "Lpr;", 1),
                (2, 2, "flag", "Z", 2),
                (0, 3, "ending", "I", 2),
            ],
        )
    }

    #[test]
    fn return_patch_extends_local_ranges_instead_of_splitting_them() {
        let bytes = can_render_name_class();
        let method = method_ref("bjl", "a", "(Lpr;)Z");
        let rule = mixin("bjl#a(Lpr;)Z:return:OjbsHooks.onCanRenderName:this=true:mode=return");
        // Before the fix this was "insertion inside a local variable range would split it".
        let out = rule.transform(&bytes).expect("return patch");
        // 11 inserted bytes: istore 3; aload 0; aload 1; iload 3; invokestatic.
        assert_eq!(
            local_variables(&out, "a", "(Lpr;)Z"),
            vec![
                (0, 15, "this".to_string(), "Lbjl;".to_string(), 0),
                (0, 15, "entity".to_string(), "Lpr;".to_string(), 1),
                (2, 13, "flag".to_string(), "Z".to_string(), 2),
                // Ended exactly at the return: still ends where the inserted code starts.
                (0, 3, "ending".to_string(), "I".to_string(), 2),
            ]
        );
        verify_body(&out, &method).expect("still verifies");
    }

    #[test]
    fn return_mode_parks_the_value_so_the_callback_replaces_it() {
        let bytes = can_render_name_class();
        let rule = mixin("bjl#a(Lpr;)Z:return:OjbsHooks.onCanRenderName:this=true:mode=return");
        let out = rule.transform(&bytes).expect("return patch");
        let insns = instructions(&out, "a", "(Lpr;)Z");
        let call = insns
            .iter()
            .position(|insn| insn.mnemonic == "invokestatic")
            .expect("callback");
        assert_eq!(
            insns[call..].iter().map(|insn| insn.mnemonic).collect::<Vec<_>>(),
            vec!["invokestatic", "ireturn"],
            "the callback result is what the return consumes"
        );
        // value parked, receiver and argument pushed under it, value loaded on top
        assert_eq!(insns[call - 4].mnemonic, "istore");
        assert_eq!(insns[call - 4].operand, Operand::U1(3));
        assert_eq!(insns[call - 3].mnemonic, "aload");
        assert_eq!(insns[call - 3].operand, Operand::U1(0));
        assert_eq!(insns[call - 2].mnemonic, "aload");
        assert_eq!(insns[call - 2].operand, Operand::U1(1));
        assert_eq!(insns[call - 1].mnemonic, "iload");
        assert_eq!(insns[call - 1].operand, Operand::U1(3));
    }

    #[test]
    fn return_ordinal_patches_one_return_and_extends_its_ranges() {
        // Two returns and no branch between them: ordinal 1 names the second.
        let bytes = class_with_locals(
            "multi",
            "a",
            "(I)Z",
            vec![0x1B, 0xAC, 0x1B, 0xAC], // iload_1; ireturn; iload_1; ireturn
            1,
            2,
            &[
                (0, 4, "this", "Lmulti;", 0),
                (0, 4, "arg", "I", 1),
            ],
        );
        let rule = mixin("multi#a(I)Z:return:1:OjbsHooks.onSecond:this=true:mode=return");
        let out = rule.transform(&bytes).expect("second return");
        assert_eq!(
            callback_calls(&out, "a", "(I)Z", "OjbsHooks", "onSecond").len(),
            1,
            "only the second return was patched"
        );
        let insns = instructions(&out, "a", "(I)Z");
        assert_eq!(insns[1].mnemonic, "ireturn", "the first return is untouched");
        assert_eq!(insns[insns.len() - 1].mnemonic, "ireturn");
        assert_eq!(insns[insns.len() - 2].mnemonic, "invokestatic");
        assert_eq!(
            local_variables(&out, "a", "(I)Z"),
            vec![
                (0, 15, "this".to_string(), "Lmulti;".to_string(), 0),
                (0, 15, "arg".to_string(), "I".to_string(), 1),
            ]
        );
        verify_body(&out, &method_ref("multi", "a", "(I)Z")).expect("still verifies");
    }

    #[test]
    fn return_patch_works_without_a_local_variable_table() {
        let bytes = class_with_locals("plain", "a", "()Z", vec![0x04, 0xAC], 1, 1, &[]);
        let rule = mixin("plain#a()Z:return:OjbsHooks.onPlain:mode=return");
        let out = rule.transform(&bytes).expect("patch without LVT");
        assert!(local_variables(&out, "a", "()Z").is_empty());
        assert_eq!(
            callback_calls(&out, "a", "()Z", "OjbsHooks", "onPlain"),
            vec![(5, "(Z)Z".to_string())]
        );
        verify_body(&out, &method_ref("plain", "a", "()Z")).expect("still verifies");
    }

    #[test]
    fn real_return_rules_patch_methods_with_spanning_local_ranges() {
        // bjl.a(Lpr;)Z - boolean return, receiver in the callback.
        let bjl = can_render_name_class();
        let out = mixin("bjl#a(Lpr;)Z:return:ojbs.Hooks.onCanRenderName:this=true:mode=return")
            .transform(&bjl)
            .expect("bjl");
        assert_eq!(
            callback_calls(&out, "a", "(Lpr;)Z", "ojbs/Hooks", "onCanRenderName"),
            vec![(11, "(Lbjl;Lpr;Z)Z".to_string())]
        );
        verify_body(&out, &method_ref("bjl", "a", "(Lpr;)Z")).expect("bjl verifies");

        // bfk.a(FZ)F - float return, float and boolean arguments.
        let bfk = class_with_locals(
            "bfk",
            "a",
            "(FZ)F",
            vec![0x23, 0xAE], // fload_1; freturn
            1,
            3,
            &[
                (0, 2, "this", "Lbfk;", 0),
                (0, 2, "partialTicks", "F", 1),
                (0, 2, "hand", "Z", 2),
            ],
        );
        let out = mixin("bfk#a(FZ)F:return:ojbs.Hooks.onGetFOV:this=true:mode=return")
            .transform(&bfk)
            .expect("bfk");
        assert_eq!(
            callback_calls(&out, "a", "(FZ)F", "ojbs/Hooks", "onGetFOV"),
            vec![(11, "(Lbfk;FZF)F".to_string())]
        );
        verify_body(&out, &method_ref("bfk", "a", "(FZ)F")).expect("bfk verifies");

        // avo.a(F)V - void return, plain inject at the return point (the shipped
        // rule has no mode=return): the callback returns nothing, nothing to replace.
        let avo = class_with_locals(
            "avo",
            "a",
            "(F)V",
            vec![0x23, 0xB1], // fload_1; return
            1,
            2,
            &[(0, 2, "this", "Lavo;", 0), (0, 2, "partialTicks", "F", 1)],
        );
        let out = mixin("avo#a(F)V:return:ojbs.Hooks.onRenderOverlayReturn:this=true")
            .transform(&avo)
            .expect("avo");
        assert_eq!(
            callback_calls(&out, "a", "(F)V", "ojbs/Hooks", "onRenderOverlayReturn"),
            vec![(5, "(Lavo;F)V".to_string())]
        );
        assert_eq!(
            local_variables(&out, "a", "(F)V"),
            vec![
                (0, 9, "this".to_string(), "Lavo;".to_string(), 0),
                (0, 9, "partialTicks".to_string(), "F".to_string(), 1),
            ]
        );
        verify_body(&out, &method_ref("avo", "a", "(F)V")).expect("avo verifies");

        // Void has no value for mode=return to replace: fail closed, never a bad patch.
        assert!(matches!(
            mixin("avo#a(F)V:return:ojbs.Hooks.onRenderOverlayReturn:this=true:mode=return")
                .transform(&avo),
            Err(TransformError::CallbackMismatch { .. })
        ));
    }

    #[test]
    fn local_range_that_cannot_survive_the_insertion_fails_closed() {
        // A range past the end of the body cannot be remapped: reject the whole patch.
        let bytes = class_with_locals(
            "broken",
            "a",
            "()Z",
            vec![0x04, 0xAC],
            1,
            1,
            &[(0, 60_000, "bogus", "I", 0)],
        );
        let rule = mixin("broken#a()Z:return:OjbsHooks.onBroken:mode=return");
        assert!(matches!(
            rule.transform(&bytes),
            Err(TransformError::PatchRejected { .. })
        ));
    }

    #[test]
    fn modify_arg_replaces_one_argument() {
        let bytes = boot_class();
        let from = invoke_targets(&bytes, "onFrame", ON_FRAME)
            .into_iter()
            .find(|target| target.class == "java/lang/reflect/Method" && target.name == "invoke")
            .expect("onFrame calls Method.invoke");
        // arg 1 (the Object[] array) is the top of the stack: no parking needed.
        let rule = mixin(&format!(
            "{BOOT}#onFrame{ON_FRAME}:invoke:{from}:OjbsHooks.fixArgs:mode=arg:arg=1"
        ));
        let out = rule.transform(&bytes).expect("modify arg");
        let calls = callback_calls(&out, "onFrame", ON_FRAME, "OjbsHooks", "fixArgs");
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].1, "([Ljava/lang/Object;)[Ljava/lang/Object;");
        // arg 0 (the receiver Object) sits below arg 1: arg 1 is parked in a fresh local.
        let rule = mixin(&format!(
            "{BOOT}#onFrame{ON_FRAME}:invoke:{from}:OjbsHooks.fixReceiver:mode=arg:arg=0"
        ));
        let out = rule.transform(&bytes).expect("modify lower arg");
        let calls = callback_calls(&out, "onFrame", ON_FRAME, "OjbsHooks", "fixReceiver");
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].1, "(Ljava/lang/Object;)Ljava/lang/Object;");
        let insns = instructions(&out, "onFrame", ON_FRAME);
        let position = insns
            .iter()
            .position(|insn| insn.mnemonic == "invokestatic"
                && insn.offset == calls[0].0)
            .expect("callback");
        assert!(
            insns[..position].iter().rev().take(3).any(|insn| insn.mnemonic == "astore"),
            "the upper argument was parked before the callback"
        );
        verify_body(&out, &method_ref(BOOT, "onFrame", ON_FRAME)).expect("still verifies");
    }

    #[test]
    fn modify_constant_wraps_the_pushed_value() {
        let bytes = helper_class();
        let (method, descriptor, offset) =
            first_string_constant(&bytes, BRAND).expect("the brand constant is loaded somewhere");
        let rule = mixin(&format!(
            "OjbsHelper#{method}{descriptor}:constant:\"{BRAND}\":OjbsHooks.onConstant:mode=constant"
        ));
        let out = rule.transform(&bytes).expect("modify constant");
        let calls = callback_calls(&out, &method, &descriptor, "OjbsHooks", "onConstant");
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].1, "(Ljava/lang/String;)Ljava/lang/String;");
        let insns = instructions(&out, &method, &descriptor);
        let position = insns.iter().position(|insn| insn.offset == offset).expect("ldc");
        assert_eq!(insns[position + 1].mnemonic, "invokestatic", "right after the push");
        verify_body(&out, &method_ref("OjbsHelper", &method, &descriptor))
            .expect("still verifies");
    }

    #[test]
    fn overwrite_replaces_the_whole_body() {
        let bytes = boot_class();
        let rule = mixin(&format!("{BOOT}#ready()Z:head:OjbsHooks.ready:mode=overwrite"));
        let out = rule.transform(&bytes).expect("overwrite");
        let insns = instructions(&out, "ready", "()Z");
        assert_eq!(insns.len(), 2, "body is exactly callback + return");
        assert_eq!(insns[0].mnemonic, "invokestatic");
        assert_eq!(insns[1].mnemonic, "ireturn");
        let calls = callback_calls(&out, "ready", "()Z", "OjbsHooks", "ready");
        assert_eq!(calls, vec![(0, "()Z".to_string())]);
        verify_body(&out, &method_ref(BOOT, "ready", "()Z")).expect("still verifies");
    }

    #[test]
    fn member_rule_adds_field_method_and_interface() {
        let bytes = boot_class();
        let field = MemberRule::parse(&format!("{BOOT}#field:ojbsCounter:I:static")).expect("field");
        let out = field.transform(&bytes).expect("add field");
        let class = ClassFile::parse(&out).expect("parses");
        assert!(class
            .fields
            .iter()
            .any(|existing| existing.name == "ojbsCounter" && existing.descriptor == "I"));
        assert!(matches!(
            field.transform(&out),
            Err(TransformError::MemberExists { .. })
        ));

        let method =
            MemberRule::parse(&format!("{BOOT}#method:ojbsTick()V:OjbsHooks.tick")).expect("method");
        let out = method.transform(&bytes).expect("add method");
        let class = ClassFile::parse(&out).expect("parses");
        assert!(class
            .methods
            .iter()
            .any(|existing| existing.name == "ojbsTick" && existing.descriptor == "()V"));
        verify_body(&out, &method_ref(BOOT, "ojbsTick", "()V")).expect("added body verifies");

        let interface =
            MemberRule::parse(&format!("{BOOT}#interface:java/lang/Runnable")).expect("interface");
        let out = interface.transform(&bytes).expect("add interface");
        assert!(ClassFile::parse(&out)
            .expect("parses")
            .interfaces
            .iter()
            .any(|name| normalize_class(name) == "java/lang/Runnable"));
        assert!(matches!(
            interface.transform(&out),
            Err(TransformError::MemberExists { .. })
        ));
    }

    #[test]
    fn mixin_end_to_end_inject_redirect_cancellable() {
        let bytes = boot_class();
        let from = invoke_targets(&bytes, "onFrame", ON_FRAME)
            .into_iter()
            .find(|target| target.class == "java/lang/reflect/Method" && target.name == "invoke")
            .expect("onFrame calls Method.invoke");
        let registry = build_registry(&[
            format!("mixin={BOOT}#onFrame{ON_FRAME}:head:OjbsHooks.beforeFrame"),
            format!("mixin={BOOT}#onFrame{ON_FRAME}:invoke:{from}:OjbsHooks.invoke:mode=redirect"),
            format!("mixin={BOOT}#setBeam(IIIIZ)Z:head:OjbsHooks.onBeam:cancellable=true"),
        ])
        .expect("registry");
        let transformer = Transformer::new(registry);
        let out = transformer.transform(BOOT, &bytes).expect("transformed");
        assert_eq!(
            callback_calls(&out, "onFrame", ON_FRAME, "OjbsHooks", "beforeFrame").len(),
            1
        );
        let targets = invoke_targets(&out, "onFrame", ON_FRAME);
        assert!(targets.contains(
            &MethodRef::new(
                "OjbsHooks",
                "invoke",
                "(Ljava/lang/reflect/Method;Ljava/lang/Object;[Ljava/lang/Object;)Ljava/lang/Object;"
            )
            .expect("callback")
        ));
        assert!(!targets.contains(&from));
        assert!(instructions(&out, "setBeam", "(IIIIZ)Z")
            .iter()
            .any(|insn| insn.mnemonic == "ifeq"));
        verify_body(&out, &method_ref(BOOT, "onFrame", ON_FRAME)).expect("onFrame verifies");
        verify_body(&out, &method_ref(BOOT, "setBeam", "(IIIIZ)Z")).expect("setBeam verifies");
    }

    #[test]
    fn mixin_fails_closed_on_missing_point_and_bad_shapes() {
        let bytes = boot_class();
        let missing = mixin(&format!(
            "{BOOT}#onFrame{ON_FRAME}:invoke:java/lang/String#length()I:OjbsHooks.x"
        ));
        assert!(matches!(
            missing.transform(&bytes),
            Err(TransformError::PointNotMatched { .. })
        ));

        let cancellable_return =
            mixin(&format!("{BOOT}#onFrame{ON_FRAME}:return:OjbsHooks.x:cancellable=true"));
        assert!(matches!(
            cancellable_return.transform(&bytes),
            Err(TransformError::CallbackMismatch { .. })
        ));

        let (method, descriptor, ty) = first_new(&bytes).expect("a fixture method allocates");
        let new_redirect = mixin(&format!(
            "{BOOT}#{method}{descriptor}:new:{ty}:OjbsHooks.x:mode=redirect"
        ));
        assert!(matches!(
            new_redirect.transform(&bytes),
            Err(TransformError::CallbackMismatch { .. })
        ));

        let wrong_method = mixin(&format!("{BOOT}#noSuchMethod()V:head:OjbsHooks.x"));
        assert!(matches!(
            wrong_method.transform(&bytes),
            Err(TransformError::MethodNotFound { .. })
        ));
    }

    // ------------------------------------------------------------ unit rules

    /// Minimal class-file writer for unit and mixin tests: a constant pool, methods
    /// with raw bytecode, an optional `LocalVariableTable` and nothing else (the
    /// synthetic bodies are straight-line, so no `StackMapTable` is needed).
    struct TestClass {
        entries: Vec<Vec<u8>>,
        code_name: u16,
        lvt_name: u16,
        this_class: u16,
        super_class: u16,
        methods: Vec<TestMethod>,
    }

    struct TestMethod {
        access: u16,
        name: u16,
        descriptor: u16,
        max_stack: u16,
        max_locals: u16,
        code: Vec<u8>,
        locals: Vec<TestLocal>,
        exceptions: Vec<TestException>,
    }

    /// One exception-table entry; `catch_type` 0 means "any" (the `finally` form).
    struct TestException {
        start: u16,
        end: u16,
        handler: u16,
        catch_type: u16,
    }

    /// One `LocalVariableTable` entry: half-open `[start, start + length)`.
    struct TestLocal {
        start: u16,
        length: u16,
        name: u16,
        descriptor: u16,
        index: u16,
    }

    impl TestClass {
        fn new(name: &str) -> Self {
            let mut class = Self {
                entries: Vec::new(),
                code_name: 0,
                lvt_name: 0,
                this_class: 0,
                super_class: 0,
                methods: Vec::new(),
            };
            class.this_class = class.class(name);
            class.super_class = class.class("java/lang/Object");
            class.code_name = class.utf8("Code");
            class
        }

        fn push(&mut self, entry: Vec<u8>) -> u16 {
            self.entries.push(entry);
            self.entries.len() as u16
        }

        /// Adds a `Long`/`Double` entry. Those occupy two constant-pool slots (the
        /// second is unusable), so an empty placeholder keeps later indices right.
        fn push_wide(&mut self, entry: Vec<u8>) -> u16 {
            let index = self.push(entry);
            self.entries.push(Vec::new());
            index
        }

        fn utf8(&mut self, value: &str) -> u16 {
            let encoded = encode_modified_utf8(value);
            let mut entry = vec![CP_UTF8];
            entry.extend_from_slice(&(encoded.len() as u16).to_be_bytes());
            entry.extend_from_slice(&encoded);
            self.push(entry)
        }

        fn class(&mut self, name: &str) -> u16 {
            let name = self.utf8(name);
            let mut entry = vec![7u8];
            entry.extend_from_slice(&name.to_be_bytes());
            self.push(entry)
        }

        fn method_ref(&mut self, owner: &str, name: &str, descriptor: &str) -> u16 {
            let owner = self.class(owner);
            let name = self.utf8(name);
            let descriptor = self.utf8(descriptor);
            let mut nat = vec![12u8];
            nat.extend_from_slice(&name.to_be_bytes());
            nat.extend_from_slice(&descriptor.to_be_bytes());
            let nat = self.push(nat);
            let mut reference = vec![10u8];
            reference.extend_from_slice(&owner.to_be_bytes());
            reference.extend_from_slice(&nat.to_be_bytes());
            self.push(reference)
        }

        fn field_ref(&mut self, owner: &str, name: &str, descriptor: &str) -> u16 {
            let owner = self.class(owner);
            let name = self.utf8(name);
            let descriptor = self.utf8(descriptor);
            let mut nat = vec![12u8];
            nat.extend_from_slice(&name.to_be_bytes());
            nat.extend_from_slice(&descriptor.to_be_bytes());
            let nat = self.push(nat);
            let mut reference = vec![9u8];
            reference.extend_from_slice(&owner.to_be_bytes());
            reference.extend_from_slice(&nat.to_be_bytes());
            self.push(reference)
        }

        fn interface_ref(&mut self, owner: &str, name: &str, descriptor: &str) -> u16 {
            let owner = self.class(owner);
            let name = self.utf8(name);
            let descriptor = self.utf8(descriptor);
            let mut nat = vec![12u8];
            nat.extend_from_slice(&name.to_be_bytes());
            nat.extend_from_slice(&descriptor.to_be_bytes());
            let nat = self.push(nat);
            let mut reference = vec![11u8];
            reference.extend_from_slice(&owner.to_be_bytes());
            reference.extend_from_slice(&nat.to_be_bytes());
            self.push(reference)
        }

        /// `InvokeDynamic` with bootstrap method index 0 (this writer emits no
        /// `BootstrapMethods` attribute; only the name-and-type is ever read).
        fn invoke_dynamic(&mut self, name: &str, descriptor: &str) -> u16 {
            let name = self.utf8(name);
            let descriptor = self.utf8(descriptor);
            let mut nat = vec![12u8];
            nat.extend_from_slice(&name.to_be_bytes());
            nat.extend_from_slice(&descriptor.to_be_bytes());
            let nat = self.push(nat);
            let mut reference = vec![18u8];
            reference.extend_from_slice(&0u16.to_be_bytes());
            reference.extend_from_slice(&nat.to_be_bytes());
            self.push(reference)
        }

        /// Adds a method and returns its index for [`add_local`](Self::add_local).
        fn add_method(
            &mut self,
            access: u16,
            name: &str,
            descriptor: &str,
            code: Vec<u8>,
            max_stack: u16,
            max_locals: u16,
        ) -> usize {
            let name = self.utf8(name);
            let descriptor = self.utf8(descriptor);
            self.methods.push(TestMethod {
                access,
                name,
                descriptor,
                max_stack,
                max_locals,
                code,
                locals: Vec::new(),
                exceptions: Vec::new(),
            });
            self.methods.len() - 1
        }

        /// Appends one exception-table entry to a method.
        fn add_exception(&mut self, method: usize, start: u16, end: u16, handler: u16) {
            self.methods[method].exceptions.push(TestException {
                start,
                end,
                handler,
                catch_type: 0,
            });
        }

        /// Appends one `LocalVariableTable` entry to a method.
        fn add_local(
            &mut self,
            method: usize,
            start: u16,
            length: u16,
            name: &str,
            descriptor: &str,
            index: u16,
        ) {
            let name = self.utf8(name);
            let descriptor = self.utf8(descriptor);
            if self.lvt_name == 0 {
                self.lvt_name = self.utf8("LocalVariableTable");
            }
            self.methods[method].locals.push(TestLocal {
                start,
                length,
                name,
                descriptor,
                index,
            });
        }

        fn encode(&self) -> Vec<u8> {
            let mut out = Vec::new();
            out.extend_from_slice(&[0xCA, 0xFE, 0xBA, 0xBE]);
            out.extend_from_slice(&0u16.to_be_bytes()); // minor
            out.extend_from_slice(&52u16.to_be_bytes()); // major: Java 8
            out.extend_from_slice(&((self.entries.len() + 1) as u16).to_be_bytes());
            for entry in &self.entries {
                out.extend_from_slice(entry);
            }
            out.extend_from_slice(&0x0021u16.to_be_bytes()); // public super
            out.extend_from_slice(&self.this_class.to_be_bytes());
            out.extend_from_slice(&self.super_class.to_be_bytes());
            out.extend_from_slice(&0u16.to_be_bytes()); // interfaces
            out.extend_from_slice(&0u16.to_be_bytes()); // fields
            out.extend_from_slice(&(self.methods.len() as u16).to_be_bytes());
            for method in &self.methods {
                out.extend_from_slice(&method.access.to_be_bytes());
                out.extend_from_slice(&method.name.to_be_bytes());
                out.extend_from_slice(&method.descriptor.to_be_bytes());
                out.extend_from_slice(&1u16.to_be_bytes()); // one attribute
                let mut code_attributes = Vec::new();
                let attribute_count: u16 = if method.locals.is_empty() { 0 } else { 1 };
                code_attributes.extend_from_slice(&attribute_count.to_be_bytes());
                if attribute_count == 1 {
                    code_attributes.extend_from_slice(&self.lvt_name.to_be_bytes());
                    code_attributes
                        .extend_from_slice(&(10 * method.locals.len() as u32 + 2).to_be_bytes());
                    code_attributes
                        .extend_from_slice(&(method.locals.len() as u16).to_be_bytes());
                    for local in &method.locals {
                        code_attributes.extend_from_slice(&local.start.to_be_bytes());
                        code_attributes.extend_from_slice(&local.length.to_be_bytes());
                        code_attributes.extend_from_slice(&local.name.to_be_bytes());
                        code_attributes.extend_from_slice(&local.descriptor.to_be_bytes());
                        code_attributes.extend_from_slice(&local.index.to_be_bytes());
                    }
                }
                let exception_bytes = 8 * method.exceptions.len();
                let body_len =
                    2 + 2 + 4 + method.code.len() + 2 + exception_bytes + code_attributes.len();
                out.extend_from_slice(&self.code_name.to_be_bytes());
                out.extend_from_slice(&(body_len as u32).to_be_bytes());
                out.extend_from_slice(&method.max_stack.to_be_bytes());
                out.extend_from_slice(&method.max_locals.to_be_bytes());
                out.extend_from_slice(&(method.code.len() as u32).to_be_bytes());
                out.extend_from_slice(&method.code);
                out.extend_from_slice(&(method.exceptions.len() as u16).to_be_bytes());
                for exception in &method.exceptions {
                    out.extend_from_slice(&exception.start.to_be_bytes());
                    out.extend_from_slice(&exception.end.to_be_bytes());
                    out.extend_from_slice(&exception.handler.to_be_bytes());
                    out.extend_from_slice(&exception.catch_type.to_be_bytes());
                }
                out.extend_from_slice(&code_attributes);
            }
            out.extend_from_slice(&0u16.to_be_bytes()); // class attributes
            out
        }
    }

    fn invoke(out: &mut Vec<u8>, index: u16) {
        out.push(0xB8);
        out.extend_from_slice(&index.to_be_bytes());
    }

    /// A client class that rolls with `Math.random()` and with `new Random()` (no-arg and
    /// seeded).
    fn random_class(name: &str) -> Vec<u8> {
        let mut class = TestClass::new(name);
        let math = class.method_ref("java/lang/Math", "random", "()D");
        let random = class.class("java/util/Random");
        let init = class.method_ref("java/util/Random", "<init>", "()V");
        let seeded = class.method_ref("java/util/Random", "<init>", "(J)V");

        let mut code = Vec::new();
        invoke(&mut code, math);
        code.extend_from_slice(&[0x58, 0xB1]); // pop2; return
        class.add_method(0x0009, "rollMath", "()V", code, 2, 0);

        let mut code = vec![0xBB];
        code.extend_from_slice(&random.to_be_bytes());
        code.extend_from_slice(&[0x59, 0xB7]); // dup; invokespecial
        code.extend_from_slice(&init.to_be_bytes());
        code.extend_from_slice(&[0x57, 0xB1]); // pop; return
        class.add_method(0x0009, "rollRandom", "()V", code, 2, 0);

        let mut code = vec![0xBB];
        code.extend_from_slice(&random.to_be_bytes());
        code.extend_from_slice(&[0x59, 0x09, 0xB7]); // dup; lconst_0; invokespecial
        code.extend_from_slice(&seeded.to_be_bytes());
        code.extend_from_slice(&[0x57, 0xB1]);
        class.add_method(0x0009, "rollSeeded", "()V", code, 4, 0);

        class.encode()
    }

    /// One class calling three LWJGL GL functions (one of them with arguments).
    fn gl_class() -> Vec<u8> {
        let mut class = TestClass::new("com/moonsworth/test/GlCalls");
        let push = class.method_ref("org/lwjgl/opengl/GL11", "glPushMatrix", "()V");
        let color = class.method_ref("org/lwjgl/opengl/GL11", "glColor4f", "(FFFF)V");
        let pop = class.method_ref("org/lwjgl/opengl/GL11", "glPopMatrix", "()V");
        let mut code = Vec::new();
        invoke(&mut code, push);
        code.extend_from_slice(&[0x0B, 0x0B, 0x0B, 0x0B]); // fconst_0 x4
        invoke(&mut code, color);
        invoke(&mut code, pop);
        code.push(0xB1);
        class.add_method(0x0009, "frame", "()V", code, 4, 0);
        class.encode()
    }

    /// A JsonReader with a throwing `readEscapeCharacter` and the `syntaxError` it calls.
    fn json_reader_class() -> Vec<u8> {
        let mut class = TestClass::new("com/google/gson/stream/JsonReader");
        let syntax = class.method_ref(
            "com/google/gson/stream/JsonReader",
            "syntaxError",
            "(Ljava/lang/String;)Lcom/google/gson/stream/MalformedJsonException;",
        );
        let message = {
            let utf8 = class.utf8("Invalid escape sequence");
            let mut entry = vec![CP_STRING];
            entry.extend_from_slice(&utf8.to_be_bytes());
            class.push(entry)
        };
        let mut code = vec![0x2A, 0x13]; // aload_0; ldc_w
        code.extend_from_slice(&message.to_be_bytes());
        code.push(0xB6); // invokevirtual
        code.extend_from_slice(&syntax.to_be_bytes());
        code.push(0xBF); // athrow
        class.add_method(0x0001, "readEscapeCharacter", "()C", code, 2, 1);

        let mut code = vec![0x01, 0xB0]; // aconst_null; areturn
        class.add_method(
            0x0001,
            "syntaxError",
            "(Ljava/lang/String;)Lcom/google/gson/stream/MalformedJsonException;",
            code,
            1,
            2,
        );
        class.encode()
    }

    fn unit(spec: &str) -> UnitRule {
        UnitRule::parse(spec).unwrap_or_else(|error| panic!("parse unit={spec}: {error}"))
    }

    fn call_target(insn: &Insn, pool: &ConstantPool) -> Option<MethodRef> {
        let index = invoke_operand_index(insn)?;
        let (class, name, descriptor, kind) = pool.member_ref(index)?;
        if kind == "field" {
            return None;
        }
        Some(MethodRef {
            class: class.to_string(),
            name: name.to_string(),
            descriptor: descriptor.to_string(),
        })
    }

    #[test]
    fn unit_random_rewrites_math_and_no_arg_random() {
        let bytes = random_class("net/minecraft/client/SyntheticRandom");
        let rule = unit("random");
        let out = rule.transform(&bytes).expect("random unit");

        let fast = MethodRef::new("ojbs/util/JRandom", "fastRandom", "()D").expect("ref");
        let targets = invoke_targets(&out, "rollMath", "()V");
        assert!(targets.contains(&fast), "Math.random was rewritten: {targets:?}");
        assert!(!targets.iter().any(|target| target.class == "java/lang/Math"));

        let parsed = ClassFile::parse(&out).expect("parse");
        let code = parsed
            .method("rollRandom", "()V")
            .and_then(|method| method.code.as_ref())
            .expect("code");
        let new = code
            .instructions
            .iter()
            .find(|insn| insn.opcode == 0xBB)
            .expect("new");
        assert_eq!(
            parsed.pool.class_name(operand_index(new).expect("operand")),
            Some("ojbs/util/FastRandom")
        );
        let init = code
            .instructions
            .iter()
            .find(|insn| insn.opcode == 0xB7)
            .expect("init");
        assert_eq!(
            parsed.pool.member_ref(operand_index(init).expect("operand")),
            Some(("ojbs/util/FastRandom", "<init>", "()V", "method"))
        );

        // new Random(seed) is not the no-arg triple: untouched.
        let seeded = parsed
            .method("rollSeeded", "()V")
            .and_then(|method| method.code.as_ref())
            .expect("code");
        assert!(seeded.instructions.iter().any(|insn| {
            insn.opcode == 0xBB
                && operand_index(insn)
                    .and_then(|index| parsed.pool.class_name(index))
                    == Some("java/util/Random")
        }));

        verify_body(
            &out,
            &method_ref("net/minecraft/client/SyntheticRandom", "rollRandom", "()V"),
        )
        .expect("verifies");
        assert_eq!(rule.transform(&out).expect("second pass"), out, "idempotent");
    }

    #[test]
    fn unit_filters_and_excludes() {
        let gui = random_class("net/minecraft/client/gui/Sub");
        let rule = unit("random");
        assert!(rule.matches(&ClassInfo::parse(&gui).expect("info")));
        let other = random_class("com/moonsworth/Other");
        assert!(!rule.matches(&ClassInfo::parse(&other).expect("info")));

        let excluded = unit("random:exclude=net/minecraft/client/gui/");
        assert!(!excluded.matches(&ClassInfo::parse(&gui).expect("info")));
        assert_eq!(
            excluded.transform(&gui).expect("untouched"),
            gui,
            "an excluded class is returned unchanged"
        );

        let narrow = unit("random:filter=net/minecraft/client/gui/");
        let plain = random_class("net/minecraft/client/Plain");
        assert_eq!(narrow.transform(&plain).expect("untouched"), plain);
    }

    #[test]
    fn unit_gl_guard_inserts_before_every_gl_call() {
        let bytes = gl_class();
        let rule = unit("gl-guard");
        let out = rule.transform(&bytes).expect("gl guard");
        let parsed = ClassFile::parse(&out).expect("parse");
        let code = parsed
            .method("frame", "()V")
            .and_then(|method| method.code.as_ref())
            .expect("code");
        let guard = MethodRef::new("ojbs/GlGuard", "require", "()V").expect("guard");
        let mut guarded = 0;
        for (index, insn) in code.instructions.iter().enumerate() {
            let Some(target) = call_target(insn, &parsed.pool) else {
                continue;
            };
            if !target.class.starts_with("org/lwjgl/opengl/GL") {
                continue;
            }
            assert_eq!(
                call_target(&code.instructions[index - 1], &parsed.pool),
                Some(guard.clone()),
                "the GL call at {} is guarded",
                insn.offset
            );
            guarded += 1;
        }
        assert_eq!(guarded, 3);
        verify_body(&out, &method_ref("com/moonsworth/test/GlCalls", "frame", "()V"))
            .expect("verifies");
        assert_eq!(rule.transform(&out).expect("second pass"), out, "idempotent");
    }

    #[test]
    fn unit_gson_fix_replaces_the_escape_reader() {
        let bytes = json_reader_class();
        let rule = unit("gson-fix");
        let out = rule.transform(&bytes).expect("gson fix");
        let parsed = ClassFile::parse(&out).expect("parse");
        let code = parsed
            .method("readEscapeCharacter", "()C")
            .and_then(|method| method.code.as_ref())
            .expect("code");
        let mnemonics: Vec<&str> = code.instructions.iter().map(|insn| insn.mnemonic).collect();
        assert_eq!(mnemonics, vec!["aload", "invokestatic", "ireturn"]);
        assert_eq!(
            call_target(&code.instructions[1], &parsed.pool),
            Some(
                MethodRef::new(
                    "ojbs/GsonFix",
                    "readEscapeCharacter",
                    "(Lcom/google/gson/stream/JsonReader;)C"
                )
                .expect("callback")
            )
        );
        verify_body(
            &out,
            &method_ref("com/google/gson/stream/JsonReader", "readEscapeCharacter", "()C"),
        )
        .expect("verifies");
        assert_eq!(rule.transform(&out).expect("second pass"), out, "idempotent");
    }

    #[test]
    fn unit_passes_fail_closed_and_are_bounded() {
        let rule = unit("random");
        assert!(matches!(
            rule.transform(b"not a class"),
            Err(TransformError::MalformedClass { .. })
        ));
        let insns: Vec<Insn> = (0..=MAX_INSN_SCAN as u32)
            .map(|offset| Insn {
                offset,
                opcode: 0x00,
                mnemonic: "nop",
                operand: Operand::None,
            })
            .collect();
        assert!(matches!(
            check_scan_bound(&insns, "bounded"),
            Err(TransformError::RuleFailed { .. })
        ));
        assert!(check_scan_bound(&insns[..MAX_INSN_SCAN], "bounded").is_ok());
    }

    #[test]
    fn unit_specs_parse_and_reject_garbage() {
        for spec in [
            "unit=random",
            "unit=random:filter=net/minecraft/client/:exclude=net/minecraft/client/gui/",
            "unit=random:callback=test/JRandom#fastRandom()D:impl=test/FastRandom",
            "unit=gl-guard:guard=test/GlGuard#require()V",
            "unit=gson-fix:callback=test/GsonFix#fix(Lcom/google/gson/stream/JsonReader;)C",
        ] {
            assert_eq!(
                build_registry(&[spec.to_string()]).expect("registry").len(),
                1,
                "{spec}"
            );
        }
        for spec in [
            "unit=nope",
            "unit=random:unknown=1",
            "unit=random:guard=test/G#x()V",
            "unit=gl-guard:callback=test/G#x()V",
            "unit=random:callback=test/JRandom#fastRandom()I",
            "unit=random:impl=",
        ] {
            assert!(
                build_registry(&[spec.to_string()]).is_err(),
                "{spec} should be rejected"
            );
        }
    }

    // ------------------------------------------------------------ rule arming

    #[test]
    fn embedded_rules_parse_and_arm() {
        let lines = parse_rules_text(EMBEDDED_LUNAR_RULES);
        assert!(!lines.is_empty());
        for line in &lines {
            assert!(
                parse_rule_spec(&line.spec).is_ok(),
                "line {:?}: {}",
                line.line,
                line.spec
            );
        }
        let (registry, report) = arm_rules(&lines);
        // 60 mixin rules arm; the 16 interface merges are skipped because the helper
        // does not define the bridge interfaces yet.
        assert_eq!(registry.len(), 60);
        assert_eq!(report.armed_count(), 60);
        assert_eq!(report.skipped_count(), 16);
        assert_eq!(report.classes(), 17);
        assert_eq!(report.per_class["ave"].armed, 11);
        assert_eq!(report.per_class["ave"].skipped, 1);
        assert_eq!(report.max_rules, MAX_RULES);
        assert_eq!(report.max_transforms_per_class, MAX_TRANSFORMS_PER_CLASS);
        assert!(report
            .skipped
            .iter()
            .all(|skipped| skipped.spec.starts_with("member=")
                && skipped.reason.contains("interface")));
        let summary = report.summary_lines();
        assert!(
            summary[0].starts_with("rules: armed=60 skipped=16 classes=17"),
            "{}",
            summary[0]
        );
        assert!(summary.iter().any(|line| line == "rules class=ave armed=11 skipped=1"));
    }

    #[test]
    fn embedded_rules_callbacks_exist_in_the_helper() {
        let callbacks = helper_callback_names();
        assert!(callbacks.contains("onFrame"));
        assert!(!callbacks.contains("MAX_CACHED_TEXT"), "fields are not callbacks");
        let mut checked = 0;
        for line in parse_rules_text(EMBEDDED_LUNAR_RULES) {
            let parsed = parse_rule_spec(&line.spec).expect("parses");
            if let Some((class, name)) = &parsed.callback {
                assert_eq!(class, "ojbs/Hooks", "line {:?}", line.line);
                assert!(callbacks.contains(name), "missing callback {name}");
                checked += 1;
            }
        }
        assert_eq!(checked, 60);
    }

    #[test]
    fn missing_callback_is_skipped_not_fatal() {
        let lines = vec![
            RuleLine::new(Some(1), "mixin=ave#av()V:head:ojbs.Hooks.onFrame:this=true"),
            RuleLine::new(Some(2), "mixin=ave#av()V:head:ojbs.Hooks.notARealHook:this=true"),
        ];
        let (registry, report) = arm_rules(&lines);
        assert_eq!(registry.len(), 1);
        assert_eq!(report.armed_count(), 1);
        assert_eq!(report.skipped_count(), 1);
        assert_eq!(report.skipped[0].line, Some(2));
        assert!(report.skipped[0].reason.contains("notARealHook"));
        assert!(report.summary_lines().iter().any(|line| line.contains("line=2")));
    }

    #[test]
    fn malformed_rule_line_is_skipped_not_fatal() {
        let lines = vec![
            RuleLine::new(Some(7), "mixin=ave#av()V:nope:ojbs.Hooks.onFrame"),
            RuleLine::new(Some(8), "not-a-rule"),
        ];
        let (registry, report) = arm_rules(&lines);
        assert!(registry.is_empty());
        assert_eq!(report.skipped_count(), 2);
        assert!(report.skipped[0].reason.starts_with("malformed:"));
        assert!(report.skipped[1].reason.contains("unknown transform rule"));
    }

    #[test]
    fn rules_text_skips_comments_and_blanks() {
        let lines = parse_rules_text(
            "# comment\n\nmixin=ave#av()V:head:ojbs.Hooks.onFrame\n   \nmember=ave#interface:ojbs/MinecraftBridge\n",
        );
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].line, Some(3));
        assert_eq!(lines[0].spec, "mixin=ave#av()V:head:ojbs.Hooks.onFrame");
        assert_eq!(lines[1].line, Some(5));
    }

    #[test]
    fn duplicate_rule_is_skipped() {
        let spec = "mixin=ave#av()V:head:ojbs.Hooks.onFrame:this=true";
        let (registry, report) = arm_rules(&[
            RuleLine::new(Some(1), spec),
            RuleLine::new(Some(2), spec),
        ]);
        assert_eq!(registry.len(), 1);
        assert_eq!(report.skipped_count(), 1);
        assert!(report.skipped[0].reason.contains("duplicate"));
    }

    #[test]
    fn helper_and_external_interfaces() {
        let (registry, report) = arm_rules(&[
            RuleLine::new(Some(1), "member=ave#interface:java/lang/Runnable"),
            RuleLine::new(Some(2), "member=ave#interface:ojbs/MinecraftBridge"),
        ]);
        assert_eq!(registry.len(), 1);
        assert_eq!(report.armed_count(), 1);
        assert_eq!(report.skipped_count(), 1);
        assert!(report.skipped[0].reason.contains("ojbs/MinecraftBridge"));
    }

    #[test]
    fn name_prefilter_is_exact_for_mixin_rules() {
        let registry =
            build_registry(&["mixin=ave#av()V:head:OjbsHooks.onFrame".to_string()]).expect("registry");
        let rule = &registry.rules()[0];
        assert!(rule.may_match_name("ave"));
        assert!(!rule.may_match_name("bfk"));
        assert!(!rule.may_match_name("java/lang/String"));
    }
}
