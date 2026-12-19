//! Offline mixin dry-run harness.
//!
//! Loads the classes of a jar (or a class directory), arms the rule file, evaluates every
//! rule against an in-memory copy of its target class, and reports one status per rule
//! line with a one-line reason and a summary table. Nothing is written back to the jar or
//! directory; every transform sees only a fresh copy of the original class bytes.
//!
//! The transformer already runs its structural verifier (`verify_body`) on every patched
//! method. The independent JVM verifier from the crash book (`ristretto_classfile`) is not
//! a dependency of this crate, so that pass is skipped and named in the report.

use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use ojbs_decomp::classfile::ClassFile;
use ojbs_decomp::zip::ZipArchive;

use crate::transformer::{
    arm_rules, parse_rules_text, MemberRule, MixinRule, RuleLine, TransformError, TransformRule,
    Transformer, MAX_CLASS_BYTES,
};

/// Note attached to every report: the transformer's structural verifier ran, the
/// independent JVM verifier was not available in this build.
pub const VERIFICATION_NOTE: &str = "bytecode verification: transformer structural verify_body ran; JVM verifier (ristretto_classfile) is not a dependency - skipped";

/// Outcome of one rule line in a dry run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DryRunStatus {
    Ok,
    PointNotMatched,
    CallbackMismatch,
    LocalRangeSplit,
    StackShapeInvalid,
    ClassMissing,
    MethodMissing,
    /// Fallback for malformed, duplicate, over-cap or otherwise rejected rules.
    RuleRejected,
}

impl DryRunStatus {
    /// Every status in summary-table order.
    pub const ALL: [DryRunStatus; 8] = [
        DryRunStatus::Ok,
        DryRunStatus::PointNotMatched,
        DryRunStatus::CallbackMismatch,
        DryRunStatus::LocalRangeSplit,
        DryRunStatus::StackShapeInvalid,
        DryRunStatus::ClassMissing,
        DryRunStatus::MethodMissing,
        DryRunStatus::RuleRejected,
    ];

    /// Stable report label, e.g. `POINT-NOT-MATCHED`.
    pub const fn kind(self) -> &'static str {
        match self {
            DryRunStatus::Ok => "OK",
            DryRunStatus::PointNotMatched => "POINT-NOT-MATCHED",
            DryRunStatus::CallbackMismatch => "CALLBACK-MISMATCH",
            DryRunStatus::LocalRangeSplit => "LOCAL-RANGE-SPLIT",
            DryRunStatus::StackShapeInvalid => "STACK-SHAPE-INVALID",
            DryRunStatus::ClassMissing => "CLASS-MISSING",
            DryRunStatus::MethodMissing => "METHOD-MISSING",
            DryRunStatus::RuleRejected => "RULE-REJECTED",
        }
    }

    pub fn is_ok(self) -> bool {
        self == DryRunStatus::Ok
    }
}

impl fmt::Display for DryRunStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.kind())
    }
}

/// One rule line and what the dry run found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DryRunRuleResult {
    /// 1-based line in the rules text (`None` only for synthetic entries).
    pub line: Option<usize>,
    /// Rule text without its trailing newline.
    pub spec: String,
    pub status: DryRunStatus,
    /// Single-line explanation (one-line by construction).
    pub reason: String,
}

impl DryRunRuleResult {
    pub fn ok(&self) -> bool {
        self.status.is_ok()
    }

    pub fn is_ok(&self) -> bool {
        self.ok()
    }

    pub fn render(&self) -> String {
        let line = self
            .line
            .map(|n| n.to_string())
            .unwrap_or_else(|| "-".to_string());
        format!(
            "line {}: {} {} | {}",
            line,
            self.status.kind(),
            self.spec,
            self.reason
        )
    }
}

/// Complete result of a dry run over one artifact and one rules text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DryRunReport {
    pub jar: PathBuf,
    pub total: usize,
    pub ok: usize,
    pub failed: usize,
    pub results: Vec<DryRunRuleResult>,
    pub counts: BTreeMap<DryRunStatus, usize>,
    pub classes_loaded: usize,
    pub class_load_errors: Vec<String>,
    /// Set when the jar/directory itself could not be opened.
    pub fatal_error: Option<String>,
    pub verification_note: String,
}

impl DryRunReport {
    /// True when the artifact loaded and every rule ended `OK`.
    pub fn passed(&self) -> bool {
        self.fatal_error.is_none() && self.failed == 0
    }

    /// Process exit code: `0` clean, `1` if any rule failed or the artifact failed to load.
    pub fn exit_code(&self) -> i32 {
        if self.passed() {
            0
        } else {
            1
        }
    }

