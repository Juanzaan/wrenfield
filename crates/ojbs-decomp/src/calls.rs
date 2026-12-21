//! Member-level JVM call graph and the `calls` command.
//!
//! Edges come from actual `invokevirtual`, `invokespecial`, `invokestatic`,
//! `invokeinterface` and `invokedynamic` instructions. Constant-pool method
//! references supply the owner, name and descriptor; repeated sites between the
//! same two methods are folded into one weighted edge. Dynamic call sites have
//! no static owner in the class-file format and use [`DYNAMIC_OWNER`].
//!
//! ```text
//! ojbs-decomp calls <jar|dir> --query callers <class#method> [--json] [--limit N]
//! ojbs-decomp calls <jar|dir> --query callees <class#method> [--json] [--limit N]
//! ojbs-decomp calls <jar|dir> --query path <from> <to> [--max-depth N] [--json]
//! ojbs-decomp calls <jar|dir> --query hot [--limit N] [--json]
//! ojbs-decomp calls <jar|dir> --query unused [--limit N] [--json]
//! ```
//!
//! Loading is all-or-nothing: a malformed class, invalid invocation reference,
//! duplicate class, or exceeded class/edge bound returns an error. Path search
//! is iterative BFS and never walks deeper than the configured depth.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use crate::bytecode::Operand;
use crate::classfile::{ClassFile, CpEntry, ACC_PUBLIC, ACC_STATIC};
use crate::emit::json_escape;
use crate::zip::ZipArchive;

/// Default class-file ceiling for one graph.
pub const DEFAULT_MAX_CLASSES: usize = 20_000;
/// Default distinct-edge ceiling for one graph.
pub const DEFAULT_MAX_EDGES: usize = 2_000_000;
/// Default longest path search, in calls rather than nodes.
pub const DEFAULT_MAX_DEPTH: usize = 64;
/// Hard class-file ceiling, including caller-supplied limits.
pub const MAX_CLASSES: usize = 65_536;
/// Hard distinct-edge ceiling, including caller-supplied limits.
pub const MAX_EDGES: usize = 2_000_000;
/// Hard path-depth ceiling, including caller-supplied limits.
pub const MAX_PATH_DEPTH: usize = 256;
/// Directory recursion is bounded independently of call-path depth.
pub const MAX_DIRECTORY_DEPTH: usize = 64;
/// Default number of rows returned by `hot`.
pub const DEFAULT_HOT_LIMIT: usize = 20;
/// Owner assigned to an `invokedynamic` site, whose bootstrap target is not static.
pub const DYNAMIC_OWNER: &str = "<dynamic>";

/// Build and query bounds. Zero is accepted and useful for strict budget checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CallGraphLimits {
    pub max_classes: usize,
    pub max_edges: usize,
    pub max_depth: usize,
}

impl Default for CallGraphLimits {
    fn default() -> Self {
        Self {
            max_classes: DEFAULT_MAX_CLASSES,
            max_edges: DEFAULT_MAX_EDGES,
            max_depth: DEFAULT_MAX_DEPTH,
        }
    }
}

impl CallGraphLimits {
    fn validate(self) -> Result<Self, String> {
        if self.max_classes > MAX_CLASSES {
            return Err(format!(
                "max classes {} exceeds hard limit {MAX_CLASSES}",
                self.max_classes
            ));
        }
        if self.max_edges > MAX_EDGES {
            return Err(format!(
                "max edges {} exceeds hard limit {MAX_EDGES}",
                self.max_edges
            ));
        }
        if self.max_depth > MAX_PATH_DEPTH {
            return Err(format!(
                "max depth {} exceeds hard limit {MAX_PATH_DEPTH}",
                self.max_depth
            ));
        }
        Ok(self)
    }
}

/// Exact method identity. Class names use source-style dots, like [`ClassFile`].
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MethodId {
    pub class: String,
    pub name: String,
    pub descriptor: String,
}

impl MethodId {
    pub fn label(&self) -> String {
        format!("{}#{}{}", self.class, self.name, self.descriptor)
    }
}

/// Public weighted edge shape. Caller descriptors remain in the graph's private
/// index so overloads still take part in path searches independently.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallEdge {
    pub caller_class: String,
    pub caller_method: String,
    pub callee_owner: String,
    pub callee_name: String,
    pub callee_desc: String,
    pub count: usize,
}

#[derive(Debug, Clone)]
struct StoredEdge {
    caller: MethodId,
    callee: MethodId,
    count: usize,
}

/// One row in the `hot` query. In-degree counts distinct calling methods;
/// `call_count` additionally includes repeated sites from those callers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotMethod {
    pub method: MethodId,
    pub in_degree: usize,
    pub call_count: usize,
}

/// Immutable member-level call graph.
#[derive(Debug)]
pub struct CallGraph {
    limits: CallGraphLimits,
    class_count: usize,
    methods: BTreeSet<MethodId>,
    entry_points: BTreeSet<MethodId>,
    edges: Vec<StoredEdge>,
}

struct GraphBuilder {
    graph: CallGraph,
    classes: BTreeSet<String>,
    edge_counts: BTreeMap<(MethodId, MethodId), usize>,
}

