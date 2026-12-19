//! `graph` subcommand: query a [`ClassGraph`] from the command line.
//!
//! ```text
//! ojbs-decomp graph --dir DIR [--max N] [--query KIND] [--name NAME] [--json]
//! ojbs-decomp graph --dir DIR [--focus CLASS] [--hops N] [--dot|--svg]
//! ```
//!
//! `--query` is one of `stats`, `subclasses`, `referrers`, `chain`, `methods`,
//! `path`, `find-method`, `focus`, `cycles`. `--name` takes one name, or two
//! space-separated names for `path`, or a method name with an optional
//! descriptor for `find-method`.
//!
//! `--focus CLASS` limits the view to the classes within `--hops` edges of
//! `CLASS` (default 2, capped at [`MAX_FOCUS_HOPS`]); on its own it prints the
//! listing, and with `--dot` or `--svg` it exports just that neighbourhood.
//! Exports cluster classes by package and cap the drawing at
//! [`MAX_EXPORT_NODES`] nodes and [`MAX_EXPORT_EDGES`] edges, sorted, so the
//! same graph always renders byte for byte the same.
//!
//! The graph is loaded once per invocation through
//! [`ClassGraph::load_dir_capped`], so `--max` bounds the walk (default
//! [`DEFAULT_MAX_CLASSES`], never above [`MAX_CLASSES`]). Human output uses the
//! same aligned-column style as `stat`; `--json` emits one compact object with
//! a fixed key order and class names rather than interned ids.

use std::collections::{BTreeMap, HashSet};
use std::fmt::Write as _;
use std::path::PathBuf;

use crate::class_graph::{
    ClassGraph, EdgeKind, SubEdge, SubGraph, MAX_CLASSES, MAX_FOCUS_HOPS,
};
use crate::emit::json_escape;

/// Class ceiling when `--max` is not given.
pub const DEFAULT_MAX_CLASSES: usize = 20_000;
/// Hop count when `--hops` is not given.
pub const DEFAULT_FOCUS_HOPS: usize = 2;
/// Most classes one DOT or SVG export draws.
pub const MAX_EXPORT_NODES: usize = 512;
/// Most edges one DOT or SVG export draws.
pub const MAX_EXPORT_EDGES: usize = 4_096;

// ---------------------------------------------------------------- arguments

/// Which graph query to run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Query {
    Stats,
    Subclasses,
    Referrers,
    Chain,
    Methods,
    Path,
    FindMethod,
    Focus,
    Cycles,
}

impl Query {
    pub fn parse(text: &str) -> Result<Self, String> {
        match text {
            "stats" => Ok(Query::Stats),
            "subclasses" => Ok(Query::Subclasses),
            "referrers" => Ok(Query::Referrers),
            "chain" => Ok(Query::Chain),
            "methods" => Ok(Query::Methods),
            "path" => Ok(Query::Path),
            "find-method" => Ok(Query::FindMethod),
            "focus" => Ok(Query::Focus),
            "cycles" => Ok(Query::Cycles),
            other => Err(format!(
                "unknown query {other:?} (expected stats, subclasses, referrers, chain, methods, path, find-method, focus or cycles)"
            )),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Query::Stats => "stats",
            Query::Subclasses => "subclasses",
            Query::Referrers => "referrers",
            Query::Chain => "chain",
            Query::Methods => "methods",
            Query::Path => "path",
            Query::FindMethod => "find-method",
            Query::Focus => "focus",
            Query::Cycles => "cycles",
        }
    }

    fn needs_name(self) -> bool {
        !matches!(self, Query::Stats | Query::Cycles)
    }
}

/// Which text format an export flag selects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Export {
    Dot,
    Svg,
}

impl Export {
    pub fn as_str(self) -> &'static str {
        match self {
            Export::Dot => "dot",
            Export::Svg => "svg",
        }
    }
}

/// One parsed `graph` invocation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    pub dir: PathBuf,
    pub max: usize,
    pub query: Query,
    pub name: Option<String>,
    pub json: bool,
    /// Centre class for a focus view, from `--focus`.
    pub focus: Option<String>,
    /// Hops around the focus centre, from `--hops`.
    pub hops: usize,
    /// Export format, from `--dot` / `--svg`.
    pub export: Option<Export>,
}

/// Parses the arguments that follow `graph`.
///
/// `--name` consumes every following token that is not a flag, so both
/// `--name "a.A a.B"` and `--name a.A a.B` work for `path`.
pub fn parse(raw: &[String]) -> Result<Options, String> {
    let mut dir: Option<PathBuf> = None;
    let mut max: Option<usize> = None;
    let mut query: Option<Query> = None;
    let mut name: Option<String> = None;
    let mut json = false;
    let mut focus: Option<String> = None;
    let mut hops: Option<usize> = None;
    let mut dot = false;
    let mut svg = false;

    let mut index = 0usize;
    while index < raw.len() {
        match raw[index].as_str() {
            "--dir" => {
                index += 1;
                let value = raw.get(index).ok_or_else(|| "--dir needs a value".to_string())?;
                dir = Some(PathBuf::from(value));
            }
            "--max" => {
                index += 1;
                let value = raw.get(index).ok_or_else(|| "--max needs a value".to_string())?;
                max = Some(value.parse::<usize>().map_err(|_| {
                    format!("--max needs a number, got {value:?}")
                })?);
            }
            "--query" => {
                index += 1;
                let value = raw
                    .get(index)
                    .ok_or_else(|| "--query needs a value".to_string())?;
                query = Some(Query::parse(value)?);
            }
            "--name" => {
                index += 1;
                let mut parts = Vec::new();
                while index < raw.len() && !raw[index].starts_with("--") {
                    parts.push(raw[index].clone());
                    index += 1;
                }
                if parts.is_empty() {
                    return Err("--name needs a value".to_string());
                }
                name = Some(parts.join(" "));
                // `index` already sits on the next flag (or the end).
                continue;
            }
            "--focus" => {
                index += 1;
                let value = raw
                    .get(index)
                    .ok_or_else(|| "--focus needs a class name".to_string())?;
                focus = Some(value.clone());
            }
            "--hops" => {
                index += 1;
                let value = raw.get(index).ok_or_else(|| "--hops needs a number".to_string())?;
                hops = Some(value.parse::<usize>().map_err(|_| {
                    format!("--hops needs a number, got {value:?}")
                })?);
            }
            "--dot" => dot = true,
            "--svg" => svg = true,
            "--json" => json = true,
            other => return Err(format!("unknown graph argument {other:?}")),
        }
        index += 1;
    }

    let dir = dir.ok_or_else(|| "graph needs --dir DIR".to_string())?;
    if dot && svg {
        return Err("--dot and --svg are exclusive".to_string());
    }
    let export = if dot {
        Some(Export::Dot)
    } else if svg {
        Some(Export::Svg)
    } else {
        None
    };
    if export.is_some() && query.is_some() {
        return Err("--dot/--svg export the graph; drop --query".to_string());
    }
    if export.is_some() && json {
        return Err("--json does not apply to --dot/--svg".to_string());
    }
    if hops.is_some() && focus.is_none() {
        return Err("--hops needs --focus".to_string());
    }
    if focus.is_some() && export.is_none() {
        if let Some(explicit) = query {
            if explicit != Query::Focus {
                return Err(format!(
                    "--focus does not apply to --query {} (use --dot/--svg or the focus query)",
                    explicit.as_str()
                ));
            }
        }
    }
    if let Some(centre) = &focus {
        if name.is_none() {
            name = Some(centre.clone());
        }
        if query.is_none() && export.is_none() {
            query = Some(Query::Focus);
        }
    }
    let query = query.unwrap_or(Query::Stats);
    let max = max.unwrap_or(DEFAULT_MAX_CLASSES).min(MAX_CLASSES);
    let hops = hops
        .unwrap_or(DEFAULT_FOCUS_HOPS)
        .min(MAX_FOCUS_HOPS);

    if query.needs_name() && name.is_none() {
        return Err(format!("--query {} needs --name", query.as_str()));
    }
    if query == Query::Path {
        let names = name.as_deref().unwrap_or("").split_whitespace().count();
        if names != 2 {
            return Err("path needs two names: --name \"a.A a.B\"".to_string());
        }
    }

    Ok(Options {
        dir,
        max,
        query,
        name,
        json,
        focus,
        hops,
        export,
    })
}