    pub fn has_failures(&self) -> bool {
        !self.passed()
    }

    pub fn summary(&self) -> String {
        self.summary_table()
    }

    pub fn ok_count(&self) -> usize {
        self.ok
    }

    pub fn failed_count(&self) -> usize {
        self.failed
    }

    pub fn total_count(&self) -> usize {
        self.total
    }

    pub fn count(&self, status: DryRunStatus) -> usize {
        self.counts.get(&status).copied().unwrap_or(0)
    }

    pub fn failures(&self) -> Vec<&DryRunRuleResult> {
        self.results.iter().filter(|result| !result.ok()).collect()
    }

    /// Summary counts table, one row per status.
    pub fn summary_table(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!(
            "summary: total={} ok={} failed={}\n",
            self.total, self.ok, self.failed
        ));
        out.push_str(&format!("{:<20} {}\n", "status", "count"));
        for status in DryRunStatus::ALL {
            out.push_str(&format!(
                "{:<20} {}\n",
                status.kind(),
                self.count(status)
            ));
        }
        out
    }

    /// Per-rule lines followed by the summary table.
    pub fn render(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!(
            "dry-run jar={} classes={}\n",
            self.jar.display(),
            self.classes_loaded
        ));
        out.push_str(&self.verification_note);
        out.push('\n');
        if let Some(error) = &self.fatal_error {
            out.push_str(&format!("fatal: {error}\n"));
        }
        for error in &self.class_load_errors {
            out.push_str(&format!("class-load-error: {error}\n"));
        }
        for result in &self.results {
            out.push_str(&result.render());
            out.push('\n');
        }
        out.push_str(&self.summary_table());
        out
    }
}

/// Evaluate every rule line in `rules` against the classes in `jar` (a `.jar` file or a
/// directory of `.class` files). Never writes to the artifact.
pub fn dryrun_rules(jar: &Path, rules: &str) -> DryRunReport {
    let lines = parse_rules_text(rules);
    let total = lines.len();
    let mut counts: BTreeMap<DryRunStatus, usize> = DryRunStatus::ALL
        .into_iter()
        .map(|status| (status, 0usize))
        .collect();

    let loaded = match load_classes(jar) {
        Ok(loaded) => loaded,
        Err(error) => {
            let reason = one_line(&error);
            let results: Vec<DryRunRuleResult> = lines
                .iter()
                .map(|entry| DryRunRuleResult {
                    line: entry.line,
                    spec: entry.spec.clone(),
                    status: DryRunStatus::RuleRejected,
                    reason: reason.clone(),
                })
                .collect();
            if total > 0 {
                counts.insert(DryRunStatus::RuleRejected, total);
            }
            return DryRunReport {
                jar: jar.to_path_buf(),
                total,
                ok: 0,
                failed: total,
                results,
                counts,
                classes_loaded: 0,
                class_load_errors: Vec::new(),
                fatal_error: Some(error),
                verification_note: VERIFICATION_NOTE.to_string(),
            };
        }
    };

    let skipped = skipped_by_line(&lines);
    let mut results = Vec::with_capacity(total);
    for entry in &lines {
        let target = parse_target(&entry.spec);
        let result = evaluate_line(entry, &target, &loaded, &skipped, jar);
        *counts.entry(result.status).or_insert(0) += 1;
        results.push(result);
    }

    let ok = results.iter().filter(|result| result.ok()).count();
    let failed = results.len() - ok;
    DryRunReport {
        jar: jar.to_path_buf(),
        total,
        ok,
        failed,
        results,
        counts,
        classes_loaded: loaded.classes.len(),
        class_load_errors: loaded.errors,
        fatal_error: None,
        verification_note: VERIFICATION_NOTE.to_string(),
    }
}

// ---------------------------------------------------------------- artifact loading

struct LoadedClasses {
    classes: BTreeMap<String, Vec<u8>>,
    errors: Vec<String>,
}

fn load_classes(path: &Path) -> Result<LoadedClasses, String> {
    let metadata =
        fs::metadata(path).map_err(|error| format!("cannot open {}: {error}", path.display()))?;
    if metadata.is_dir() {
        let mut loaded = LoadedClasses {
            classes: BTreeMap::new(),
            errors: Vec::new(),
        };
        load_directory(path, &mut loaded);
        Ok(loaded)
    } else {
        load_jar(path)
    }
}