impl GraphBuilder {
    fn new(limits: CallGraphLimits) -> Self {
        Self {
            graph: CallGraph {
                limits,
                class_count: 0,
                methods: BTreeSet::new(),
                entry_points: BTreeSet::new(),
                edges: Vec::new(),
            },
            classes: BTreeSet::new(),
            edge_counts: BTreeMap::new(),
        }
    }

    fn add_class(&mut self, label: &str, bytes: &[u8]) -> Result<(), String> {
        if self.graph.class_count >= self.graph.limits.max_classes {
            return Err(format!(
                "class count exceeds limit {} while reading {label}",
                self.graph.limits.max_classes
            ));
        }
        let class = ClassFile::parse(bytes)
            .map_err(|error| format!("{label}: {error}"))?;
        if !self.classes.insert(class.name.clone()) {
            return Err(format!("{label}: duplicate class {}", class.name));
        }
        self.graph.class_count += 1;

        for method in &class.methods {
            let caller = MethodId {
                class: class.name.clone(),
                name: method.name.clone(),
                descriptor: method.descriptor.clone(),
            };
            if !self.graph.methods.insert(caller.clone()) {
                return Err(format!(
                    "{label}: duplicate method {}",
                    caller.label()
                ));
            }
            if method.name == "<init>"
                || method.name == "<clinit>"
                || (method.name == "main"
                    && method.descriptor == "([Ljava/lang/String;)V"
                    && method.access & (ACC_PUBLIC | ACC_STATIC) == (ACC_PUBLIC | ACC_STATIC))
            {
                self.graph.entry_points.insert(caller.clone());
            }

            let Some(code) = &method.code else {
                continue;
            };
            for insn in &code.instructions {
                let Some(callee) = invocation_target(&class, method.name.as_str(), insn)? else {
                    continue;
                };
                let key = (caller.clone(), callee);
                if let Some(count) = self.edge_counts.get_mut(&key) {
                    *count = count.checked_add(1).ok_or_else(|| {
                        format!("{label}: call count overflow at {}", caller.label())
                    })?;
                } else {
                    if self.edge_counts.len() >= self.graph.limits.max_edges {
                        return Err(format!(
                            "call edge count exceeds limit {} while reading {label}",
                            self.graph.limits.max_edges
                        ));
                    }
                    self.edge_counts.insert(key, 1);
                }
            }
        }
        Ok(())
    }

    fn finish(mut self) -> CallGraph {
        self.graph.edges = self
            .edge_counts
            .into_iter()
            .map(|((caller, callee), count)| StoredEdge {
                caller,
                callee,
                count,
            })
            .collect();
        self.graph
    }
}

fn invocation_target(
    class: &ClassFile,
    method_name: &str,
    insn: &crate::bytecode::Insn,
) -> Result<Option<MethodId>, String> {
    if !matches!(insn.opcode, 0xB6..=0xBA) {
        return Ok(None);
    }
    let malformed = |detail: &str| {
        format!(
            "{}#{} bytecode offset {}: {detail}",
            class.name, method_name, insn.offset
        )
    };
    match insn.opcode {
        0xB6 | 0xB7 | 0xB8 | 0xB9 => {
            let index = match (&insn.operand, insn.opcode) {
                (Operand::U2(index), 0xB6..=0xB8) => *index,
                (Operand::InvokeInterface { index, .. }, 0xB9) => *index,
                _ => return Err(malformed("invalid invocation operand")),
            };
            let (owner, name, descriptor, kind) = class
                .pool
                .member_ref(index)
                .ok_or_else(|| malformed(&format!("constant pool #{index} is not a method reference")))?;
            if kind == "field" {
                return Err(malformed(&format!(
                    "constant pool #{index} is a field reference"
                )));
            }
            Ok(Some(MethodId {
                class: owner.replace('/', "."),
                name: name.to_string(),
                descriptor: descriptor.to_string(),
            }))
        }
        0xBA => {
            let index = match insn.operand {
                Operand::InvokeDynamic { index } => index,
                _ => return Err(malformed("invalid invokedynamic operand")),
            };
            let nat = match class.pool.get(index) {
                Some(CpEntry::InvokeDynamic(_, nat)) => *nat,
                _ => {
                    return Err(malformed(&format!(
                        "constant pool #{index} is not an InvokeDynamic entry"
                    )))
                }
            };
            let (name, descriptor) = class.pool.name_and_type(nat).ok_or_else(|| {
                malformed(&format!("InvokeDynamic NameAndType #{nat} is invalid"))
            })?;
            Ok(Some(MethodId {
                class: DYNAMIC_OWNER.to_string(),
                name: name.to_string(),
                descriptor: descriptor.to_string(),
            }))
        }
        _ => unreachable!(),
    }
}

impl CallGraph {
    /// Builds a graph from `(error label, class bytes)` pairs.
    pub fn from_classes<I, N, B>(
        classes: I,
        limits: CallGraphLimits,
    ) -> Result<Self, String>
    where
        I: IntoIterator<Item = (N, B)>,
        N: AsRef<str>,
        B: AsRef<[u8]>,
    {
        let limits = limits.validate()?;
        let mut builder = GraphBuilder::new(limits);
        for (label, bytes) in classes {
            builder.add_class(label.as_ref(), bytes.as_ref())?;
        }
        Ok(builder.finish())
    }