// ---------------------------------------------------------------- driver

/// Runs the `graph` subcommand. Prints the report on success.
pub fn run(raw: &[String]) -> Result<(), String> {
    let options = parse(raw)?;
    let graph = load(&options)?;
    let report = render(&options, &graph)?;
    print!("{report}");
    Ok(())
}

/// Loads the graph, bounded by `options.max`.
pub fn load(options: &Options) -> Result<ClassGraph, String> {
    ClassGraph::load_dir_capped(&options.dir, options.max).map_err(|error| error.to_string())
}

// ---------------------------------------------------------------- JSON

/// A tiny JSON tree with insertion-ordered object keys.
///
/// The crate has no serde dependency, and a fixed-order writer is exactly
/// what "stable JSON" needs: the same graph always renders the same bytes.
#[derive(Debug)]
enum Json {
    Null,
    Num(usize),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(&'static str, Json)>),
}

impl Json {
    fn render(&self) -> String {
        match self {
            Json::Null => "null".to_string(),
            Json::Num(number) => number.to_string(),
            Json::Str(text) => format!("\"{}\"", json_escape(text)),
            Json::Arr(items) => {
                let items: Vec<String> = items.iter().map(Json::render).collect();
                format!("[{}]", items.join(","))
            }
            Json::Obj(fields) => {
                let fields: Vec<String> = fields
                    .iter()
                    .map(|(key, value)| format!("\"{}\":{}", json_escape(key), value.render()))
                    .collect();
                format!("{{{}}}", fields.join(","))
            }
        }
    }
}

// ---------------------------------------------------------------- rendering

/// Renders the query result as the aligned table, one JSON object, or an
/// export in the requested text format.
pub fn render(options: &Options, graph: &ClassGraph) -> Result<String, String> {
    if let Some(export) = options.export {
        let view = match &options.focus {
            Some(centre) => {
                if !graph.has_class(centre) {
                    return Err(format!("focus class {centre} is not in the graph"));
                }
                graph.focus(centre, options.hops)
            }
            None => graph.whole(),
        };
        return Ok(match export {
            Export::Dot => render_dot(&view),
            Export::Svg => render_svg(&view),
        });
    }
    if options.json {
        render_json(options, graph)
    } else {
        render_human(options, graph)
    }
}

fn row(label: &str, value: impl std::fmt::Display) -> String {
    format!("{label:<11} {value}\n")
}

fn path_names(name: Option<&str>) -> Result<(&str, &str), String> {
    let mut parts = name.unwrap_or("").split_whitespace();
    match (parts.next(), parts.next(), parts.next()) {
        (Some(from), Some(to), None) => Ok((from, to)),
        _ => Err("path needs two names: --name \"a.A a.B\"".to_string()),
    }
}

fn render_human(options: &Options, graph: &ClassGraph) -> Result<String, String> {
    let mut out = String::new();
    match options.query {
        Query::Stats => {
            let stats = graph.stats();
            out.push_str(&row("graph", options.dir.display()));
            out.push_str(&row("classes", stats.classes));
            out.push_str(&row("edges", stats.edges));
            out.push_str(&row("strings", stats.strings));
            out.push_str(&row("extends", stats.extends));
            out.push_str(&row("implements", stats.implements));
            out.push_str(&row("references", stats.references));
            out.push_str(&row("calls", stats.calls));
            out.push_str(&row("cycles", stats.cycles));
            out.push_str(&row("isolated", stats.isolated));
        }
        Query::Cycles => {
            let cycles = graph.cycles();
            out.push_str(&row("query", options.query.as_str()));
            out.push_str(&row("cycles", cycles.len()));
            for cycle in &cycles {
                out.push_str(&format!("  {}\n", cycle.join(" ")));
            }
        }
        Query::Focus => {
            let target = options.name.as_deref().unwrap_or("");
            let view = graph.focus(target, options.hops);
            out.push_str(&row("query", options.query.as_str()));
            out.push_str(&row("target", target));
            out.push_str(&row("hops", options.hops));
            out.push_str(&row("classes", view.node_count()));
            out.push_str(&row("edges", view.edge_count()));
            for node in &view.nodes {
                out.push_str(&format!("  {node}\n"));
            }
        }
        Query::Subclasses | Query::Referrers | Query::Chain => {
            let target = options.name.as_deref().unwrap_or("");
            let results = match options.query {
                Query::Subclasses => graph.subclasses(target),
                Query::Referrers => graph.referrers(target),
                _ => graph.superclass_chain(target),
            };
            out.push_str(&row("query", options.query.as_str()));
            out.push_str(&row("target", target));
            out.push_str(&row("matches", results.len()));
            for result in &results {
                out.push_str(&format!("  {result}\n"));
            }
        }
        Query::Methods => {
            let target = options.name.as_deref().unwrap_or("");
            let results = graph.methods_named(target);
            out.push_str(&row("query", options.query.as_str()));
            out.push_str(&row("target", target));
            out.push_str(&row("matches", results.len()));
            for (class, method, descriptor) in &results {
                out.push_str(&format!("  {class}  {method}  {descriptor}\n"));
            }
        }
        Query::FindMethod => {
            let target = options.name.as_deref().unwrap_or("");
            let results = graph.find_by_method(target);
            out.push_str(&row("query", options.query.as_str()));
            out.push_str(&row("target", target));
            out.push_str(&row("matches", results.len()));
            for result in &results {
                out.push_str(&format!("  {result}\n"));
            }
        }
        Query::Path => {
            let (from, to) = path_names(options.name.as_deref())?;
            let path = graph.shortest_path(from, to);
            out.push_str(&row("query", options.query.as_str()));
            out.push_str(&row("from", from));
            out.push_str(&row("to", to));
            match &path {
                Some(path) => {
                    out.push_str(&row("hops", path.len().saturating_sub(1)));
                    for step in path {
                        out.push_str(&format!("  {step}\n"));
                    }
                }
                None => out.push_str(&row("hops", "none")),
            }
        }
    }
    Ok(out)
}

fn render_json(options: &Options, graph: &ClassGraph) -> Result<String, String> {
    let query = Json::Str(options.query.as_str().to_string());
    let value = match options.query {
        Query::Stats => {
            let stats = graph.stats();
            Json::Obj(vec![
                ("query", query),
                (
                    "stats",
                    Json::Obj(vec![
                        ("classes", Json::Num(stats.classes)),
                        ("edges", Json::Num(stats.edges)),
                        ("strings", Json::Num(stats.strings)),
                        ("extends", Json::Num(stats.extends)),
                        ("implements", Json::Num(stats.implements)),
                        ("references", Json::Num(stats.references)),
                        ("calls", Json::Num(stats.calls)),
                        ("cycles", Json::Num(stats.cycles)),
                        ("isolated", Json::Num(stats.isolated)),
                    ]),
                ),
            ])
        }
        Query::Cycles => {
            let cycles = graph.cycles();
            Json::Obj(vec![
                ("query", query),
                (
                    "cycles",
                    Json::Arr(
                        cycles
                            .into_iter()
                            .map(|cycle| Json::Arr(cycle.into_iter().map(Json::Str).collect()))
                            .collect(),
                    ),
                ),
            ])
        }
        Query::Focus => {
            let target = options.name.as_deref().unwrap_or("");
            let view = graph.focus(target, options.hops);
            Json::Obj(vec![
                ("query", query),
                ("target", Json::Str(target.to_string())),
                ("hops", Json::Num(options.hops)),
                (
                    "classes",
                    Json::Arr(view.nodes.into_iter().map(Json::Str).collect()),
                ),
            ])
        }
        Query::Subclasses | Query::Referrers | Query::Chain => {
            let target = options.name.as_deref().unwrap_or("");
            let results = match options.query {
                Query::Subclasses => graph.subclasses(target),
                Query::Referrers => graph.referrers(target),
                _ => graph.superclass_chain(target),
            };
            Json::Obj(vec![
                ("query", query),
                ("target", Json::Str(target.to_string())),
                (
                    "matches",
                    Json::Arr(results.into_iter().map(Json::Str).collect()),
                ),
            ])
        }
        Query::Methods => {
            let target = options.name.as_deref().unwrap_or("");
            let results = graph.methods_named(target);
            Json::Obj(vec![
                ("query", query),
                ("target", Json::Str(target.to_string())),
                (
                    "matches",
                    Json::Arr(
                        results
                            .into_iter()
                            .map(|(class, method, descriptor)| {
                                Json::Obj(vec![
                                    ("class", Json::Str(class)),
                                    ("method", Json::Str(method)),
                                    ("descriptor", Json::Str(descriptor)),
                                ])
                            })
                            .collect(),
                    ),
                ),
            ])
        }
        Query::FindMethod => {
            let target = options.name.as_deref().unwrap_or("");
            let results = graph.find_by_method(target);
            Json::Obj(vec![
                ("query", query),
                ("target", Json::Str(target.to_string())),
                (
                    "matches",
                    Json::Arr(results.into_iter().map(Json::Str).collect()),
                ),
            ])
        }
        Query::Path => {
            let (from, to) = path_names(options.name.as_deref())?;
            let path = graph.shortest_path(from, to);
            Json::Obj(vec![
                ("query", query),
                ("from", Json::Str(from.to_string())),
                ("to", Json::Str(to.to_string())),
                (
                    "path",
                    match path {
                        Some(path) => Json::Arr(path.into_iter().map(Json::Str).collect()),
                        None => Json::Null,
                    },
                ),
            ])
        }
    };
    Ok(format!("{}\n", value.render()))
}

// ---------------------------------------------------------------- exports

/// A capped, sorted view of a [`SubGraph`] for export.
struct ExportView<'a> {
    nodes: Vec<&'a str>,
    edges: Vec<&'a SubEdge>,
    total_nodes: usize,
    total_edges: usize,
}