fn load_jar(path: &Path) -> Result<LoadedClasses, String> {
    let mut archive = ZipArchive::open(path)
        .map_err(|error| format!("cannot open jar {}: {error}", path.display()))?;
    let entries: Vec<(usize, String)> = archive
        .entries()
        .iter()
        .enumerate()
        .filter_map(|(index, entry)| {
            if !entry.is_class() || entry.class_name().is_none() {
                return None;
            }
            let name = entry
                .name
                .trim_end_matches(".class")
                .replace('\\', "/");
            Some((index, name))
        })
        .collect();

    let mut classes = BTreeMap::new();
    let mut errors = Vec::new();
    for (index, name) in entries {
        match archive.read_index(index) {
            Ok(bytes) => {
                if bytes.len() > MAX_CLASS_BYTES {
                    errors.push(format!(
                        "{name}.class: {} bytes exceeds limit {MAX_CLASS_BYTES}",
                        bytes.len()
                    ));
                    continue;
                }
                classes.entry(name).or_insert(bytes);
            }
            Err(error) => errors.push(format!("{name}.class: {error}")),
        }
    }
    Ok(LoadedClasses { classes, errors })
}

fn load_directory(root: &Path, loaded: &mut LoadedClasses) {
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let read = match fs::read_dir(&dir) {
            Ok(read) => read,
            Err(error) => {
                loaded
                    .errors
                    .push(format!("{}: {error}", dir.display()));
                continue;
            }
        };
        let mut children: Vec<PathBuf> = read
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .collect();
        children.sort();
        for child in children {
            if child.is_dir() {
                stack.push(child);
                continue;
            }
            if child.extension().and_then(|ext| ext.to_str()) != Some("class") {
                continue;
            }
            let relative = match child.strip_prefix(root) {
                Ok(relative) => relative,
                Err(_) => continue,
            };
            let name = relative
                .to_string_lossy()
                .replace('\\', "/")
                .trim_end_matches(".class")
                .to_string();
            if name == "module-info" || name.ends_with("/module-info") {
                continue;
            }
            match fs::read(&child) {
                Ok(bytes) => {
                    if bytes.len() > MAX_CLASS_BYTES {
                        loaded.errors.push(format!(
                            "{name}.class: {} bytes exceeds limit {MAX_CLASS_BYTES}",
                            bytes.len()
                        ));
                        continue;
                    }
                    loaded.classes.entry(name).or_insert(bytes);
                }
                Err(error) => loaded.errors.push(format!("{name}.class: {error}")),
            }
        }
    }
}

// ---------------------------------------------------------------- rule evaluation

fn skipped_by_line(lines: &[RuleLine]) -> HashMap<usize, String> {
    let (_registry, report) = arm_rules(lines);
    let mut skipped = HashMap::new();
    for entry in report.skipped {
        if let Some(line) = entry.line {
            skipped.insert(line, entry.reason);
        }
    }
    skipped
}

fn evaluate_line(
    entry: &RuleLine,
    target: &TargetSpec,
    loaded: &LoadedClasses,
    skipped: &HashMap<usize, String>,
    jar: &Path,
) -> DryRunRuleResult {
    let line = entry.line;
    let spec = entry.spec.clone();

    if let Some(line_number) = line {
        if let Some(reason) = skipped.get(&line_number) {
            let (status, reason) = classify_reason(reason);
            return DryRunRuleResult {
                line,
                spec,
                status,
                reason,
            };
        }
    }

    if let Some(target_class) = &target.class {
        let Some(bytes) = loaded.classes.get(target_class) else {
            return DryRunRuleResult {
                line,
                spec,
                status: DryRunStatus::ClassMissing,
                reason: format!("class {target_class} not found in {}", jar.display()),
            };
        };
        if let Some((method_name, method_desc)) = &target.method {
            match check_method(bytes, method_name, method_desc) {
                MethodCheck::Present => {}
                MethodCheck::Missing => {
                    return DryRunRuleResult {
                        line,
                        spec,
                        status: DryRunStatus::MethodMissing,
                        reason: format!(
                            "method {method_name}{method_desc} not found (or has no Code attribute)"
                        ),
                    };
                }
                MethodCheck::Malformed(reason) => {
                    return DryRunRuleResult {
                        line,
                        spec,
                        status: DryRunStatus::StackShapeInvalid,
                        reason: one_line(&format!("target class does not parse: {reason}")),
                    };
                }
            }
        }
        evaluate_targeted(&spec, target_class, bytes, line)
    } else {
        evaluate_global(&spec, loaded, line)
    }
}