    /// Loads a jar/zip or a recursive class directory with explicit bounds.
    pub fn load(path: impl AsRef<Path>, limits: CallGraphLimits) -> Result<Self, String> {
        let limits = limits.validate()?;
        let path = path.as_ref();
        let mut builder = GraphBuilder::new(limits);
        if path.is_dir() {
            let mut files = Vec::new();
            collect_class_files(path, 0, limits.max_classes, &mut files)?;
            files.sort();
            for file in files {
                let bytes = fs::read(&file)
                    .map_err(|error| format!("{}: {error}", file.display()))?;
                builder.add_class(&file.display().to_string(), &bytes)?;
            }
        } else {
            let mut archive = ZipArchive::open(path)
                .map_err(|error| format!("{}: {error}", path.display()))?;
            let mut entries: Vec<(String, usize)> = archive
                .entries()
                .iter()
                .enumerate()
                .filter_map(|(index, entry)| {
                    entry.class_name().map(|_| (entry.name.clone(), index))
                })
                .collect();
            entries.sort();
            if entries.len() > limits.max_classes {
                return Err(format!(
                    "class count {} exceeds limit {}",
                    entries.len(), limits.max_classes
                ));
            }
            for (name, index) in entries {
                let bytes = archive
                    .read_index(index)
                    .map_err(|error| format!("{}: {error}", path.display()))?;
                builder.add_class(&name, &bytes)?;
            }
        }
        Ok(builder.finish())
    }

    pub fn class_count(&self) -> usize {
        self.class_count
    }

    pub fn method_count(&self) -> usize {
        self.methods.len()
    }

    pub fn edge_count(&self) -> usize {
        self.edges.len()
    }

    /// Every distinct edge, sorted by caller and callee identity.
    pub fn edges(&self) -> Vec<CallEdge> {
        self.edges.iter().map(public_edge).collect()
    }

    /// Incoming edges to every overload of `<class>#<method>`.
    pub fn callers(&self, selector: &str) -> Result<Vec<CallEdge>, String> {
        let selector = Selector::parse(selector)?;
        Ok(self
            .edges
            .iter()
            .filter(|edge| selector.matches(&edge.callee))
            .map(public_edge)
            .collect())
    }

    /// Outgoing edges from every overload of `<class>#<method>`.
    pub fn callees(&self, selector: &str) -> Result<Vec<CallEdge>, String> {
        let selector = Selector::parse(selector)?;
        Ok(self
            .edges
            .iter()
            .filter(|edge| selector.matches(&edge.caller))
            .map(public_edge)
            .collect())
    }

    /// Shortest path between method selectors, capped by the graph's depth.
    /// Overloaded endpoints are searched together; ties break by method identity.
    pub fn path(&self, from: &str, to: &str) -> Result<Option<Vec<MethodId>>, String> {
        let from = Selector::parse(from)?;
        let to = Selector::parse(to)?;
        let starts: Vec<MethodId> = self
            .methods
            .iter()
            .filter(|method| from.matches(method))
            .cloned()
            .collect();
        if starts.is_empty() {
            return Err(format!("from method {} is not declared in the graph", from.label));
        }

        let mut nodes = self.methods.clone();
        for edge in &self.edges {
            nodes.insert(edge.caller.clone());
            nodes.insert(edge.callee.clone());
        }
        if !nodes.iter().any(|method| to.matches(method)) {
            return Ok(None);
        }

        let mut adjacency: BTreeMap<MethodId, Vec<MethodId>> = BTreeMap::new();
        for edge in &self.edges {
            adjacency
                .entry(edge.caller.clone())
                .or_default()
                .push(edge.callee.clone());
        }
        for neighbours in adjacency.values_mut() {
            neighbours.sort();
            neighbours.dedup();
        }

        let mut parent: BTreeMap<MethodId, Option<MethodId>> = BTreeMap::new();
        let mut depth: BTreeMap<MethodId, usize> = BTreeMap::new();
        let mut queue = VecDeque::new();
        for start in starts {
            parent.insert(start.clone(), None);
            depth.insert(start.clone(), 0);
            queue.push_back(start);
        }

        while let Some(current) = queue.pop_front() {
            if to.matches(&current) {
                let mut path = Vec::new();
                let mut cursor = Some(current);
                while let Some(method) = cursor {
                    cursor = parent.get(&method).cloned().flatten();
                    path.push(method);
                }
                path.reverse();
                return Ok(Some(path));
            }
            let current_depth = depth[&current];
            if current_depth >= self.limits.max_depth {
                continue;
            }
            let Some(neighbours) = adjacency.get(&current) else {
                continue;
            };
            for next in neighbours {
                if parent.contains_key(next) {
                    continue;
                }
                parent.insert(next.clone(), Some(current.clone()));
                depth.insert(next.clone(), current_depth + 1);
                queue.push_back(next.clone());
            }
        }
        Ok(None)
    }