impl ExportView<'_> {
    fn truncated(&self) -> bool {
        self.nodes.len() < self.total_nodes || self.edges.len() < self.total_edges
    }

    fn truncation_note(&self) -> String {
        format!(
            "showing {} of {} classes, {} of {} edges",
            self.nodes.len(),
            self.total_nodes,
            self.edges.len(),
            self.total_edges
        )
    }
}

/// Sorts, deduplicates and caps a subgraph. Nodes are cut first, then edges
/// are kept only when both ends survived, so the drawing never has a dangling
/// edge.
fn export_view(sub: &SubGraph) -> ExportView<'_> {
    let mut nodes: Vec<&str> = sub.nodes.iter().map(String::as_str).collect();
    nodes.sort_unstable();
    nodes.dedup();
    let total_nodes = nodes.len();
    nodes.truncate(MAX_EXPORT_NODES);
    let kept: HashSet<&str> = nodes.iter().copied().collect();

    let mut edges: Vec<&SubEdge> = sub
        .edges
        .iter()
        .filter(|edge| kept.contains(edge.from.as_str()) && kept.contains(edge.to.as_str()))
        .collect();
    edges.sort_by(|a, b| (&a.from, &a.to, a.kind).cmp(&(&b.from, &b.to, b.kind)));
    edges.dedup();
    let total_edges = edges.len();
    edges.truncate(MAX_EXPORT_EDGES);

    ExportView {
        nodes,
        edges,
        total_nodes,
        total_edges,
    }
}

fn package_of(name: &str) -> &str {
    match name.rfind('.') {
        Some(index) => &name[..index],
        None => "",
    }
}

fn package_label(package: &str) -> &str {
    if package.is_empty() {
        "<default>"
    } else {
        package
    }
}

fn simple_name(name: &str) -> &str {
    match name.rfind('.') {
        Some(index) => &name[index + 1..],
        None => name,
    }
}

fn dot_quote(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            _ => out.push(ch),
        }
    }
    out.push('"');
    out
}

fn edge_style(kind: EdgeKind) -> (&'static str, &'static str) {
    match kind {
        EdgeKind::Extends => ("solid", "#111111"),
        EdgeKind::Implements => ("dashed", "#7a3e00"),
        EdgeKind::References => ("dotted", "#777777"),
        EdgeKind::Calls => ("solid", "#1f4e9c"),
    }
}