fn evaluate_targeted(
    spec: &str,
    target_class: &str,
    bytes: &[u8],
    line: Option<usize>,
) -> DryRunRuleResult {
    if let Some(rest) = spec.strip_prefix("mixin=") {
        return match MixinRule::parse(rest) {
            Ok(rule) => run_direct(&rule, bytes, line, spec),
            Err(error) => error_result(&error, line, spec),
        };
    }
    if let Some(rest) = spec.strip_prefix("member=") {
        return match MemberRule::parse(rest) {
            Ok(rule) => run_direct(&rule, bytes, line, spec),
            Err(error) => error_result(&error, line, spec),
        };
    }
    run_transformer_on_target(spec, target_class, bytes, line)
}

fn run_direct(
    rule: &dyn TransformRule,
    bytes: &[u8],
    line: Option<usize>,
    spec: &str,
) -> DryRunRuleResult {
    // Dry run: the transform sees a fresh in-memory copy, never the stored bytes.
    let copy = bytes.to_vec();
    match rule.transform(&copy) {
        Ok(out) => {
            if out == copy {
                DryRunRuleResult {
                    line,
                    spec: spec.to_string(),
                    status: DryRunStatus::PointNotMatched,
                    reason: "rule matched no change in the target class".to_string(),
                }
            } else {
                DryRunRuleResult {
                    line,
                    spec: spec.to_string(),
                    status: DryRunStatus::Ok,
                    reason: format!("applied ({} -> {} bytes)", copy.len(), out.len()),
                }
            }
        }
        Err(error) => error_result(&error, line, spec),
    }
}

fn run_transformer_on_target(
    spec: &str,
    target_class: &str,
    bytes: &[u8],
    line: Option<usize>,
) -> DryRunRuleResult {
    let rules = [RuleLine::new(line, spec)];
    let (registry, report) = arm_rules(&rules);
    if let Some(skip) = report.skipped.first() {
        let (status, reason) = classify_reason(&skip.reason);
        return DryRunRuleResult {
            line,
            spec: spec.to_string(),
            status,
            reason,
        };
    }
    let transformer = Transformer::new(registry);
    match transformer.transform_checked(target_class, bytes) {
        Ok(Some(out)) => DryRunRuleResult {
            line,
            spec: spec.to_string(),
            status: DryRunStatus::Ok,
            reason: format!("applied ({} -> {} bytes)", bytes.len(), out.len()),
        },
        Ok(None) => {
            if spec.trim() == "noop" {
                DryRunRuleResult {
                    line,
                    spec: spec.to_string(),
                    status: DryRunStatus::Ok,
                    reason: "identity rule".to_string(),
                }
            } else {
                DryRunRuleResult {
                    line,
                    spec: spec.to_string(),
                    status: DryRunStatus::PointNotMatched,
                    reason: "rule matched no transform site in the target class".to_string(),
                }
            }
        }
        Err(error) => error_result(&error, line, spec),
    }
}

fn evaluate_global(spec: &str, loaded: &LoadedClasses, line: Option<usize>) -> DryRunRuleResult {
    let rules = [RuleLine::new(line, spec)];
    let (registry, report) = arm_rules(&rules);
    if let Some(skip) = report.skipped.first() {
        let (status, reason) = classify_reason(&skip.reason);
        return DryRunRuleResult {
            line,
            spec: spec.to_string(),
            status,
            reason,
        };
    }
    let transformer = Transformer::new(registry);
    let mut changed = 0usize;
    for (name, bytes) in &loaded.classes {
        match transformer.transform_checked(name, bytes) {
            Ok(Some(_)) => changed += 1,
            Ok(None) => {}
            Err(error) => return error_result(&error, line, spec),
        }
    }
    if changed > 0 || spec.trim() == "noop" {
        DryRunRuleResult {
            line,
            spec: spec.to_string(),
            status: DryRunStatus::Ok,
            reason: format!("applied to {changed} class(es)"),
        }
    } else {
        DryRunRuleResult {
            line,
            spec: spec.to_string(),
            status: DryRunStatus::PointNotMatched,
            reason: "rule matched no class".to_string(),
        }
    }
}

fn error_result(error: &TransformError, line: Option<usize>, spec: &str) -> DryRunRuleResult {
    let (status, reason) = classify_transform_error(error);
    DryRunRuleResult {
        line,
        spec: spec.to_string(),
        status,
        reason: one_line(&reason),
    }
}

fn classify_transform_error(error: &TransformError) -> (DryRunStatus, String) {
    match error {
        TransformError::MethodNotFound { method } => (
            DryRunStatus::MethodMissing,
            format!("method {method} not found (or has no Code attribute)"),
        ),
        TransformError::PointNotMatched { .. } => {
            (DryRunStatus::PointNotMatched, error.to_string())
        }
        TransformError::CallbackMismatch { .. } => {
            (DryRunStatus::CallbackMismatch, error.to_string())
        }
        TransformError::PatchRejected { reason } => classify_reason(reason),
        TransformError::VerifyFailed { reason } => {
            (DryRunStatus::StackShapeInvalid, reason.clone())
        }
        TransformError::RuleFailed { reason, .. } => classify_reason(reason),
        other => (DryRunStatus::RuleRejected, other.to_string()),
    }
}