    /// Hottest callees, descending by distinct-caller in-degree. Ties use total
    /// invocation count, then method identity. External and dynamic targets count.
    pub fn hot(&self, limit: usize) -> Vec<HotMethod> {
        let mut degrees: BTreeMap<MethodId, (BTreeSet<MethodId>, usize)> = BTreeMap::new();
        for edge in &self.edges {
            let entry = degrees.entry(edge.callee.clone()).or_default();
            entry.0.insert(edge.caller.clone());
            entry.1 += edge.count;
        }
        let mut hot: Vec<HotMethod> = degrees
            .into_iter()
            .map(|(method, (callers, call_count))| HotMethod {
                method,
                in_degree: callers.len(),
                call_count,
            })
            .collect();
        hot.sort_by(|a, b| {
            b.in_degree
                .cmp(&a.in_degree)
                .then(b.call_count.cmp(&a.call_count))
                .then(a.method.cmp(&b.method))
        });
        hot.truncate(limit);
        hot
    }

    /// Declared methods with no incoming edge, excluding constructors, class
    /// initialisers and `public static void main(String[])`.
    pub fn unused(&self) -> Vec<MethodId> {
        let called: BTreeSet<&MethodId> = self.edges.iter().map(|edge| &edge.callee).collect();
        self.methods
            .iter()
            .filter(|method| !called.contains(*method) && !self.entry_points.contains(*method))
            .cloned()
            .collect()
    }
}

fn public_edge(edge: &StoredEdge) -> CallEdge {
    CallEdge {
        caller_class: edge.caller.class.clone(),
        caller_method: edge.caller.name.clone(),
        callee_owner: edge.callee.class.clone(),
        callee_name: edge.callee.name.clone(),
        callee_desc: edge.callee.descriptor.clone(),
        count: edge.count,
    }
}

#[derive(Debug, Clone)]
struct Selector {
    class: String,
    method: String,
    label: String,
}

impl Selector {
    fn parse(text: &str) -> Result<Self, String> {
        let (class, method) = text
            .split_once('#')
            .ok_or_else(|| format!("method selector {text:?} needs <class>#<method>"))?;
        if class.is_empty() || method.is_empty() || method.contains('#') {
            return Err(format!(
                "method selector {text:?} needs a non-empty <class>#<method>"
            ));
        }
        Ok(Self {
            class: class.replace('/', "."),
            method: method.to_string(),
            label: text.to_string(),
        })
    }

    fn matches(&self, method: &MethodId) -> bool {
        self.class == method.class && self.method == method.name
    }
}

fn collect_class_files(
    root: &Path,
    depth: usize,
    max_classes: usize,
    out: &mut Vec<PathBuf>,
) -> Result<(), String> {
    if depth > MAX_DIRECTORY_DEPTH {
        return Err(format!(
            "{}: directory nesting exceeds {MAX_DIRECTORY_DEPTH}",
            root.display()
        ));
    }
    let entries = fs::read_dir(root).map_err(|error| format!("{}: {error}", root.display()))?;
    for entry in entries {
        let entry = entry.map_err(|error| format!("{}: {error}", root.display()))?;
        let path = entry.path();
        let file_type = entry
            .file_type()
            .map_err(|error| format!("{}: {error}", path.display()))?;
        if file_type.is_dir() {
            collect_class_files(&path, depth + 1, max_classes, out)?;
        } else if file_type.is_file()
            && path.extension().and_then(|value| value.to_str()) == Some("class")
            && path.file_stem().and_then(|value| value.to_str()) != Some("module-info")
        {
            if out.len() >= max_classes {
                return Err(format!(
                    "class count exceeds limit {max_classes} while reading {}",
                    path.display()
                ));
            }
            out.push(path);
        }
    }
    Ok(())
}

// ---------------------------------------------------------------- command

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallQuery {
    Callers,
    Callees,
    Path,
    Hot,
    Unused,
}

impl CallQuery {
    fn parse(text: &str) -> Result<Self, String> {
        match text {
            "callers" => Ok(Self::Callers),
            "callees" => Ok(Self::Callees),
            "path" => Ok(Self::Path),
            "hot" => Ok(Self::Hot),
            "unused" => Ok(Self::Unused),
            _ => Err(format!(
                "unknown calls query {text:?} (expected callers, callees, path, hot or unused)"
            )),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Callers => "callers",
            Self::Callees => "callees",
            Self::Path => "path",
            Self::Hot => "hot",
            Self::Unused => "unused",
        }
    }
}

#[derive(Debug, Clone)]
pub struct CallOptions {
    pub input: PathBuf,
    pub query: CallQuery,
    pub targets: Vec<String>,
    pub json: bool,
    pub limit: Option<usize>,
    pub limits: CallGraphLimits,
}