/// Graphviz DOT with one `subgraph cluster_N` per package.
pub fn render_dot(sub: &SubGraph) -> String {
    let view = export_view(sub);
    let mut out = String::new();
    out.push_str("digraph class_graph {\n");
    out.push_str("  rankdir=TB;\n");
    out.push_str("  node [shape=box, style=rounded, fontname=\"Helvetica\"];\n");
    out.push_str("  edge [fontname=\"Helvetica\", fontsize=9];\n");
    if view.truncated() {
        let _ = writeln!(out, "  // truncated: {}", view.truncation_note());
    }

    let mut package_index: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    for node in &view.nodes {
        package_index
            .entry(package_of(node).to_string())
            .or_default()
            .push(node);
    }
    for (index, (package, classes)) in package_index.iter().enumerate() {
        let _ = writeln!(out, "  subgraph cluster_{index} {{");
        let _ = writeln!(out, "    label={};", dot_quote(package_label(package)));
        out.push_str("    style=dashed;\n");
        for class in classes {
            let _ = writeln!(out, "    {};", dot_quote(class));
        }
        out.push_str("  }\n");
    }

    for edge in &view.edges {
        let (style, color) = edge_style(edge.kind);
        let _ = writeln!(
            out,
            "  {} -> {} [label={}, style={style}, color=\"{color}\"];",
            dot_quote(&edge.from),
            dot_quote(&edge.to),
            dot_quote(edge.kind.as_str())
        );
    }
    out.push_str("}\n");
    out
}

// Layout for the SVG export: a grid of package clusters, each cluster a
// vertical stack of class boxes. Every size is a constant, so a given graph
// lays out identically on every run and every machine.
const SVG_MARGIN: f64 = 24.0;
const SVG_TOP: f64 = 56.0;
const SVG_NODE_W: f64 = 220.0;
const SVG_NODE_H: f64 = 26.0;
const SVG_NODE_GAP: f64 = 10.0;
const SVG_CLUSTER_PAD: f64 = 12.0;
const SVG_CLUSTER_HEADER: f64 = 24.0;
const SVG_CLUSTER_GAP: f64 = 20.0;
const SVG_MAX_COLUMNS: usize = 8;

const SVG_PALETTE: [&str; 6] = [
    "#f6f8fa", "#fff7ed", "#eef7f1", "#f3f0ff", "#fdf2f8", "#f0f9ff",
];

fn xml_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

fn edge_class(kind: EdgeKind) -> &'static str {
    match kind {
        EdgeKind::Extends => "edge-extends",
        EdgeKind::Implements => "edge-implements",
        EdgeKind::References => "edge-references",
        EdgeKind::Calls => "edge-calls",
    }
}