fn classify_reason(reason: &str) -> (DryRunStatus, String) {
    let lower = reason.to_ascii_lowercase();
    let status = if lower.contains("local variable range")
        || lower.contains("local range")
        || lower.contains("local variable length")
        || lower.contains("local variable offset")
    {
        DryRunStatus::LocalRangeSplit
    } else if lower.contains("stack shape")
        || lower.contains("stack underflow")
        || lower.contains("stack depth")
        || lower.contains("max_stack")
        || lower.contains("max_locals")
        || lower.contains("stack map")
        || lower.contains("stackmap")
        || lower.contains("descriptor mismatch")
        || lower.contains("verify")
        || lower.contains("verification")
        || lower.contains("cannot analyze bytecode")
        || lower.contains("jsr/ret")
    {
        DryRunStatus::StackShapeInvalid
    } else if lower.contains("callback")
        || lower.contains("hooks.java")
        || lower.contains("helper sources")
        || lower.contains("not declared")
    {
        DryRunStatus::CallbackMismatch
    } else if lower.contains("method")
        && (lower.contains("not found") || lower.contains("no code"))
    {
        DryRunStatus::MethodMissing
    } else if lower.contains("matched no")
        || (lower.contains("no ") && lower.contains(" point"))
    {
        DryRunStatus::PointNotMatched
    } else {
        DryRunStatus::RuleRejected
    };
    (status, one_line(reason))
}

fn one_line(reason: &str) -> String {
    let mut out = String::with_capacity(reason.len());
    let mut last_space = false;
    for ch in reason.chars() {
        if ch.is_whitespace() {
            if !last_space && !out.is_empty() {
                out.push(' ');
                last_space = true;
            }
        } else {
            out.push(ch);
            last_space = false;
        }
    }
    out.trim().to_string()
}

// ---------------------------------------------------------------- target extraction

#[derive(Debug, Default, Clone)]
struct TargetSpec {
    class: Option<String>,
    method: Option<(String, String)>,
}

fn parse_target(spec: &str) -> TargetSpec {
    let spec = spec.trim();
    if let Some(rest) = spec.strip_prefix("mixin=") {
        let segments: Vec<&str> = rest.split(':').collect();
        let first = segments.first().copied().unwrap_or("").trim();
        if let Some((class, method_sig)) = first.split_once('#') {
            return TargetSpec {
                class: Some(normalize_class(class)),
                method: split_method_sig(method_sig),
            };
        }
        if segments.len() >= 3 && segments[2].trim_start().starts_with('(') {
            return TargetSpec {
                class: Some(normalize_class(first)),
                method: Some((
                    segments[1].trim().to_string(),
                    segments[2].trim().to_string(),
                )),
            };
        }
        if first.is_empty() {
            return TargetSpec::default();
        }
        return TargetSpec {
            class: Some(normalize_class(first)),
            method: None,
        };
    }
    if let Some(rest) = spec.strip_prefix("member=") {
        let class = rest
            .split_once('#')
            .map(|(class, _)| normalize_class(class))
            .filter(|class| !class.is_empty());
        return TargetSpec {
            class,
            method: None,
        };
    }
    if let Some(rest) = spec
        .strip_prefix("redirect=")
        .or_else(|| spec.strip_prefix("redirect:"))
    {
        let from = rest.split_once('=').map(|(from, _)| from).unwrap_or(rest);
        let class = from
            .split_once('#')
            .map(|(class, _)| normalize_class(class))
            .filter(|class| !class.is_empty());
        return TargetSpec {
            class,
            method: None,
        };
    }
    TargetSpec::default()
}

fn split_method_sig(signature: &str) -> Option<(String, String)> {
    let signature = signature.trim();
    let open = signature.find('(')?;
    let name = signature[..open].trim();
    let descriptor = signature[open..].trim();
    if name.is_empty() || descriptor.is_empty() {
        return None;
    }
    Some((name.to_string(), descriptor.to_string()))
}

fn normalize_class(name: &str) -> String {
    name.trim().replace('.', "/")
}

// ---------------------------------------------------------------- method pre-check

enum MethodCheck {
    Present,
    Missing,
    Malformed(String),
}

