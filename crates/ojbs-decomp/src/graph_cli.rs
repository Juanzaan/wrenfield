//! `graph` subcommand: query a [`ClassGraph`] from the command line.
//!
//! ```text
//! ojbs-decomp graph --dir DIR [--max N] [--query KIND] [--name NAME] [--json]
//! ```
//!
//! `--query` is one of `stats`, `subclasses`, `referrers`, `chain`, `methods`,
//! `path`, `find-method`. `--name` takes one name, or two space-separated names
//! for `path`, or a method name with an optional descriptor for `find-method`.
//!
//! The graph is loaded once per invocation through
//! [`ClassGraph::load_dir_capped`], so `--max` bounds the walk (default
//! [`DEFAULT_MAX_CLASSES`], never above [`MAX_CLASSES`]). Human output uses the
//! same aligned-column style as `stat`; `--json` emits one compact object with
//! a fixed key order and class names rather than interned ids.

use std::path::PathBuf;

use crate::class_graph::{ClassGraph, MAX_CLASSES};
use crate::emit::json_escape;

/// Class ceiling when `--max` is not given.
pub const DEFAULT_MAX_CLASSES: usize = 20_000;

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
            other => Err(format!(
                "unknown query {other:?} (expected stats, subclasses, referrers, chain, methods, path or find-method)"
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
        }
    }

    fn needs_name(self) -> bool {
        !matches!(self, Query::Stats)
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
            "--json" => json = true,
            other => return Err(format!("unknown graph argument {other:?}")),
        }
        index += 1;
    }

    let dir = dir.ok_or_else(|| "graph needs --dir DIR".to_string())?;
    let query = query.unwrap_or(Query::Stats);
    let max = max.unwrap_or(DEFAULT_MAX_CLASSES).min(MAX_CLASSES);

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

/// Renders the query result as either the aligned table or one JSON object.
pub fn render(options: &Options, graph: &ClassGraph) -> Result<String, String> {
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
                    ]),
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
                "{\"query\":\"stats\",\"stats\":{\"classes\":4,\"edges\":6,\"strings\":5,\"extends\":4,\"implements\":1,\"references\":0,\"calls\":1}}\n",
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
}