/// Self-contained SVG: no external fonts, images or stylesheets.
pub fn render_svg(sub: &SubGraph) -> String {
    let view = export_view(sub);
    let packages: Vec<(&str, Vec<&str>)> = {
        let mut groups: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for node in &view.nodes {
            groups.entry(package_of(node)).or_default().push(node);
        }
        groups.into_iter().collect()
    };

    // Cluster sizes, then a grid: columns are as wide as their widest
    // cluster, rows as tall as their tallest.
    let cluster_w = SVG_NODE_W + 2.0 * SVG_CLUSTER_PAD;
    let cluster_h = |count: usize| {
        SVG_CLUSTER_HEADER
            + count as f64 * SVG_NODE_H
            + count.saturating_sub(1) as f64 * SVG_NODE_GAP
            + 2.0 * SVG_CLUSTER_PAD
    };
    let columns = if packages.is_empty() {
        1
    } else {
        ((packages.len() as f64).sqrt().ceil() as usize)
            .max(1)
            .min(SVG_MAX_COLUMNS)
            .min(packages.len())
    };
    let rows = packages.len().div_ceil(columns).max(1);
    let mut column_w = vec![0.0f64; columns];
    let mut row_h = vec![0.0f64; rows];
    for (index, (_, classes)) in packages.iter().enumerate() {
        let column = index % columns;
        let row = index / columns;
        column_w[column] = column_w[column].max(cluster_w);
        row_h[row] = row_h[row].max(cluster_h(classes.len()));
    }
    let width = SVG_MARGIN * 2.0
        + column_w.iter().sum::<f64>()
        + SVG_CLUSTER_GAP * (columns.saturating_sub(1)) as f64;
    let height = SVG_TOP
        + row_h.iter().sum::<f64>()
        + SVG_CLUSTER_GAP * (rows.saturating_sub(1)) as f64
        + SVG_MARGIN;

    // Cluster origins and node boxes.
    let mut cluster_pos = Vec::with_capacity(packages.len());
    let mut node_box: std::collections::HashMap<&str, (f64, f64)> = std::collections::HashMap::new();
    let mut y = SVG_TOP;
    for row in 0..rows {
        let mut x = SVG_MARGIN;
        for column in 0..columns {
            let index = row * columns + column;
            if let Some((_, classes)) = packages.get(index) {
                cluster_pos.push((x, y));
                for (offset, class) in classes.iter().enumerate() {
                    let node_y = y + SVG_CLUSTER_HEADER
                        + offset as f64 * (SVG_NODE_H + SVG_NODE_GAP);
                    node_box.insert(class, (x + SVG_CLUSTER_PAD, node_y));
                }
            }
            x += column_w[column] + SVG_CLUSTER_GAP;
        }
        y += row_h[row] + SVG_CLUSTER_GAP;
    }

    let mut out = String::new();
    let _ = writeln!(out, "<?xml version=\"1.0\" encoding=\"UTF-8\"?>");
    let _ = writeln!(
        out,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"{height}\" viewBox=\"0 0 {width} {height}\">"
    );
    out.push_str("  <defs>\n");
    out.push_str("    <marker id=\"arrow-extends\" viewBox=\"0 0 10 10\" refX=\"9\" refY=\"5\" markerWidth=\"6\" markerHeight=\"6\" orient=\"auto-start-reverse\"><path d=\"M 0 0 L 10 5 L 0 10 z\" fill=\"#111111\"/></marker>\n");
    out.push_str("    <marker id=\"arrow-implements\" viewBox=\"0 0 10 10\" refX=\"9\" refY=\"5\" markerWidth=\"6\" markerHeight=\"6\" orient=\"auto-start-reverse\"><path d=\"M 0 0 L 10 5 L 0 10 z\" fill=\"#7a3e00\"/></marker>\n");
    out.push_str("    <marker id=\"arrow-references\" viewBox=\"0 0 10 10\" refX=\"9\" refY=\"5\" markerWidth=\"6\" markerHeight=\"6\" orient=\"auto-start-reverse\"><path d=\"M 0 0 L 10 5 L 0 10 z\" fill=\"#777777\"/></marker>\n");
    out.push_str("    <marker id=\"arrow-calls\" viewBox=\"0 0 10 10\" refX=\"9\" refY=\"5\" markerWidth=\"6\" markerHeight=\"6\" orient=\"auto-start-reverse\"><path d=\"M 0 0 L 10 5 L 0 10 z\" fill=\"#1f4e9c\"/></marker>\n");
    out.push_str("  </defs>\n");
    out.push_str("  <style>\n");
    out.push_str("    .node { fill: #ffffff; stroke: #555555; stroke-width: 1; }\n");
    out.push_str("    .label { font-family: Consolas, Menlo, monospace; font-size: 11px; fill: #111111; }\n");
    out.push_str("    .cluster { stroke: #999999; stroke-width: 1; stroke-dasharray: 4 3; }\n");
    out.push_str("    .cluster-label { font-family: Consolas, Menlo, monospace; font-size: 12px; font-weight: bold; fill: #333333; }\n");
    out.push_str("    .title { font-family: Consolas, Menlo, monospace; font-size: 14px; fill: #111111; }\n");
    out.push_str("    .note { font-family: Consolas, Menlo, monospace; font-size: 11px; fill: #777777; }\n");
    out.push_str("    .edge-extends { stroke: #111111; stroke-width: 1.2; }\n");
    out.push_str("    .edge-implements { stroke: #7a3e00; stroke-width: 1.2; stroke-dasharray: 5 3; }\n");
    out.push_str("    .edge-references { stroke: #777777; stroke-width: 1; stroke-dasharray: 2 3; }\n");
    out.push_str("    .edge-calls { stroke: #1f4e9c; stroke-width: 1.6; }\n");
    out.push_str("  </style>\n");
    let _ = writeln!(
        out,
        "  <text class=\"title\" x=\"{SVG_MARGIN}\" y=\"24\">class graph: {} classes, {} edges</text>",
        view.nodes.len(),
        view.edges.len()
    );
    if view.truncated() {
        let _ = writeln!(
            out,
            "  <text class=\"note\" x=\"{SVG_MARGIN}\" y=\"40\">{}</text>",
            xml_escape(&view.truncation_note())
        );
    }

    // Edges first so nodes sit on top of their ends.
    for edge in &view.edges {
        let (Some(&(from_x, from_y)), Some(&(to_x, to_y))) = (
            node_box.get(edge.from.as_str()),
            node_box.get(edge.to.as_str()),
        ) else {
            continue;
        };
        let x1 = from_x + SVG_NODE_W / 2.0;
        let y1 = from_y + SVG_NODE_H / 2.0;
        let x2 = to_x + SVG_NODE_W / 2.0;
        let y2 = to_y + SVG_NODE_H / 2.0;
        let _ = writeln!(
            out,
            "  <line class=\"{}\" x1=\"{x1}\" y1=\"{y1}\" x2=\"{x2}\" y2=\"{y2}\" marker-end=\"url(#arrow-{})\"/>",
            edge_class(edge.kind),
            edge.kind.as_str()
        );
    }

    for (index, (package, classes)) in packages.iter().enumerate() {
        let (x, y) = cluster_pos[index];
        let h = cluster_h(classes.len());
        let _ = writeln!(
            out,
            "  <rect class=\"cluster\" x=\"{x}\" y=\"{y}\" width=\"{cluster_w}\" height=\"{h}\" rx=\"6\" fill=\"{}\"/>",
            SVG_PALETTE[index % SVG_PALETTE.len()]
        );
        let _ = writeln!(
            out,
            "  <text class=\"cluster-label\" x=\"{}\" y=\"{}\">{}</text>",
            x + SVG_CLUSTER_PAD,
            y + 17.0,
            xml_escape(package_label(package))
        );
        for class in classes {
            let (node_x, node_y) = node_box[class];
            let short = simple_name(class);
            let label = if short.chars().count() > 30 {
                let mut clipped: String = short.chars().take(27).collect();
                clipped.push_str("...");
                clipped
            } else {
                short.to_string()
            };
            let _ = writeln!(
                out,
                "  <rect class=\"node\" x=\"{node_x}\" y=\"{node_y}\" width=\"{SVG_NODE_W}\" height=\"{SVG_NODE_H}\" rx=\"4\">"
            );
            let _ = writeln!(out, "    <title>{}</title>", xml_escape(class));
            out.push_str("  </rect>\n");
            let _ = writeln!(
                out,
                "  <text class=\"label\" x=\"{}\" y=\"{}\">{}</text>",
                node_x + 8.0,
                node_y + 17.0,
                xml_escape(&label)
            );
        }
    }

    out.push_str("</svg>\n");
    out
}

// ---------------------------------------------------------------- tests

#[cfg(test)]
mod tests {
    use super::*;
    use crate::classfile::{ACC_ABSTRACT, ACC_INTERFACE, ACC_PUBLIC};
    use std::fs;
    use std::path::Path;

    /// Minimal class-file assembler: only what the graph needs (methods and
    /// member refs), with forward-resolving pool indices like the real format.
    struct TestClass {
        pool: Vec<Vec<u8>>,
        methods: Vec<(u16, u16)>,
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
            let mut entry = vec![1u8];
            entry.extend_from_slice(&(text.len() as u16).to_be_bytes());
            entry.extend_from_slice(text.as_bytes());
            self.entry(entry)
        }

        fn class(&mut self, internal: &str) -> u16 {
            let name = self.utf8(internal);
            let mut entry = vec![7u8];
            entry.extend_from_slice(&name.to_be_bytes());
            self.entry(entry)
        }

        fn name_and_type(&mut self, name: &str, descriptor: &str) -> u16 {
            let name = self.utf8(name);
            let descriptor = self.utf8(descriptor);
            let mut entry = vec![12u8];
            entry.extend_from_slice(&name.to_be_bytes());
            entry.extend_from_slice(&descriptor.to_be_bytes());
            self.entry(entry)
        }

        fn method_ref(&mut self, class: &str, name: &str, descriptor: &str) -> u16 {
            let class = self.class(class);
            let nat = self.name_and_type(name, descriptor);
            let mut entry = vec![10u8];
            entry.extend_from_slice(&class.to_be_bytes());
            entry.extend_from_slice(&nat.to_be_bytes());
            self.entry(entry)
        }

        fn method(mut self, name: &str, descriptor: &str) -> Self {
            let name = self.utf8(name);
            let descriptor = self.utf8(descriptor);
            self.methods.push((name, descriptor));
            self
        }