fn check_method(bytes: &[u8], name: &str, descriptor: &str) -> MethodCheck {
    let class = match ClassFile::parse(bytes) {
        Ok(class) => class,
        Err(error) => return MethodCheck::Malformed(error.to_string()),
    };
    if class
        .methods
        .iter()
        .any(|method| method.name == name && method.descriptor == descriptor && method.code.is_some())
    {
        MethodCheck::Present
    } else {
        MethodCheck::Missing
    }
}

// ---------------------------------------------------------------- tests

#[cfg(test)]
mod tests {
    use super::*;
    use ojbs_decomp::zip::ZipWriter;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

    fn push_utf8(entries: &mut Vec<Vec<u8>>, value: &str) -> u16 {
        let index = entries.len() as u16;
        let bytes = value.as_bytes();
        let mut entry = vec![1u8];
        entry.extend_from_slice(&(bytes.len() as u16).to_be_bytes());
        entry.extend_from_slice(bytes);
        entries.push(entry);
        index
    }

    fn push_class(entries: &mut Vec<Vec<u8>>, name_index: u16) -> u16 {
        let index = entries.len() as u16;
        let mut entry = vec![7u8];
        entry.extend_from_slice(&name_index.to_be_bytes());
        entries.push(entry);
        index
    }

    struct MethodSpec {
        access: u16,
        name_index: u16,
        desc_index: u16,
        max_stack: u16,
        max_locals: u16,
        code: Vec<u8>,
        locals: Vec<(u16, u16, u16, u16, u16)>,
    }

    struct ClassBuilder {
        entries: Vec<Vec<u8>>,
        this_class: u16,
        super_class: u16,
        code_name: u16,
        lvt_name: Option<u16>,
        methods: Vec<MethodSpec>,
    }

    impl ClassBuilder {
        fn new(name: &str) -> Self {
            let mut entries = vec![Vec::new()];
            let this_utf8 = push_utf8(&mut entries, name);
            let this_class = push_class(&mut entries, this_utf8);
            let super_utf8 = push_utf8(&mut entries, "java/lang/Object");
            let super_class = push_class(&mut entries, super_utf8);
            let code_name = push_utf8(&mut entries, "Code");
            Self {
                entries,
                this_class,
                super_class,
                code_name,
                lvt_name: None,
                methods: Vec::new(),
            }
        }

        fn utf8(&mut self, value: &str) -> u16 {
            push_utf8(&mut self.entries, value)
        }

        fn add_method(
            &mut self,
            access: u16,
            name: &str,
            descriptor: &str,
            code: Vec<u8>,
            max_stack: u16,
            max_locals: u16,
        ) -> usize {
            let name_index = self.utf8(name);
            let desc_index = self.utf8(descriptor);
            self.methods.push(MethodSpec {
                access,
                name_index,
                desc_index,
                max_stack,
                max_locals,
                code,
                locals: Vec::new(),
            });
            self.methods.len() - 1
        }

        fn add_local(
            &mut self,
            method: usize,
            start: u16,
            length: u16,
            name: &str,
            descriptor: &str,
            slot: u16,
        ) {
            if self.lvt_name.is_none() {
                self.lvt_name = Some(self.utf8("LocalVariableTable"));
            }
            let name_index = self.utf8(name);
            let desc_index = self.utf8(descriptor);
            self.methods[method]
                .locals
                .push((start, length, name_index, desc_index, slot));
        }