/// Parses arguments after `calls`.
pub fn parse(raw: &[String]) -> Result<CallOptions, String> {
    let mut positional = Vec::new();
    let mut query = None;
    let mut json = false;
    let mut limit = None;
    let mut limits = CallGraphLimits::default();
    let mut index = 0usize;
    while index < raw.len() {
        match raw[index].as_str() {
            "--query" => {
                index += 1;
                let value = raw.get(index).ok_or_else(|| "--query needs a value".to_string())?;
                query = Some(CallQuery::parse(value)?);
            }
            "--json" => json = true,
            "--limit" => {
                index += 1;
                limit = Some(parse_number(raw.get(index), "--limit")?);
            }
            "--max-classes" => {
                index += 1;
                limits.max_classes = parse_number(raw.get(index), "--max-classes")?;
            }
            "--max-edges" => {
                index += 1;
                limits.max_edges = parse_number(raw.get(index), "--max-edges")?;
            }
            "--max-depth" => {
                index += 1;
                limits.max_depth = parse_number(raw.get(index), "--max-depth")?;
            }
            flag if flag.starts_with("--") => {
                return Err(format!("unknown calls argument {flag:?}"));
            }
            value => positional.push(value.to_string()),
        }
        index += 1;
    }
    limits.validate()?;
    let input = positional
        .first()
        .cloned()
        .ok_or_else(|| "calls needs <jar|dir>".to_string())?;
    let query = query.ok_or_else(|| "calls needs --query callers|callees|path|hot|unused".to_string())?;
    let targets: Vec<String> = positional.into_iter().skip(1).collect();
    let expected = match query {
        CallQuery::Callers | CallQuery::Callees => 1,
        CallQuery::Path => 2,
        CallQuery::Hot | CallQuery::Unused => 0,
    };
    if targets.len() != expected {
        return Err(format!(
            "--query {} needs {expected} method argument{}",
            query.as_str(),
            if expected == 1 { "" } else { "s" }
        ));
    }
    for target in &targets {
        Selector::parse(target)?;
    }
    Ok(CallOptions {
        input: PathBuf::from(input),
        query,
        targets,
        json,
        limit,
        limits,
    })
}

fn parse_number(value: Option<&String>, flag: &str) -> Result<usize, String> {
    let value = value.ok_or_else(|| format!("{flag} needs a number"))?;
    value
        .parse::<usize>()
        .map_err(|_| format!("{flag} needs a number, got {value:?}"))
}

/// Runs the `calls` subcommand and prints one report.
pub fn run_cli(raw: &[String]) -> Result<(), String> {
    let options = parse(raw)?;
    let graph = CallGraph::load(&options.input, options.limits)?;
    print!("{}", render(&options, &graph)?);
    Ok(())
}