        fn build(
            mut self,
            access: u16,
            internal_name: &str,
            super_internal: Option<&str>,
            interfaces: &[&str],
        ) -> Vec<u8> {
            let this = self.class(internal_name);
            let super_index = super_internal.map(|name| self.class(name)).unwrap_or(0);
            let interface_indices: Vec<u16> =
                interfaces.iter().map(|name| self.class(name)).collect();

            let mut out = Vec::new();
            out.extend_from_slice(&0xCAFE_BABEu32.to_be_bytes());
            out.extend_from_slice(&0u16.to_be_bytes());
            out.extend_from_slice(&52u16.to_be_bytes());
            out.extend_from_slice(&((self.pool.len() + 1) as u16).to_be_bytes());
            for entry in &self.pool {
                out.extend_from_slice(entry);
            }
            out.extend_from_slice(&access.to_be_bytes());
            out.extend_from_slice(&this.to_be_bytes());
            out.extend_from_slice(&super_index.to_be_bytes());
            out.extend_from_slice(&(interface_indices.len() as u16).to_be_bytes());
            for index in &interface_indices {
                out.extend_from_slice(&index.to_be_bytes());
            }
            out.extend_from_slice(&0u16.to_be_bytes()); // fields
            out.extend_from_slice(&(self.methods.len() as u16).to_be_bytes());
            for (name, descriptor) in &self.methods {
                out.extend_from_slice(&ACC_PUBLIC.to_be_bytes());
                out.extend_from_slice(&name.to_be_bytes());
                out.extend_from_slice(&descriptor.to_be_bytes());
                out.extend_from_slice(&0u16.to_be_bytes()); // attributes
            }
            out.extend_from_slice(&0u16.to_be_bytes()); // class attributes
            out
        }
    }

    fn args(raw: &[&str]) -> Vec<String> {
        raw.iter().map(|value| value.to_string()).collect()
    }

    fn write(root: &Path, relative: &str, bytes: &[u8]) {
        let path = root.join(relative);
        fs::create_dir_all(path.parent().expect("parent")).expect("temp dir");
        fs::write(path, bytes).expect("write class");
    }

    /// Four classes: a.Base, a.Marker, a.Child (extends Base, implements
    /// Marker, method go), a.Caller (calls Child.go).
    fn synthetic_dir(tag: &str) -> PathBuf {
        let root =
            std::env::temp_dir().join(format!("ojbs-graph-cli-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("temp dir");

        let base = TestClass::new()
            .method("run", "()V")
            .build(ACC_PUBLIC, "a/Base", Some("java/lang/Object"), &[]);
        let marker = TestClass::new().build(
            ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
            "a/Marker",
            Some("java/lang/Object"),
            &[],
        );
        let child = TestClass::new()
            .method("go", "()V")
            .build(ACC_PUBLIC, "a/Child", Some("a/Base"), &["a/Marker"]);
        let mut caller_builder = TestClass::new();
        caller_builder.method_ref("a/Child", "go", "()V");
        let caller = caller_builder.build(ACC_PUBLIC, "a/Caller", Some("java/lang/Object"), &[]);

        write(&root, "Base.class", &base);
        write(&root, "nested/Marker.class", &marker);
        write(&root, "nested/deeper/Child.class", &child);
        write(&root, "Caller.class", &caller);
        root
    }

    fn options(dir: &Path, query: &str, name: Option<&str>, json: bool) -> Options {
        let mut raw = vec![
            "--dir".to_string(),
            dir.display().to_string(),
            "--query".to_string(),
            query.to_string(),
        ];
        if let Some(name) = name {
            raw.push("--name".to_string());
            raw.push(name.to_string());
        }
        if json {
            raw.push("--json".to_string());
        }
        parse(&raw).expect("options parse")
    }

    #[test]
    fn parses_every_query_kind() {
        let cases = [
            ("stats", None),
            ("subclasses", Some("a.Base")),
            ("referrers", Some("a.Base")),
            ("chain", Some("a.Child")),
            ("methods", Some("run")),
            ("path", Some("a.Caller a.Base")),
            ("find-method", Some("go ()V")),
        ];
        for (kind, name) in cases {
            let mut raw = args(&["--dir", "classes", "--query", kind]);
            if let Some(name) = name {
                raw.push("--name".to_string());
                raw.extend(name.split_whitespace().map(str::to_string));
            }
            let parsed = parse(&raw).expect("parse");
            assert_eq!(parsed.query.as_str(), kind);
            assert_eq!(parsed.name.as_deref(), name);
            assert!(!parsed.json);
        }

        // One quoted token and several tokens are the same name.
        let quoted = parse(&args(&[
            "--dir",
            "classes",
            "--query",
            "path",
            "--name",
            "a.Caller a.Base",
        ]))
        .expect("quoted parse");
        let split = parse(&args(&[
            "--dir",
            "classes",
            "--query",
            "path",
            "--name",
            "a.Caller",
            "a.Base",
        ]))
        .expect("split parse");
        assert_eq!(quoted, split);
    }

    #[test]
    fn defaults_are_stats_and_bounded() {
        let parsed = parse(&args(&["--dir", "classes"])).expect("parse");
        assert_eq!(parsed.query, Query::Stats);
        assert_eq!(parsed.max, DEFAULT_MAX_CLASSES);
        assert!(!parsed.json);

        let capped = parse(&args(&["--dir", "classes", "--max", "999999"])).expect("parse");
        assert_eq!(capped.max, MAX_CLASSES);

        let json = parse(&args(&["--dir", "classes", "--json"])).expect("parse");
        assert!(json.json);
    }

    #[test]
    fn rejects_bad_arguments() {
        assert_eq!(
            parse(&args(&[])).expect_err("missing dir"),
            "graph needs --dir DIR"
        );
        assert!(parse(&args(&["--dir", "d", "--query", "bogus"]))
            .expect_err("bad query")
            .contains("unknown query"));
        assert!(
            parse(&args(&["--dir", "d", "--query", "subclasses"]))
                .expect_err("missing name")
                .contains("needs --name")
        );
        assert!(parse(&args(&["--dir", "d", "--max", "many"]))
            .expect_err("bad max")
            .contains("--max needs a number"));
        assert!(
            parse(&args(&["--dir", "d", "--query", "path", "--name", "only"]))
                .expect_err("one path name")
                .contains("two names")
        );
        assert!(parse(&args(&["--dir", "d", "--name"]))
            .expect_err("empty name")
            .contains("--name needs a value"));
        assert!(parse(&args(&["--dir", "d", "--bogus"]))
            .expect_err("unknown flag")
            .contains("unknown graph argument"));
    }

    #[test]
    fn missing_dir_is_a_clean_error() {
        let dir = std::env::temp_dir().join(format!(
            "ojbs-graph-cli-missing-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        let parsed = parse(&args(&["--dir", &dir.display().to_string()])).expect("parse");
        let error = load(&parsed).expect_err("missing dir");
        assert!(error.contains(&dir.display().to_string()), "{error}");
    }

    #[test]
    fn json_shape_for_stats_and_every_query() {
        let dir = synthetic_dir("json");
        let graph = ClassGraph::load_dir(&dir).expect("graph loads");

        let cases = [
            (
                "stats",
                None,
                "{\"query\":\"stats\",\"stats\":{\"classes\":4,\"edges\":6,\"strings\":5,\"extends\":4,\"implements\":1,\"references\":0,\"calls\":1,\"cycles\":0,\"isolated\":0}}\n",
            ),
            (
                "subclasses",
                Some("a.Base"),
                "{\"query\":\"subclasses\",\"target\":\"a.Base\",\"matches\":[\"a.Child\"]}\n",
            ),
            (
                "referrers",
                Some("a.Base"),
                "{\"query\":\"referrers\",\"target\":\"a.Base\",\"matches\":[\"a.Child\"]}\n",
            ),
            (
                "chain",
                Some("a.Child"),
                "{\"query\":\"chain\",\"target\":\"a.Child\",\"matches\":[\"a.Base\",\"java.lang.Object\"]}\n",
            ),
            (
                "methods",
                Some("run"),
                "{\"query\":\"methods\",\"target\":\"run\",\"matches\":[{\"class\":\"a.Base\",\"method\":\"run\",\"descriptor\":\"()V\"}]}\n",
            ),
            (
                "path",
                Some("a.Caller a.Base"),
                "{\"query\":\"path\",\"from\":\"a.Caller\",\"to\":\"a.Base\",\"path\":[\"a.Caller\",\"a.Child\",\"a.Base\"]}\n",
            ),
            (
                "find-method",
                Some("go ()V"),
                "{\"query\":\"find-method\",\"target\":\"go ()V\",\"matches\":[\"a.Child\"]}\n",
            ),
        ];
        for (query, name, expected) in cases {
            let text = render(&options(&dir, query, name, true), &graph).expect("render");
            assert_eq!(text, expected, "query {query}");
        }

        // An unreachable pair renders JSON null rather than a missing key.
        let text = render(&options(&dir, "path", Some("a.Base a.Child"), true), &graph)
            .expect("render");
        assert_eq!(
            text,
            "{\"query\":\"path\",\"from\":\"a.Base\",\"to\":\"a.Child\",\"path\":null}\n"
        );

        fs::remove_dir_all(&dir).expect("cleanup");
    }

    #[test]
    fn human_output_is_aligned_tables() {
        let dir = synthetic_dir("human");
        let graph = ClassGraph::load_dir(&dir).expect("graph loads");

        let stats = render(&options(&dir, "stats", None, false), &graph).expect("render");
        assert!(stats.starts_with(&format!("graph       {}\n", dir.display())));
        assert!(stats.contains("classes     4\n"));
        assert!(stats.contains("implements  1\n"));

        let subclasses =
            render(&options(&dir, "subclasses", Some("a.Base"), false), &graph).expect("render");
        assert_eq!(
            subclasses,
            "query       subclasses\ntarget      a.Base\nmatches     1\n  a.Child\n"
        );

        let methods =
            render(&options(&dir, "methods", Some("run"), false), &graph).expect("render");
        assert_eq!(
            methods,
            "query       methods\ntarget      run\nmatches     1\n  a.Base  run  ()V\n"
        );

        let path = render(&options(&dir, "path", Some("a.Caller a.Base"), false), &graph)
            .expect("render");
        assert_eq!(
            path,
            "query       path\nfrom        a.Caller\nto          a.Base\nhops        2\n  a.Caller\n  a.Child\n  a.Base\n"
        );

        fs::remove_dir_all(&dir).expect("cleanup");
    }

    #[test]
    fn render_rejects_a_malformed_path_name() {
        let dir = synthetic_dir("bad-path");
        let graph = ClassGraph::load_dir(&dir).expect("graph loads");
        let mut parsed = options(&dir, "path", Some("a.Base a.Child"), false);
        parsed.name = Some("a.Base".to_string());
        assert!(render(&parsed, &graph).expect_err("one name").contains("two names"));
        fs::remove_dir_all(&dir).expect("cleanup");
    }

    /// Three packages plus an isolated class, for export tests.
    fn clustered_dir(tag: &str) -> PathBuf {
        let root =
            std::env::temp_dir().join(format!("ojbs-graph-export-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("temp dir");

        let parent = TestClass::new().build(ACC_PUBLIC, "p/Parent", Some("java/lang/Object"), &[]);
        let child = TestClass::new().build(ACC_PUBLIC, "p/Child", Some("p/Parent"), &[]);
        let other = TestClass::new().build(ACC_PUBLIC, "q/Other", Some("p/Parent"), &[]);
        let lonely = TestClass::new().build(ACC_PUBLIC, "r/Lonely", None, &[]);

        write(&root, "p/Parent.class", &parent);
        write(&root, "p/Child.class", &child);
        write(&root, "q/Other.class", &other);
        write(&root, "r/Lonely.class", &lonely);
        root
    }

    #[test]
    fn parses_export_and_focus_flags() {
        let dot = parse(&args(&["--dir", "classes", "--dot"])).expect("dot");
        assert_eq!(dot.export, Some(Export::Dot));
        assert_eq!(dot.query, Query::Stats);
        assert_eq!(dot.hops, DEFAULT_FOCUS_HOPS);

        let focused =
            parse(&args(&["--dir", "classes", "--focus", "a.B", "--hops", "3", "--svg"]))
                .expect("svg");
        assert_eq!(focused.focus.as_deref(), Some("a.B"));
        assert_eq!(focused.name.as_deref(), Some("a.B"));
        assert_eq!(focused.hops, 3);
        assert_eq!(focused.export, Some(Export::Svg));

        // --focus on its own is the focus query.
        let plain = parse(&args(&["--dir", "classes", "--focus", "a.B"])).expect("focus");
        assert_eq!(plain.query, Query::Focus);
        assert_eq!(plain.name.as_deref(), Some("a.B"));

        // Hop count is capped, not an error.
        let capped =
            parse(&args(&["--dir", "classes", "--focus", "a.B", "--hops", "999"])).expect("capped");
        assert_eq!(capped.hops, MAX_FOCUS_HOPS);
    }

    #[test]
    fn rejects_bad_export_arguments() {
        for (raw, expected) in [
            (vec!["--dir", "d", "--dot", "--svg"], "exclusive"),
            (vec!["--dir", "d", "--dot", "--query", "stats"], "drop --query"),
            (vec!["--dir", "d", "--svg", "--json"], "does not apply"),
            (vec!["--dir", "d", "--hops", "2"], "--hops needs --focus"),
            (vec!["--dir", "d", "--focus"], "--focus needs"),
            (vec!["--dir", "d", "--focus", "a.B", "--hops", "many"], "--hops needs a number"),
            (vec!["--dir", "d", "--focus", "a.B", "--query", "stats"], "does not apply"),
        ] {
            let error = parse(&args(&raw)).expect_err(&format!("{raw:?}"));
            assert!(error.contains(expected), "{raw:?}: {error}");
        }
    }

    #[test]
    fn focus_query_limits_by_depth() {
        let dir = synthetic_dir("focus-depth");
        let graph = ClassGraph::load_dir(&dir).expect("graph loads");

        let zero = parse(&args(&[
            "--dir",
            &dir.display().to_string(),
            "--focus",
            "a.Child",
            "--hops",
            "0",
        ]))
        .expect("parse");
        let text = render(&zero, &graph).expect("render");
        assert_eq!(
            text,
            "query       focus\ntarget      a.Child\nhops        0\nclasses     1\nedges       0\n  a.Child\n"
        );

        let one = parse(&args(&[
            "--dir",
            &dir.display().to_string(),
            "--focus",
            "a.Child",
            "--hops",
            "1",
        ]))
        .expect("parse");
        let text = render(&one, &graph).expect("render");
        assert_eq!(
            text,
            "query       focus\ntarget      a.Child\nhops        1\nclasses     4\nedges       3\n  a.Base\n  a.Caller\n  a.Child\n  a.Marker\n"
        );

        // With --svg the same focus view is exported, and a missing centre is
        // a clean error rather than an empty drawing.
        let svg = parse(&args(&[
            "--dir",
            &dir.display().to_string(),
            "--focus",
            "a.Child",
            "--hops",
            "1",
            "--svg",
        ]))
        .expect("parse");
        let text = render(&svg, &graph).expect("render");
        assert!(text.contains("a.Base"), "focus export keeps neighbours");
        assert!(text.contains("a.Marker"), "focus export keeps neighbours");

        let missing = parse(&args(&[
            "--dir",
            &dir.display().to_string(),
            "--focus",
            "a.Nope",
            "--dot",
        ]))
        .expect("parse");
        assert!(render(&missing, &graph)
            .expect_err("missing focus")
            .contains("not in the graph"));

        fs::remove_dir_all(&dir).expect("cleanup");
    }

    #[test]
    fn dot_golden_for_synthetic_graph() {
        let dir = clustered_dir("dot");
        let graph = ClassGraph::load_dir(&dir).expect("graph loads");
        let parsed = parse(&args(&["--dir", &dir.display().to_string(), "--dot"])).expect("parse");
        let dot = render(&parsed, &graph).expect("render");
        let expected = "\
digraph class_graph {
  rankdir=TB;
  node [shape=box, style=rounded, fontname=\"Helvetica\"];
  edge [fontname=\"Helvetica\", fontsize=9];
  subgraph cluster_0 {
    label=\"p\";
    style=dashed;
    \"p.Child\";
    \"p.Parent\";
  }
  subgraph cluster_1 {
    label=\"q\";
    style=dashed;
    \"q.Other\";
  }
  subgraph cluster_2 {
    label=\"r\";
    style=dashed;
    \"r.Lonely\";
  }
  \"p.Child\" -> \"p.Parent\" [label=\"extends\", style=solid, color=\"#111111\"];
  \"q.Other\" -> \"p.Parent\" [label=\"extends\", style=solid, color=\"#111111\"];
}
";
        assert_eq!(dot, expected);
        // Deterministic: a second render is byte identical.
        assert_eq!(render(&parsed, &graph).expect("again"), dot);
        fs::remove_dir_all(&dir).expect("cleanup");
    }

    #[test]
    fn svg_is_self_contained_and_deterministic() {
        let dir = clustered_dir("svg");
        let graph = ClassGraph::load_dir(&dir).expect("graph loads");
        let parsed = parse(&args(&["--dir", &dir.display().to_string(), "--svg"])).expect("parse");
        let svg = render(&parsed, &graph).expect("render");
        // Golden: exact layout, one package cluster per package, edges only
        // between loaded classes.
        assert_eq!(svg, include_str!("../tests/golden/svg_synthetic.svg"));
        assert!(svg.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\""));
        assert!(svg.ends_with("</svg>\n"));
        // Self-contained: the XML namespace is the only URL, no linked assets.
        assert_eq!(svg.matches("http").count(), 1);
        assert!(!svg.contains("<image"));
        assert_eq!(render(&parsed, &graph).expect("again"), svg);
        fs::remove_dir_all(&dir).expect("cleanup");
    }

    #[test]
    fn export_view_is_capped_and_sorted() {
        let nodes: Vec<String> = (0..MAX_EXPORT_NODES + 8)
            .map(|index| format!("c.C{index:04}"))
            .collect();
        let sub = SubGraph {
            center: None,
            nodes: nodes.clone(),
            edges: vec![SubEdge {
                from: nodes[0].clone(),
                to: nodes[1].clone(),
                kind: EdgeKind::Extends,
            }],
        };
        let view = export_view(&sub);
        assert_eq!(view.nodes.len(), MAX_EXPORT_NODES);
        assert_eq!(view.total_nodes, MAX_EXPORT_NODES + 8);
        assert_eq!(view.edges.len(), 1);
        assert!(view.truncated());
        assert!(render_dot(&sub).contains("// truncated: showing 512 of 520 classes"));
        assert!(render_svg(&sub).contains("showing 512 of 520 classes"));
    }

    #[test]
    fn cycles_and_isolated_show_up_in_stats() {
        let root = std::env::temp_dir().join(format!("ojbs-graph-cycles-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("temp dir");
        let a = TestClass::new().build(ACC_PUBLIC, "cyc/A", Some("cyc/B"), &[]);
        let b = TestClass::new().build(ACC_PUBLIC, "cyc/B", Some("cyc/A"), &[]);
        let c = TestClass::new().build(ACC_PUBLIC, "cyc/C", Some("cyc/A"), &[]);
        let lonely = TestClass::new().build(ACC_PUBLIC, "iso/Lonely", None, &[]);
        write(&root, "A.class", &a);
        write(&root, "B.class", &b);
        write(&root, "C.class", &c);
        write(&root, "Lonely.class", &lonely);

        let graph = ClassGraph::load_dir(&root).expect("graph loads");
        let stats = render(&options(&root, "stats", None, false), &graph).expect("stats");
        assert!(stats.contains("cycles      1\n"), "{stats}");
        assert!(stats.contains("isolated    1\n"), "{stats}");

        let cycles = render(&options(&root, "cycles", None, false), &graph).expect("cycles");
        assert_eq!(cycles, "query       cycles\ncycles      1\n  cyc.A cyc.B\n");

        let json = render(&options(&root, "cycles", None, true), &graph).expect("json");
        assert_eq!(json, "{\"query\":\"cycles\",\"cycles\":[[\"cyc.A\",\"cyc.B\"]]}\n");
        fs::remove_dir_all(&root).expect("cleanup");
    }
}