        fn encode(&self) -> Vec<u8> {
            let mut out = Vec::new();
            out.extend_from_slice(&0xCAFE_BABEu32.to_be_bytes());
            out.extend_from_slice(&0u16.to_be_bytes());
            out.extend_from_slice(&52u16.to_be_bytes());
            out.extend_from_slice(&(self.entries.len() as u16).to_be_bytes());
            for entry in &self.entries[1..] {
                out.extend_from_slice(entry);
            }
            out.extend_from_slice(&0x0021u16.to_be_bytes());
            out.extend_from_slice(&self.this_class.to_be_bytes());
            out.extend_from_slice(&self.super_class.to_be_bytes());
            out.extend_from_slice(&0u16.to_be_bytes());
            out.extend_from_slice(&0u16.to_be_bytes());
            out.extend_from_slice(&(self.methods.len() as u16).to_be_bytes());
            for method in &self.methods {
                out.extend_from_slice(&method.access.to_be_bytes());
                out.extend_from_slice(&method.name_index.to_be_bytes());
                out.extend_from_slice(&method.desc_index.to_be_bytes());
                out.extend_from_slice(&1u16.to_be_bytes());
                let mut body = Vec::new();
                body.extend_from_slice(&method.max_stack.to_be_bytes());
                body.extend_from_slice(&method.max_locals.to_be_bytes());
                body.extend_from_slice(&(method.code.len() as u32).to_be_bytes());
                body.extend_from_slice(&method.code);
                body.extend_from_slice(&0u16.to_be_bytes());
                if method.locals.is_empty() {
                    body.extend_from_slice(&0u16.to_be_bytes());
                } else {
                    body.extend_from_slice(&1u16.to_be_bytes());
                    body.extend_from_slice(&self.lvt_name.unwrap().to_be_bytes());
                    let mut lvt = Vec::new();
                    lvt.extend_from_slice(&(method.locals.len() as u16).to_be_bytes());
                    for &(start, length, name_index, desc_index, slot) in &method.locals {
                        lvt.extend_from_slice(&start.to_be_bytes());
                        lvt.extend_from_slice(&length.to_be_bytes());
                        lvt.extend_from_slice(&name_index.to_be_bytes());
                        lvt.extend_from_slice(&desc_index.to_be_bytes());
                        lvt.extend_from_slice(&slot.to_be_bytes());
                    }
                    body.extend_from_slice(&(lvt.len() as u32).to_be_bytes());
                    body.extend_from_slice(&lvt);
                }
                out.extend_from_slice(&self.code_name.to_be_bytes());
                out.extend_from_slice(&(body.len() as u32).to_be_bytes());
                out.extend_from_slice(&body);
            }
            out.extend_from_slice(&0u16.to_be_bytes());
            out
        }
    }

    fn temp_path(extension: &str) -> PathBuf {
        let mut path = std::env::temp_dir();
        let counter = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        path.push(format!(
            "ojbs-dryrun-{}-{}.{}",
            std::process::id(),
            counter,
            extension
        ));
        path
    }

    fn run_jar(classes: &[(&str, Vec<u8>)], rules: &str) -> DryRunReport {
        let jar = temp_path("jar");
        let mut writer = ZipWriter::new();
        for (name, bytes) in classes {
            writer
                .add(&format!("{name}.class"), bytes)
                .expect("add class to jar");
        }
        fs::write(&jar, writer.finish().expect("encode jar")).expect("write temp jar");
        let report = dryrun_rules(&jar, rules);
        let _ = fs::remove_file(&jar);
        report
    }

    fn instance_void_class(name: &str) -> Vec<u8> {
        let mut class = ClassBuilder::new(name);
        class.add_method(0x0001, "a", "()V", vec![0xB1], 0, 1);
        class.encode()
    }

    fn static_void_class(name: &str) -> Vec<u8> {
        let mut class = ClassBuilder::new(name);
        class.add_method(0x0009, "a", "()V", vec![0xB1], 0, 0);
        class.encode()
    }

    fn broken_local_range_class() -> Vec<u8> {
        let mut class = ClassBuilder::new("broken");
        let method = class.add_method(0x0001, "a", "()Z", vec![0x04, 0xAC], 1, 1);
        class.add_local(method, 0, 60_000, "bogus", "I", 0);
        class.encode()
    }

    fn bad_stack_class() -> Vec<u8> {
        let mut class = ClassBuilder::new("bad");
        class.add_method(0x0001, "a", "()V", vec![0xAC], 1, 1);
        class.encode()
    }

    #[test]
    fn ok_mixin_reports_ok_and_passes() {
        let report = run_jar(
            &[("ok", instance_void_class("ok"))],
            "mixin=ok#a()V:head:test.Hooks.onX:this=true\n",
        );
        assert_eq!(report.total, 1);
        assert_eq!(report.ok, 1);
        assert_eq!(report.failed, 0);
        assert!(report.passed());
        assert_eq!(report.exit_code(), 0);
        assert_eq!(report.results[0].line, Some(1));
        assert_eq!(report.results[0].status, DryRunStatus::Ok);
        assert!(report.results[0].reason.contains("applied"));
        assert_eq!(report.count(DryRunStatus::Ok), 1);
        assert!(report.render().contains("OK"));
    }

    #[test]
    fn point_miss_reports_point_not_matched() {
        let report = run_jar(
            &[("ok", instance_void_class("ok"))],
            "mixin=ok#a()V:invoke:java/lang/System#currentTimeMillis()J:test.Hooks.onX\n",
        );
        assert!(!report.passed());
        assert_eq!(report.exit_code(), 1);
        assert_eq!(report.results[0].status, DryRunStatus::PointNotMatched);
        assert!(report.results[0].reason.contains("matched no"));
        assert_eq!(report.count(DryRunStatus::PointNotMatched), 1);
    }