/// Renders a loaded graph in the stable human or JSON format.
pub fn render(options: &CallOptions, graph: &CallGraph) -> Result<String, String> {
    match options.query {
        CallQuery::Callers | CallQuery::Callees => {
            let target = &options.targets[0];
            let mut edges = if options.query == CallQuery::Callers {
                graph.callers(target)?
            } else {
                graph.callees(target)?
            };
            let total = edges.len();
            edges.truncate(options.limit.unwrap_or(usize::MAX));
            if options.json {
                let rows = edges.iter().map(edge_json).collect::<Vec<_>>().join(",");
                Ok(format!(
                    "{{\"query\":\"{}\",\"target\":{},\"total\":{total},\"matches\":[{}]}}\n",
                    options.query.as_str(),
                    json_string(target),
                    rows
                ))
            } else {
                let mut out = format!(
                    "query       {}\ntarget      {}\nmatches     {}\n",
                    options.query.as_str(),
                    target,
                    edges.len()
                );
                for edge in edges {
                    let _ = writeln!(
                        out,
                        "  {}#{} -> {}#{}{} ({} call{})",
                        edge.caller_class,
                        edge.caller_method,
                        edge.callee_owner,
                        edge.callee_name,
                        edge.callee_desc,
                        edge.count,
                        if edge.count == 1 { "" } else { "s" }
                    );
                }
                Ok(out)
            }
        }
        CallQuery::Path => {
            let from = &options.targets[0];
            let to = &options.targets[1];
            let path = graph.path(from, to)?;
            if options.json {
                let path = match path {
                    Some(path) => format!(
                        "[{}]",
                        path.iter().map(method_json).collect::<Vec<_>>().join(",")
                    ),
                    None => "null".to_string(),
                };
                Ok(format!(
                    "{{\"query\":\"path\",\"from\":{},\"to\":{},\"max_depth\":{},\"path\":{path}}}\n",
                    json_string(from),
                    json_string(to),
                    options.limits.max_depth
                ))
            } else {
                let mut out = format!("query       path\nfrom        {from}\nto          {to}\n");
                match path {
                    Some(path) => {
                        let _ = writeln!(out, "hops        {}", path.len() - 1);
                        for method in path {
                            let _ = writeln!(out, "  {}", method.label());
                        }
                    }
                    None => out.push_str("hops        none\n"),
                }
                Ok(out)
            }
        }
        CallQuery::Hot => {
            let limit = options.limit.unwrap_or(DEFAULT_HOT_LIMIT);
            let all = graph.hot(usize::MAX);
            let total = all.len();
            let rows: Vec<_> = all.into_iter().take(limit).collect();
            if options.json {
                let rows = rows
                    .iter()
                    .map(|row| {
                        format!(
                            "{{\"class\":{},\"name\":{},\"descriptor\":{},\"in_degree\":{},\"call_count\":{}}}",
                            json_string(&row.method.class),
                            json_string(&row.method.name),
                            json_string(&row.method.descriptor),
                            row.in_degree,
                            row.call_count
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(",");
                Ok(format!(
                    "{{\"query\":\"hot\",\"total\":{total},\"matches\":[{rows}]}}\n"
                ))
            } else {
                let mut out = format!("query       hot\nmatches     {}\n", rows.len());
                for row in rows {
                    let _ = writeln!(
                        out,
                        "  {:>6} callers {:>8} calls  {}",
                        row.in_degree,
                        row.call_count,
                        row.method.label()
                    );
                }
                Ok(out)
            }
        }
        CallQuery::Unused => {
            let mut methods = graph.unused();
            let total = methods.len();
            methods.truncate(options.limit.unwrap_or(usize::MAX));
            if options.json {
                let rows = methods.iter().map(method_json).collect::<Vec<_>>().join(",");
                Ok(format!(
                    "{{\"query\":\"unused\",\"total\":{total},\"matches\":[{rows}]}}\n"
                ))
            } else {
                let mut out = format!("query       unused\nmatches     {}\n", methods.len());
                for method in methods {
                    let _ = writeln!(out, "  {}", method.label());
                }
                Ok(out)
            }
        }
    }
}

fn json_string(text: &str) -> String {
    format!("\"{}\"", json_escape(text))
}

fn method_json(method: &MethodId) -> String {
    format!(
        "{{\"class\":{},\"name\":{},\"descriptor\":{}}}",
        json_string(&method.class),
        json_string(&method.name),
        json_string(&method.descriptor)
    )
}

fn edge_json(edge: &CallEdge) -> String {
    format!(
        "{{\"caller_class\":{},\"caller_method\":{},\"callee_owner\":{},\"callee_name\":{},\"callee_desc\":{},\"count\":{}}}",
        json_string(&edge.caller_class),
        json_string(&edge.caller_method),
        json_string(&edge.callee_owner),
        json_string(&edge.callee_name),
        json_string(&edge.callee_desc),
        edge.count
    )
}

// ---------------------------------------------------------------- tests

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json::{parse_json, Json};
    use crate::zip::ZipWriter;
    use std::time::{SystemTime, UNIX_EPOCH};

    struct TestClass {
        pool: Vec<Vec<u8>>,
        methods: Vec<(u16, u16, u16, Vec<u8>)>,
    }

    impl TestClass {
        fn new() -> Self {
            Self {
                pool: Vec::new(),
                methods: Vec::new(),
            }
        }

        fn entry(&mut self, bytes: Vec<u8>) -> u16 {
            self.pool.push(bytes);
            self.pool.len() as u16
        }

        fn utf8(&mut self, text: &str) -> u16 {
            let mut entry = vec![1];
            entry.extend_from_slice(&(text.len() as u16).to_be_bytes());
            entry.extend_from_slice(text.as_bytes());
            self.entry(entry)
        }

        fn class(&mut self, name: &str) -> u16 {
            let name = self.utf8(name);
            let mut entry = vec![7];
            entry.extend_from_slice(&name.to_be_bytes());
            self.entry(entry)
        }

        fn method_ref(&mut self, owner: &str, name: &str, descriptor: &str) -> u16 {
            let owner = self.class(owner);
            let name = self.utf8(name);
            let descriptor = self.utf8(descriptor);
            let mut nat = vec![12];
            nat.extend_from_slice(&name.to_be_bytes());
            nat.extend_from_slice(&descriptor.to_be_bytes());
            let nat = self.entry(nat);
            let mut reference = vec![10];
            reference.extend_from_slice(&owner.to_be_bytes());
            reference.extend_from_slice(&nat.to_be_bytes());
            self.entry(reference)
        }

        fn method(&mut self, name: &str, descriptor: &str, access: u16, code: Vec<u8>) {
            let name = self.utf8(name);
            let descriptor = self.utf8(descriptor);
            self.methods.push((access, name, descriptor, code));
        }

        fn build(mut self, internal_name: &str) -> Vec<u8> {
            let this = self.class(internal_name);
            let super_class = self.class("java/lang/Object");
            let code_name = self.utf8("Code");
            let mut out = Vec::new();
            out.extend_from_slice(&0xCAFE_BABEu32.to_be_bytes());
            out.extend_from_slice(&0u16.to_be_bytes());
            out.extend_from_slice(&52u16.to_be_bytes());
            out.extend_from_slice(&((self.pool.len() + 1) as u16).to_be_bytes());
            for entry in &self.pool {
                out.extend_from_slice(entry);
            }
            out.extend_from_slice(&ACC_PUBLIC.to_be_bytes());
            out.extend_from_slice(&this.to_be_bytes());
            out.extend_from_slice(&super_class.to_be_bytes());
            out.extend_from_slice(&0u16.to_be_bytes()); // interfaces
            out.extend_from_slice(&0u16.to_be_bytes()); // fields
            out.extend_from_slice(&(self.methods.len() as u16).to_be_bytes());
            for (access, name, descriptor, code) in &self.methods {
                out.extend_from_slice(&access.to_be_bytes());
                out.extend_from_slice(&name.to_be_bytes());
                out.extend_from_slice(&descriptor.to_be_bytes());
                out.extend_from_slice(&1u16.to_be_bytes()); // one Code attribute
                out.extend_from_slice(&code_name.to_be_bytes());
                let body_len = 12 + code.len();
                out.extend_from_slice(&(body_len as u32).to_be_bytes());
                out.extend_from_slice(&1u16.to_be_bytes()); // max stack
                out.extend_from_slice(&0u16.to_be_bytes()); // max locals
                out.extend_from_slice(&(code.len() as u32).to_be_bytes());
                out.extend_from_slice(code);
                out.extend_from_slice(&0u16.to_be_bytes()); // exceptions
                out.extend_from_slice(&0u16.to_be_bytes()); // code attributes
            }
            out.extend_from_slice(&0u16.to_be_bytes()); // class attributes
            out
        }
    }

    fn static_call(reference: u16) -> Vec<u8> {
        let [high, low] = reference.to_be_bytes();
        vec![0xB8, high, low]
    }

    fn fixture_classes() -> Vec<(&'static str, Vec<u8>)> {
        let mut a = TestClass::new();
        let start_ref = a.method_ref("A", "start", "()V");
        let next_ref = a.method_ref("B", "next", "()V");
        let mut main_code = static_call(start_ref);
        main_code.push(0xB1);
        a.method(
            "main",
            "([Ljava/lang/String;)V",
            ACC_PUBLIC | ACC_STATIC,
            main_code,
        );
        let mut start_code = static_call(next_ref);
        start_code.extend(static_call(next_ref));
        start_code.push(0xB1);
        a.method("start", "()V", ACC_PUBLIC | ACC_STATIC, start_code);
        a.method("unused", "()V", ACC_PUBLIC | ACC_STATIC, vec![0xB1]);

        let mut b = TestClass::new();
        let end_ref = b.method_ref("C", "end", "()V");
        let mut next_code = static_call(end_ref);
        next_code.push(0xB1);
        b.method("next", "()V", ACC_PUBLIC | ACC_STATIC, next_code);

        let mut c = TestClass::new();
        let recurse_ref = c.method_ref("C", "end", "()V");
        let mut recurse_code = static_call(recurse_ref);
        recurse_code.push(0xB1);
        c.method("end", "()V", ACC_PUBLIC | ACC_STATIC, recurse_code);
        vec![("A.class", a.build("A")), ("B.class", b.build("B")), ("C.class", c.build("C"))]
    }

    fn scratch(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let root = std::env::temp_dir().join(format!(
            "ojbs-calls-{tag}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&root).expect("scratch");
        root
    }

    fn synthetic_jar(tag: &str) -> PathBuf {
        let root = scratch(tag);
        let jar = root.join("chain.jar");
        let mut writer = ZipWriter::new();
        for (name, bytes) in fixture_classes() {
            writer.add(name, &bytes).expect("fixture entry");
        }
        writer.write_to(&jar).expect("fixture jar");
        jar
    }

    fn options(input: &Path, query: &str, targets: &[&str]) -> CallOptions {
        let mut raw = vec![
            input.display().to_string(),
            "--query".to_string(),
            query.to_string(),
        ];
        raw.extend(targets.iter().map(|target| target.to_string()));
        parse(&raw).expect("options")
    }

    fn array<'a>(value: &'a Json, key: &str) -> &'a [Json] {
        value.get_array_ref(key).unwrap_or_else(|| panic!("missing {key}"))
    }

    #[test]
    fn synthetic_jar_builds_weighted_edges_and_answers_every_query() {
        let jar = synthetic_jar("queries");
        let graph = CallGraph::load(&jar, CallGraphLimits::default()).expect("graph");
        assert_eq!(graph.class_count(), 3);
        assert_eq!(graph.method_count(), 5);
        assert_eq!(graph.edge_count(), 4);

        let edges = graph.edges();
        assert!(edges.iter().any(|edge| {
            edge.caller_class == "A"
                && edge.caller_method == "start"
                && edge.callee_owner == "B"
                && edge.callee_name == "next"
                && edge.callee_desc == "()V"
                && edge.count == 2
        }));

        let callers = graph.callers("C#end").expect("callers");
        assert_eq!(callers.len(), 2);
        assert_eq!(callers[0].caller_class, "B");
        assert_eq!(callers[1].caller_class, "C");
        assert!(graph.callers("java/lang/Object#missing").expect("external").is_empty());

        let callees = graph.callees("A#start").expect("callees");
        assert_eq!(callees.len(), 1);
        assert_eq!(callees[0].callee_owner, "B");
        assert_eq!(callees[0].count, 2);

        let path = graph.path("A#start", "C#end").expect("path").expect("found");
        let labels: Vec<String> = path.iter().map(MethodId::label).collect();
        assert_eq!(labels, vec!["A#start()V", "B#next()V", "C#end()V"]);

        let hot = graph.hot(1);
        assert_eq!(hot.len(), 1);
        assert_eq!(hot[0].method.label(), "C#end()V");
        assert_eq!(hot[0].in_degree, 2);
        assert_eq!(hot[0].call_count, 2);

        let unused: Vec<String> = graph.unused().iter().map(MethodId::label).collect();
        assert_eq!(unused, vec!["A#unused()V"]);
        let _ = fs::remove_dir_all(jar.parent().unwrap());
    }

    #[test]
    fn every_query_has_parseable_json_and_honours_limits() {
        let jar = synthetic_jar("json");
        let graph = CallGraph::load(&jar, CallGraphLimits::default()).expect("graph");
        let cases = [
            ("callers", vec!["C#end"], "matches", 2),
            ("callees", vec!["A#start"], "matches", 1),
            ("path", vec!["A#start", "C#end"], "path", 3),
            ("hot", vec![], "matches", 1),
            ("unused", vec![], "matches", 1),
        ];
        for (query, targets, key, expected) in cases {
            let mut parsed = options(&jar, query, &targets);
            parsed.json = true;
            if query == "hot" {
                parsed.limit = Some(1);
            }
            let text = render(&parsed, &graph).expect("render");
            let value = parse_json(&text).expect("valid JSON");
            assert_eq!(value.get_str("query").as_deref(), Some(query));
            assert_eq!(array(&value, key).len(), expected, "{text}");
            if query == "callers" || query == "callees" {
                let Json::Obj(fields) = &array(&value, "matches")[0] else {
                    panic!("edge is not an object")
                };
                let keys: BTreeSet<&str> = fields.iter().map(|(key, _)| key.as_str()).collect();
                assert_eq!(
                    keys,
                    BTreeSet::from([
                        "caller_class",
                        "caller_method",
                        "callee_owner",
                        "callee_name",
                        "callee_desc",
                        "count",
                    ])
                );
            }
        }

        let mut limited = options(&jar, "callers", &["C#end"]);
        limited.json = true;
        limited.limit = Some(1);
        let text = render(&limited, &graph).expect("limited");
        let value = parse_json(&text).expect("JSON");
        assert_eq!(value.get_str("total").as_deref(), Some("2"));
        assert_eq!(array(&value, "matches").len(), 1);
        let _ = fs::remove_dir_all(jar.parent().unwrap());
    }

    #[test]
    fn depth_cap_and_recursion_terminate() {
        let jar = synthetic_jar("depth");
        let mut limits = CallGraphLimits::default();
        limits.max_depth = 1;
        let graph = CallGraph::load(&jar, limits).expect("graph");
        assert!(graph.path("A#start", "C#end").expect("path").is_none());
        assert_eq!(
            graph.path("A#start", "B#next").expect("path").map(|p| p.len()),
            Some(2)
        );
        assert_eq!(
            graph.path("C#end", "C#end").expect("recursion").map(|p| p.len()),
            Some(1)
        );
        assert!(graph.path("C#end", "A#unused").expect("unreachable").is_none());
        let _ = fs::remove_dir_all(jar.parent().unwrap());
    }

    #[test]
    fn directory_input_matches_jar_input() {
        let root = scratch("directory");
        let classes = root.join("classes");
        fs::create_dir_all(&classes).expect("classes");
        for (name, bytes) in fixture_classes() {
            fs::write(classes.join(name), bytes).expect("class");
        }
        let graph = CallGraph::load(&classes, CallGraphLimits::default()).expect("directory");
        assert_eq!(graph.edge_count(), 4);
        assert_eq!(graph.path("A#start", "C#end").unwrap().unwrap().len(), 3);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn malformed_classes_and_bounds_fail_closed() {
        let root = scratch("malformed");
        let jar = root.join("bad.jar");
        let mut writer = ZipWriter::new();
        writer.add("Broken.class", b"not a class").expect("entry");
        writer.write_to(&jar).expect("jar");
        let error = CallGraph::load(&jar, CallGraphLimits::default()).expect_err("bad class");
        assert!(error.contains("bad magic"), "{error}");

        let good_jar = synthetic_jar("bounds");
        let mut limits = CallGraphLimits::default();
        limits.max_classes = 2;
        assert!(CallGraph::load(&good_jar, limits)
            .expect_err("class cap")
            .contains("class count"));
        limits.max_classes = DEFAULT_MAX_CLASSES;
        limits.max_edges = 0;
        assert!(CallGraph::load(&good_jar, limits)
            .expect_err("edge cap")
            .contains("edge count"));
        let _ = fs::remove_dir_all(root);
        let _ = fs::remove_dir_all(good_jar.parent().unwrap());
    }

    #[test]
    fn cli_rejects_bad_shapes_and_hard_limit_bypasses() {
        assert!(parse(&[]).expect_err("input").contains("jar|dir"));
        assert!(parse(&["x.jar".to_string()])
            .expect_err("query")
            .contains("--query"));
        assert!(parse(&[
            "x.jar".to_string(),
            "--query".to_string(),
            "path".to_string(),
            "A#a".to_string(),
        ])
        .expect_err("two targets")
        .contains("2 method arguments"));
        assert!(parse(&[
            "x.jar".to_string(),
            "--query".to_string(),
            "hot".to_string(),
            "--json".to_string(),
            "--max-depth".to_string(),
            (MAX_PATH_DEPTH + 1).to_string(),
        ])
        .expect_err("depth cap")
        .contains("hard limit"));
        assert!(parse(&[
            "x.jar".to_string(),
            "--query".to_string(),
            "callers".to_string(),
            "not-a-selector".to_string(),
        ])
        .expect_err("selector")
        .contains("class>#<method"));
    }
}