    #[test]
    fn local_range_split_reports_local_range_split() {
        let report = run_jar(
            &[("broken", broken_local_range_class())],
            "mixin=broken#a()Z:return:test.Hooks.onBroken:mode=return\n",
        );
        assert_eq!(report.results[0].status, DryRunStatus::LocalRangeSplit);
        assert!(report.results[0].reason.contains("local variable range"));
        assert_eq!(report.count(DryRunStatus::LocalRangeSplit), 1);
    }

    #[test]
    fn callback_mismatch_reports_callback_mismatch() {
        let report = run_jar(
            &[("stat", static_void_class("stat"))],
            "mixin=stat#a()V:head:test.Hooks.onX:this=true\n",
        );
        assert_eq!(report.results[0].status, DryRunStatus::CallbackMismatch);
        assert!(report.results[0].reason.contains("static method"));
        assert_eq!(report.count(DryRunStatus::CallbackMismatch), 1);
    }

    #[test]
    fn missing_class_and_method_are_distinct() {
        let report = run_jar(
            &[("ok", instance_void_class("ok"))],
            "mixin=ghost#a()V:head:test.Hooks.onX\nmixin=ok#missing()V:head:test.Hooks.onX\n",
        );
        assert_eq!(report.total, 2);
        assert_eq!(report.results[0].status, DryRunStatus::ClassMissing);
        assert_eq!(report.results[1].status, DryRunStatus::MethodMissing);
        assert_eq!(report.results[0].line, Some(1));
        assert_eq!(report.results[1].line, Some(2));
        assert_eq!(report.count(DryRunStatus::ClassMissing), 1);
        assert_eq!(report.count(DryRunStatus::MethodMissing), 1);
    }

    #[test]
    fn invalid_stack_reports_stack_shape_invalid() {
        let report = run_jar(
            &[("bad", bad_stack_class())],
            "mixin=bad#a()V:head:test.Hooks.onX\n",
        );
        assert_eq!(report.results[0].status, DryRunStatus::StackShapeInvalid);
        assert!(report.results[0].reason.contains("stack underflow"));
        assert_eq!(report.count(DryRunStatus::StackShapeInvalid), 1);
    }

    #[test]
    fn summary_counts_cover_every_status() {
        let rules = "\
# comment line
mixin=ok#a()V:head:test.Hooks.onX:this=true
mixin=ok#a()V:invoke:java/lang/System#currentTimeMillis()J:test.Hooks.onX
mixin=stat#a()V:head:test.Hooks.onX:this=true
mixin=broken#a()Z:return:test.Hooks.onBroken:mode=return
mixin=bad#a()V:head:test.Hooks.onX
mixin=ghost#a()V:head:test.Hooks.onX
mixin=ok#missing()V:head:test.Hooks.onX
";
        let report = run_jar(
            &[
                ("ok", instance_void_class("ok")),
                ("stat", static_void_class("stat")),
                ("broken", broken_local_range_class()),
                ("bad", bad_stack_class()),
            ],
            rules,
        );
        assert_eq!(report.total, 7);
        assert_eq!(report.ok, 1);
        assert_eq!(report.failed, 6);
        assert_eq!(report.exit_code(), 1);
        assert_eq!(report.results[0].line, Some(2));
        assert_eq!(report.count(DryRunStatus::Ok), 1);
        assert_eq!(report.count(DryRunStatus::PointNotMatched), 1);
        assert_eq!(report.count(DryRunStatus::CallbackMismatch), 1);
        assert_eq!(report.count(DryRunStatus::LocalRangeSplit), 1);
        assert_eq!(report.count(DryRunStatus::StackShapeInvalid), 1);
        assert_eq!(report.count(DryRunStatus::ClassMissing), 1);
        assert_eq!(report.count(DryRunStatus::MethodMissing), 1);
        let table = report.summary_table();
        assert!(table.contains("total=7"));
        assert!(table.contains("OK"));
        assert!(table.contains("LOCAL-RANGE-SPLIT"));
        assert_eq!(report.failures().len(), 6);
    }

    #[test]
    fn directory_input_loads_classes() {
        let dir = temp_path("d");
        fs::create_dir_all(dir.join("pkg")).expect("create temp dir");
        fs::write(dir.join("pkg").join("ok.class"), instance_void_class("pkg/ok"))
            .expect("write class");
        let report = dryrun_rules(
            &dir,
            "mixin=pkg/ok#a()V:head:test.Hooks.onX:this=true\n",
        );
        let _ = fs::remove_dir_all(&dir);
        assert!(report.passed(), "{}", report.render());
        assert_eq!(report.classes_loaded, 1);
        assert_eq!(report.results[0].status, DryRunStatus::Ok);
    }
}
