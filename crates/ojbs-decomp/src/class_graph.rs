//! Class dependency graph over parsed class files.
//!
//! The RE desks work on jars with tens of thousands of obfuscated classes. This
//! module turns a pile of `.class` files into one queryable graph: who extends
//! whom, who implements which interface, who references a type, who calls a
//! method. Nodes are classes; edges are interned `(target, kind)` pairs.
//!
//! # Edges
//!
//! Every class contributes:
//!
//! - `Extends` for its super class, `Implements` for each interface.
//! - `References` for every `Class` entry in the constant pool (array class
//!   entries are unwrapped to the element types they name).
//! - `Calls` for every `Methodref` / `InterfaceMethodref`, `References` for
//!   every `Fieldref`.
//! - `References` for every class named inside a field or method descriptor,
//!   both of referenced members and of members the class declares itself.
//!
//! Self edges are dropped, and a bare `Class` entry does not duplicate a
//! stronger edge to the same target from the same class.
//!
//! # Memory
//!
//! The parser's [`crate::classfile::ConstantPool`] is opaque by design (only
//! index-based accessors), so the graph re-reads the pool header from the same
//! bytes to find cross-references. That walk is bounded by [`Reader`] and only
//! ever runs on bytes that already parsed.
//!
//! Edge endpoints are [`StringId`]s into one interner: each distinct name is
//! stored once, and an edge is twelve bytes (`NodeId`, `StringId`, kind) no
//! matter how long the name is or how many edges point at it. Class names are
//! interned too, so the name index is a `u32` key, not a second copy of every
//! string. Nothing is cloned per edge; query results clone names only for the
//! rows they return.
//!
//! # Limits
//!
//! [`MAX_CLASSES`], [`MAX_EDGES`] and [`MAX_STRING`] bound a hostile or
//! accidental input. Exceeding one is a typed [`GraphError`], never a resize
//! or a hang. Edge dedup happens per class before the cap is charged, so the
//! cap counts distinct edges rather than repeated descriptor mentions.

use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::classfile::{decode_modified_utf8, ClassFile, Reader, ACC_INTERFACE};

// ---------------------------------------------------------------- limits

/// Most classes a single graph will hold.
pub const MAX_CLASSES: usize = 65_536;
/// Most edges a single graph will hold, after per-class deduplication.
pub const MAX_EDGES: usize = 2_000_000;
/// Longest name, descriptor or edge endpoint the graph will store.
pub const MAX_STRING: usize = 4_096;
/// Most hops a focus query walks from its centre class.
pub const MAX_FOCUS_HOPS: usize = 16;

// ---------------------------------------------------------------- errors

/// Everything that can go wrong while building a graph.
#[derive(Debug)]
pub enum GraphError {
    /// A file or directory could not be read.
    Io { path: String, source: io::Error },
    /// A class file did not parse, or its pool could not be walked.
    Class { class: String, message: String },
    /// The graph already holds [`MAX_CLASSES`] classes.
    TooManyClasses { limit: usize },
    /// The graph already holds [`MAX_EDGES`] edges.
    TooManyEdges { limit: usize },
    /// A name exceeded [`MAX_STRING`].
    StringTooLong { len: usize, limit: usize },
}

impl fmt::Display for GraphError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GraphError::Io { path, source } => write!(f, "{path}: {source}"),
            GraphError::Class { class, message } => write!(f, "{class}: {message}"),
            GraphError::TooManyClasses { limit } => {
                write!(f, "class graph is full: limit is {limit} classes")
            }
            GraphError::TooManyEdges { limit } => {
                write!(f, "class graph is full: limit is {limit} edges")
            }
            GraphError::StringTooLong { len, limit } => {
                write!(f, "class graph string is {len} bytes, limit is {limit}")
            }
        }
    }
}

impl std::error::Error for GraphError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            GraphError::Io { source, .. } => Some(source),
            _ => None,
        }
    }
}

fn io_error(path: &Path, source: io::Error) -> GraphError {
    GraphError::Io {
        path: path.display().to_string(),
        source,
    }
}

// ---------------------------------------------------------------- model

/// How one class relates to another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EdgeKind {
    Extends,
    Implements,
    References,
    Calls,
}

impl EdgeKind {
    pub fn as_str(self) -> &'static str {
        match self {
            EdgeKind::Extends => "extends",
            EdgeKind::Implements => "implements",
            EdgeKind::References => "references",
            EdgeKind::Calls => "calls",
        }
    }
}

/// One class in the graph.
///
/// Names are source-style (`a.b.C`), the same form [`ClassFile`] produces.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassNode {
    pub name: String,
    pub super_name: Option<String>,
    pub interfaces: Vec<String>,
    pub is_interface: bool,
    /// `(name, descriptor)` in class-file order.
    pub methods: Vec<(String, String)>,
    /// `(name, descriptor)` in class-file order.
    pub fields: Vec<(String, String)>,
}

/// A borrowed view of one edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EdgeRef<'a> {
    pub from: &'a str,
    pub to: &'a str,
    pub kind: EdgeKind,
}

/// Counts for a built graph.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GraphStats {
    pub classes: usize,
    pub edges: usize,
    pub strings: usize,
    pub extends: usize,
    pub implements: usize,
    pub references: usize,
    pub calls: usize,
    /// Strongly connected components that contain a cycle.
    pub cycles: usize,
    /// Classes that sit in at least one cycle.
    pub cycle_nodes: usize,
    /// Classes with no edge in or out.
    pub isolated: usize,
}

/// A node/edge slice of a graph: the whole graph, or one focus neighbourhood.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SubGraph {
    /// Focus centre, when the slice came from [`ClassGraph::focus`].
    pub center: Option<String>,
    /// Class names, sorted.
    pub nodes: Vec<String>,
    /// Edges whose two ends are both in `nodes`, sorted.
    pub edges: Vec<SubEdge>,
}

impl SubGraph {
    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    pub fn edge_count(&self) -> usize {
        self.edges.len()
    }

    /// `(package, classes)` groups in package order. The default package is
    /// the empty string.
    pub fn packages(&self) -> Vec<(String, Vec<&str>)> {
        let mut groups: BTreeMap<String, Vec<&str>> = BTreeMap::new();
        for node in &self.nodes {
            let package = match node.rfind('.') {
                Some(index) => &node[..index],
                None => "",
            };
            groups.entry(package.to_string()).or_default().push(node);
        }
        groups.into_iter().collect()
    }
}

/// One edge of a [`SubGraph`], owned so the slice can outlive a query borrow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubEdge {
    pub from: String,
    pub to: String,
    pub kind: EdgeKind,
}

// ---------------------------------------------------------------- interned ids

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct StringId(u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct NodeId(u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct StoredEdge {
    from: NodeId,
    to: StringId,
    kind: EdgeKind,
}

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for &byte in bytes {
        hash ^= byte as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// One owned copy of every distinct string, indexed by a hash bucket list.
/// Buckets keep collisions explicit: equality against the stored string is
/// always checked, so a collision costs a comparison, never a wrong answer.
#[derive(Debug, Default)]
struct Interner {
    strings: Vec<String>,
    buckets: HashMap<u64, Vec<StringId>>,
}

impl Interner {
    fn intern(&mut self, text: &str) -> Result<StringId, GraphError> {
        check_string(text)?;
        let hash = fnv1a(text.as_bytes());
        if let Some(bucket) = self.buckets.get(&hash) {
            for &id in bucket {
                if self.strings[id.0 as usize] == text {
                    return Ok(id);
                }
            }
        }
        let id = StringId(self.strings.len() as u32);
        self.strings.push(text.to_string());
        self.buckets.entry(hash).or_default().push(id);
        Ok(id)
    }

    fn lookup(&self, text: &str) -> Option<StringId> {
        let bucket = self.buckets.get(&fnv1a(text.as_bytes()))?;
        bucket
            .iter()
            .copied()
            .find(|&id| self.strings[id.0 as usize] == text)
    }

    fn get(&self, id: StringId) -> &str {
        &self.strings[id.0 as usize]
    }

    fn len(&self) -> usize {
        self.strings.len()
    }
}

// ---------------------------------------------------------------- caps

fn check_class_cap(count: usize) -> Result<(), GraphError> {
    if count >= MAX_CLASSES {
        return Err(GraphError::TooManyClasses { limit: MAX_CLASSES });
    }
    Ok(())
}

fn check_edge_cap(count: usize) -> Result<(), GraphError> {
    if count >= MAX_EDGES {
        return Err(GraphError::TooManyEdges { limit: MAX_EDGES });
    }
    Ok(())
}

fn check_string(text: &str) -> Result<(), GraphError> {
    if text.len() > MAX_STRING {
        return Err(GraphError::StringTooLong {
            len: text.len(),
            limit: MAX_STRING,
        });
    }
    Ok(())
}

// ---------------------------------------------------------------- graph

/// A directed class graph. Build it with [`ClassGraph::from_classes`] or
/// [`ClassGraph::load_dir`], then query it.
///
/// Query costs: [`superclass_chain`](Self::superclass_chain) is O(depth),
/// [`subclasses`](Self::subclasses) walks a precomputed child index,
/// [`referrers`](Self::referrers) scans the edge list once, and
/// [`shortest_path`](Self::shortest_path) is one BFS over an adjacency map
/// built for that query. Nothing in the graph is mutable after `finalize`.
#[derive(Debug, Default)]
pub struct ClassGraph {
    nodes: Vec<ClassNode>,
    /// Interned class name for each node, parallel to `nodes`.
    node_name_ids: Vec<StringId>,
    /// Interned name -> node index. Keys are ids so the name is stored once.
    by_name: HashMap<StringId, NodeId>,
    strings: Interner,
    edges: Vec<StoredEdge>,
    /// Target -> classes that extend or implement it, sorted and deduplicated.
    children: HashMap<StringId, Vec<NodeId>>,
}

impl ClassGraph {
    /// An empty graph.
    pub fn new() -> Self {
        Self::default()
    }

    /// Builds a graph from `(label, class bytes)` pairs.
    ///
    /// `label` only names the source in errors; the node's identity is the
    /// class name inside the file. When two inputs carry the same class name
    /// the first one wins, which keeps a directory walk deterministic.
    pub fn from_classes<I, N, B>(classes: I) -> Result<Self, GraphError>
    where
        I: IntoIterator<Item = (N, B)>,
        N: AsRef<str>,
        B: AsRef<[u8]>,
    {
        let mut graph = Self::new();
        for (label, bytes) in classes {
            graph.add_class(label.as_ref(), bytes.as_ref())?;
        }
        graph.finalize();
        Ok(graph)
    }

    /// Loads every `.class` file under `root`, recursively, in sorted path
    /// order. `module-info.class` is skipped, matching the zip walk.
    pub fn load_dir(root: impl AsRef<Path>) -> Result<Self, GraphError> {
        Self::load_dir_capped(root, MAX_CLASSES)
    }

    /// [`load_dir`](Self::load_dir) with an explicit class ceiling, for scans
    /// that only need a slice of a large obfuscated tree. The limit is applied
    /// after sorting, so the same tree always yields the same subset.
    pub fn load_dir_capped(root: impl AsRef<Path>, max_classes: usize) -> Result<Self, GraphError> {
        let root = root.as_ref();
        let mut files = Vec::new();
        collect_class_files(root, &mut files)?;
        files.sort();
        files.truncate(max_classes.min(MAX_CLASSES));

        let mut graph = Self::new();
        for file in files {
            let bytes = fs::read(&file).map_err(|error| io_error(&file, error))?;
            graph.add_class(&file.display().to_string(), &bytes)?;
        }
        graph.finalize();
        Ok(graph)
    }

    fn add_class(&mut self, label: &str, bytes: &[u8]) -> Result<(), GraphError> {
        check_class_cap(self.nodes.len())?;
        let class = ClassFile::parse(bytes).map_err(|error| GraphError::Class {
            class: label.to_string(),
            message: error.to_string(),
        })?;
        let ClassFile {
            access,
            name,
            super_name,
            interfaces,
            fields,
            methods,
            ..
        } = class;

        check_string(&name)?;
        if let Some(super_name) = &super_name {
            check_string(super_name)?;
        }
        for interface in &interfaces {
            check_string(interface)?;
        }
        for field in &fields {
            check_string(&field.name)?;
            check_string(&field.descriptor)?;
        }
        for method in &methods {
            check_string(&method.name)?;
            check_string(&method.descriptor)?;
        }

        // First class with a given name wins; the walk is sorted so this is
        // deterministic rather than dependent on the filesystem.
        if self
            .strings
            .lookup(&name)
            .map_or(false, |id| self.by_name.contains_key(&id))
        {
            return Ok(());
        }

        let name_id = self.strings.intern(&name)?;
        let super_id = match &super_name {
            Some(super_name) => Some(self.strings.intern(super_name)?),
            None => None,
        };
        let interface_ids = interfaces
            .iter()
            .map(|interface| self.strings.intern(interface))
            .collect::<Result<Vec<_>, _>>()?;

        let mut scratch = String::new();
        let pool_refs = scan_pool(bytes, label, &mut self.strings, &mut scratch)?;
        let mut declared_refs = Vec::new();
        for descriptor in fields
            .iter()
            .map(|field| field.descriptor.as_str())
            .chain(methods.iter().map(|method| method.descriptor.as_str()))
        {
            intern_descriptor_types(descriptor, &mut self.strings, &mut scratch, &mut declared_refs)?;
        }

        let node = ClassNode {
            name,
            super_name,
            interfaces,
            is_interface: access & ACC_INTERFACE != 0,
            methods: methods
                .into_iter()
                .map(|method| (method.name, method.descriptor))
                .collect(),
            fields: fields
                .into_iter()
                .map(|field| (field.name, field.descriptor))
                .collect(),
        };
        let id = NodeId(self.nodes.len() as u32);
        self.by_name.insert(name_id, id);
        self.nodes.push(node);
        self.node_name_ids.push(name_id);

        let mut seen: HashSet<(StringId, EdgeKind)> = HashSet::new();
        if let Some(super_id) = super_id {
            self.add_edge(id, super_id, EdgeKind::Extends, &mut seen)?;
        }
        for &interface_id in &interface_ids {
            self.add_edge(id, interface_id, EdgeKind::Implements, &mut seen)?;
        }

        let call_targets: HashSet<StringId> = pool_refs
            .iter()
            .filter(|reference| reference.kind == EdgeKind::Calls)
            .map(|reference| reference.target)
            .collect();
        for reference in pool_refs {
            if reference.class_entry {
                // The hierarchy edge already says this; a bare Class entry
                // adds nothing on top of it.
                if Some(reference.target) == super_id
                    || interface_ids.contains(&reference.target)
                    || reference.target == name_id
                    || call_targets.contains(&reference.target)
                {
                    continue;
                }
            }
            self.add_edge(id, reference.target, reference.kind, &mut seen)?;
        }
        for target in declared_refs {
            self.add_edge(id, target, EdgeKind::References, &mut seen)?;
        }
        Ok(())
    }

    fn add_edge(
        &mut self,
        from: NodeId,
        to: StringId,
        kind: EdgeKind,
        seen: &mut HashSet<(StringId, EdgeKind)>,
    ) -> Result<(), GraphError> {
        if self.strings.get(to) == self.nodes[from.0 as usize].name.as_str() {
            return Ok(());
        }
        if !seen.insert((to, kind)) {
            return Ok(());
        }
        check_edge_cap(self.edges.len())?;
        self.edges.push(StoredEdge { from, to, kind });
        Ok(())
    }

    fn finalize(&mut self) {
        self.edges.sort_by_key(|edge| (edge.from, edge.to, edge.kind));
        self.edges.dedup_by(|a, b| a == b);

        let mut children: HashMap<StringId, Vec<NodeId>> = HashMap::new();
        for edge in &self.edges {
            if matches!(edge.kind, EdgeKind::Extends | EdgeKind::Implements) {
                children.entry(edge.to).or_default().push(edge.from);
            }
        }
        for child_list in children.values_mut() {
            child_list.sort_by(|a, b| self.nodes[a.0 as usize].name.cmp(&self.nodes[b.0 as usize].name));
            child_list.dedup();
        }
        self.children = children;
    }

    // ------------------------------------------------------------ accessors

    fn node_id(&self, name: &str) -> Option<NodeId> {
        let name_id = self.strings.lookup(name)?;
        self.by_name.get(&name_id).copied()
    }

    /// Every class, in load order.
    pub fn classes(&self) -> impl Iterator<Item = &ClassNode> {
        self.nodes.iter()
    }

    /// One class by its source name (`a.b.C`).
    pub fn class(&self, name: &str) -> Option<&ClassNode> {
        self.node_id(name).map(|id| &self.nodes[id.0 as usize])
    }

    pub fn has_class(&self, name: &str) -> bool {
        self.node_id(name).is_some()
    }

    pub fn class_count(&self) -> usize {
        self.nodes.len()
    }

    pub fn edge_count(&self) -> usize {
        self.edges.len()
    }

    /// Every edge, in deterministic `(from, to, kind)` order.
    pub fn edges(&self) -> impl Iterator<Item = EdgeRef<'_>> {
        self.edges.iter().map(|edge| EdgeRef {
            from: &self.nodes[edge.from.0 as usize].name,
            to: self.strings.get(edge.to),
            kind: edge.kind,
        })
    }

    pub fn stats(&self) -> GraphStats {
        let mut stats = GraphStats {
            classes: self.nodes.len(),
            edges: self.edges.len(),
            strings: self.strings.len(),
            ..GraphStats::default()
        };
        for edge in &self.edges {
            match edge.kind {
                EdgeKind::Extends => stats.extends += 1,
                EdgeKind::Implements => stats.implements += 1,
                EdgeKind::References => stats.references += 1,
                EdgeKind::Calls => stats.calls += 1,
            }
        }
        let cycles = self.cycles();
        stats.cycles = cycles.len();
        stats.cycle_nodes = cycles.iter().map(Vec::len).sum();
        stats.isolated = self.isolated_nodes().len();
        stats
    }

    // ------------------------------------------------------------ exports

    /// The whole graph as one owned slice, nodes and edges sorted by name.
    pub fn whole(&self) -> SubGraph {
        let mut nodes: Vec<String> = self.nodes.iter().map(|node| node.name.clone()).collect();
        nodes.sort_unstable();
        let mut edges: Vec<SubEdge> = self
            .edges
            .iter()
            .map(|edge| SubEdge {
                from: self.nodes[edge.from.0 as usize].name.clone(),
                to: self.strings.get(edge.to).to_string(),
                kind: edge.kind,
            })
            .collect();
        edges.sort_by(|a, b| (&a.from, &a.to, a.kind).cmp(&(&b.from, &b.to, b.kind)));
        edges.dedup();
        SubGraph {
            center: None,
            nodes,
            edges,
        }
    }

    /// Up to `hops` edges in either direction around `name`, the class itself
    /// included. Empty when the class is not in the graph. `hops` is capped at
    /// [`MAX_FOCUS_HOPS`]; edges to classes that are not loaded are not walked.
    pub fn focus(&self, name: &str, hops: usize) -> SubGraph {
        let Some(start) = self.node_id(name) else {
            return SubGraph::default();
        };
        let hops = hops.min(MAX_FOCUS_HOPS);
        let count = self.nodes.len();
        let mut forward: Vec<Vec<NodeId>> = vec![Vec::new(); count];
        let mut reverse: Vec<Vec<NodeId>> = vec![Vec::new(); count];
        for edge in &self.edges {
            if let Some(&to) = self.by_name.get(&edge.to) {
                forward[edge.from.0 as usize].push(to);
                reverse[to.0 as usize].push(edge.from);
            }
        }
        for list in forward.iter_mut().chain(reverse.iter_mut()) {
            list.sort_by(|a, b| {
                self.nodes[a.0 as usize]
                    .name
                    .cmp(&self.nodes[b.0 as usize].name)
            });
            list.dedup();
        }

        let mut depth = vec![usize::MAX; count];
        depth[start.0 as usize] = 0;
        let mut queue = VecDeque::from([start]);
        while let Some(current) = queue.pop_front() {
            let current_depth = depth[current.0 as usize];
            if current_depth >= hops {
                continue;
            }
            let index = current.0 as usize;
            for &next in forward[index].iter().chain(reverse[index].iter()) {
                if depth[next.0 as usize] == usize::MAX {
                    depth[next.0 as usize] = current_depth + 1;
                    queue.push_back(next);
                }
            }
        }

        let mut selected: Vec<NodeId> = (0..count)
            .filter(|&index| depth[index] != usize::MAX)
            .map(|index| NodeId(index as u32))
            .collect();
        selected.sort_by(|a, b| {
            self.nodes[a.0 as usize]
                .name
                .cmp(&self.nodes[b.0 as usize].name)
        });
        let mut in_view = vec![false; count];
        for &node in &selected {
            in_view[node.0 as usize] = true;
        }
        let nodes: Vec<String> = selected
            .iter()
            .map(|&node| self.nodes[node.0 as usize].name.clone())
            .collect();
        let mut edges: Vec<SubEdge> = self
            .edges
            .iter()
            .filter(|edge| {
                in_view[edge.from.0 as usize]
                    && self
                        .by_name
                        .get(&edge.to)
                        .map_or(false, |&to| in_view[to.0 as usize])
            })
            .map(|edge| SubEdge {
                from: self.nodes[edge.from.0 as usize].name.clone(),
                to: self.strings.get(edge.to).to_string(),
                kind: edge.kind,
            })
            .collect();
        edges.sort_by(|a, b| (&a.from, &a.to, a.kind).cmp(&(&b.from, &b.to, b.kind)));
        edges.dedup();

        SubGraph {
            center: Some(name.to_string()),
            nodes,
            edges,
        }
    }

    // ------------------------------------------------------------ cycles

    /// Strongly connected components that contain a cycle, each sorted by
    /// name and the list sorted by its first member. Empty for a DAG.
    ///
    /// Two passes of iterative DFS (Kosaraju), so a 65k-class input cannot
    /// overflow the stack. Self edges are dropped at build time, so a cycle
    /// is always a component of two or more classes.
    pub fn cycles(&self) -> Vec<Vec<String>> {
        let count = self.nodes.len();
        let mut by_name: Vec<usize> = (0..count).collect();
        by_name.sort_by(|&a, &b| self.nodes[a].name.cmp(&self.nodes[b].name));

        let mut forward: Vec<Vec<usize>> = vec![Vec::new(); count];
        let mut reverse: Vec<Vec<usize>> = vec![Vec::new(); count];
        for edge in &self.edges {
            if let Some(&to) = self.by_name.get(&edge.to) {
                let from = edge.from.0 as usize;
                forward[from].push(to.0 as usize);
                reverse[to.0 as usize].push(from);
            }
        }
        for list in forward.iter_mut().chain(reverse.iter_mut()) {
            list.sort_by(|&a, &b| self.nodes[a].name.cmp(&self.nodes[b].name));
            list.dedup();
        }

        // Pass one: post-order on the forward graph.
        let mut visited = vec![false; count];
        let mut order = Vec::with_capacity(count);
        for &start in &by_name {
            if visited[start] {
                continue;
            }
            visited[start] = true;
            let mut stack = vec![(start, 0usize)];
            while let Some(frame) = stack.last_mut() {
                let node = frame.0;
                let next = frame.1;
                if next < forward[node].len() {
                    frame.1 += 1;
                    let child = forward[node][next];
                    if !visited[child] {
                        visited[child] = true;
                        stack.push((child, 0));
                    }
                } else {
                    order.push(node);
                    stack.pop();
                }
            }
        }

        // Pass two: components on the reverse graph, in reverse post-order.
        let mut assigned = vec![false; count];
        let mut cycles = Vec::new();
        for &start in order.iter().rev() {
            if assigned[start] {
                continue;
            }
            assigned[start] = true;
            let mut members = Vec::new();
            let mut stack = vec![start];
            while let Some(node) = stack.pop() {
                members.push(node);
                for &next in &reverse[node] {
                    if !assigned[next] {
                        assigned[next] = true;
                        stack.push(next);
                    }
                }
            }
            if members.len() > 1 {
                members.sort_by(|&a, &b| self.nodes[a].name.cmp(&self.nodes[b].name));
                cycles.push(
                    members
                        .into_iter()
                        .map(|index| self.nodes[index].name.clone())
                        .collect(),
                );
            }
        }
        cycles.sort();
        cycles
    }

    /// Classes with no edge in or out, sorted. Edges to classes that are not
    /// loaded still count as an edge out of their source.
    pub fn isolated_nodes(&self) -> Vec<String> {
        let mut touched = vec![false; self.nodes.len()];
        for edge in &self.edges {
            touched[edge.from.0 as usize] = true;
            if let Some(&to) = self.by_name.get(&edge.to) {
                touched[to.0 as usize] = true;
            }
        }
        self.nodes
            .iter()
            .zip(&touched)
            .filter(|(_, touched)| !**touched)
            .map(|(node, _)| node.name.clone())
            .collect()
    }

    // ------------------------------------------------------------ queries

    /// Super classes of `name`, nearest first, ending with the first ancestor
    /// that is not loaded. Cycle-safe: a repetition ends the chain.
    pub fn superclass_chain(&self, name: &str) -> Vec<String> {
        let mut chain = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();
        seen.insert(name.to_string());
        let mut current = name.to_string();
        while let Some(node) = self.class(&current) {
            let Some(super_name) = &node.super_name else {
                break;
            };
            if !seen.insert(super_name.clone()) {
                break;
            }
            chain.push(super_name.clone());
            current = super_name.clone();
            if chain.len() >= MAX_CLASSES {
                break;
            }
        }
        chain
    }

    /// All classes that extend or implement `name`, transitively, sorted.
    /// Works for a target that is not itself loaded.
    pub fn subclasses(&self, name: &str) -> Vec<String> {
        let Some(start) = self.strings.lookup(name) else {
            return Vec::new();
        };
        let mut seen: HashSet<StringId> = HashSet::new();
        seen.insert(start);
        let mut queue = VecDeque::new();
        queue.push_back(start);
        let mut out = Vec::new();
        while let Some(target) = queue.pop_front() {
            let Some(child_list) = self.children.get(&target) else {
                continue;
            };
            for &child in child_list {
                let child_name = self.node_name_ids[child.0 as usize];
                if seen.insert(child_name) {
                    out.push(self.nodes[child.0 as usize].name.clone());
                    queue.push_back(child_name);
                }
            }
        }
        out.sort();
        out.dedup();
        out
    }

    /// Classes with any edge pointing at `name`, sorted. The class itself is
    /// never listed (self edges are dropped at build time).
    pub fn referrers(&self, name: &str) -> Vec<String> {
        let Some(target) = self.strings.lookup(name) else {
            return Vec::new();
        };
        let mut out: Vec<&str> = self
            .edges
            .iter()
            .filter(|edge| edge.to == target)
            .map(|edge| self.nodes[edge.from.0 as usize].name.as_str())
            .collect();
        out.sort_unstable();
        out.dedup();
        out.into_iter().map(str::to_string).collect()
    }

    /// `(class, method, descriptor)` for every method named `name`, sorted.
    pub fn methods_named(&self, name: &str) -> Vec<(String, String, String)> {
        let mut out = Vec::new();
        for node in &self.nodes {
            for (method, descriptor) in &node.methods {
                if method == name {
                    out.push((node.name.clone(), method.clone(), descriptor.clone()));
                }
            }
        }
        out.sort();
        out.dedup();
        out
    }

    /// Classes declaring a method that matches `query`, sorted.
    ///
    /// `query` is a method name (`run`) or a name and descriptor separated by
    /// one space (`run (I)V`).
    pub fn find_by_method(&self, query: &str) -> Vec<String> {
        let (name, descriptor) = match query.split_once(' ') {
            Some((name, descriptor)) => (name, Some(descriptor.trim())),
            None => (query, None),
        };
        let mut out = Vec::new();
        for node in &self.nodes {
            for (method, method_descriptor) in &node.methods {
                if method == name
                    && descriptor.map_or(true, |want| method_descriptor == want)
                {
                    out.push(node.name.clone());
                }
            }
        }
        out.sort();
        out.dedup();
        out
    }

    /// Shortest directed path from `from` to `to` over all edge kinds,
    /// inclusive of both endpoints. `Some([from])` when they are equal,
    /// `None` when `to` is unreachable. BFS, so ties break by name order.
    pub fn shortest_path(&self, from: &str, to: &str) -> Option<Vec<String>> {
        if from == to {
            return Some(vec![from.to_string()]);
        }
        let start = self.strings.lookup(from)?;
        let goal = self.strings.lookup(to)?;

        // Adjacency for this query only: the graph keeps no second copy.
        let mut adjacency: HashMap<StringId, Vec<StringId>> = HashMap::new();
        for edge in &self.edges {
            let from_id = self.node_name_ids[edge.from.0 as usize];
            adjacency.entry(from_id).or_default().push(edge.to);
        }
        for neighbours in adjacency.values_mut() {
            neighbours.sort_by(|a, b| self.strings.get(*a).cmp(self.strings.get(*b)));
            neighbours.dedup();
        }

        let mut parent: HashMap<StringId, StringId> = HashMap::new();
        parent.insert(start, start);
        let mut queue = VecDeque::new();
        queue.push_back(start);
        while let Some(current) = queue.pop_front() {
            let Some(neighbours) = adjacency.get(&current) else {
                continue;
            };
            for &next in neighbours {
                if parent.contains_key(&next) {
                    continue;
                }
                parent.insert(next, current);
                if next == goal {
                    let mut path = vec![self.strings.get(next).to_string()];
                    let mut cursor = next;
                    while cursor != start {
                        cursor = parent[&cursor];
                        path.push(self.strings.get(cursor).to_string());
                    }
                    path.reverse();
                    return Some(path);
                }
                queue.push_back(next);
            }
        }
        None
    }
}

// ---------------------------------------------------------------- directory walk

fn collect_class_files(root: &Path, out: &mut Vec<PathBuf>) -> Result<(), GraphError> {
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let entries = fs::read_dir(&dir).map_err(|error| io_error(&dir, error))?;
        for entry in entries {
            let entry = entry.map_err(|error| io_error(&dir, error))?;
            let path = entry.path();
            let file_type = entry.file_type().map_err(|error| io_error(&path, error))?;
            if file_type.is_dir() {
                stack.push(path);
            } else if path.extension().and_then(|extension| extension.to_str()) == Some("class") {
                let stem = path.file_stem().and_then(|stem| stem.to_str()).unwrap_or("");
                if stem != "module-info" {
                    out.push(path);
                }
            }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------- constant pool walk

/// One resolved cross-reference from a class's constant pool.
struct PoolRef {
    target: StringId,
    kind: EdgeKind,
    /// True when the reference is a bare `Class` entry.
    class_entry: bool,
}

/// `a/b/C` -> `a.b.C` in a reusable buffer.
fn dot_into(internal: &str, out: &mut String) {
    out.clear();
    for ch in internal.chars() {
        if ch == '/' {
            out.push('.');
        } else {
            out.push(ch);
        }
    }
}

/// Class names embedded in a field or method descriptor, in `a/b/C` form.
fn descriptor_class_names(descriptor: &str) -> Vec<&str> {
    let bytes = descriptor.as_bytes();
    let mut out = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'L' {
            let start = index + 1;
            let mut end = start;
            while end < bytes.len() && bytes[end] != b';' {
                end += 1;
            }
            if end > start {
                out.push(&descriptor[start..end]);
            }
            index = end + 1;
        } else {
            index += 1;
        }
    }
    out
}

fn intern_descriptor_types(
    descriptor: &str,
    strings: &mut Interner,
    scratch: &mut String,
    out: &mut Vec<StringId>,
) -> Result<(), GraphError> {
    for internal in descriptor_class_names(descriptor) {
        dot_into(internal, scratch);
        out.push(strings.intern(scratch)?);
    }
    Ok(())
}

fn utf8_at<'a>(table: &'a [Option<Cow<'a, str>>], index: u16) -> Option<&'a str> {
    table.get(index as usize)?.as_deref()
}

/// Re-reads the constant pool of an already-parsed class to collect the
/// cross-references `ClassFile` resolves away: `Class` entries and member refs
/// with their descriptors.
///
/// The walk mirrors the parser's tag table but trusts nothing: every read goes
/// through [`Reader`], and an unknown tag is a typed error rather than a panic.
fn scan_pool(
    bytes: &[u8],
    label: &str,
    strings: &mut Interner,
    scratch: &mut String,
) -> Result<Vec<PoolRef>, GraphError> {
    let class_error = |message: String| GraphError::Class {
        class: label.to_string(),
        message,
    };

    let mut reader = Reader::new(bytes);
    reader.u32().map_err(|error| class_error(error.to_string()))?;
    reader.u16().map_err(|error| class_error(error.to_string()))?;
    reader.u16().map_err(|error| class_error(error.to_string()))?;
    let count = reader.u16().map_err(|error| class_error(error.to_string()))? as usize;

    let mut utf8: Vec<Option<Cow<'_, str>>> = vec![None; count];
    let mut nat_entries: Vec<Option<(u16, u16)>> = vec![None; count];
    // Class entry index -> its Utf8 name index. Member refs point at a Class
    // entry, so the name is one hop further than it looks.
    let mut class_names: Vec<Option<u16>> = vec![None; count];
    let mut class_entries: Vec<u16> = Vec::new();
    let mut member_entries: Vec<(u16, u16, bool)> = Vec::new();

    let mut index = 1usize;
    while index < count {
        let tag = reader
            .u8()
            .map_err(|error| class_error(error.to_string()))?;
        match tag {
            1 => {
                let length = reader
                    .u16()
                    .map_err(|error| class_error(error.to_string()))? as usize;
                let raw = reader
                    .bytes(length)
                    .map_err(|error| class_error(error.to_string()))?;
                utf8[index] = Some(match std::str::from_utf8(raw) {
                    Ok(text) => Cow::Borrowed(text),
                    Err(_) => Cow::Owned(
                        decode_modified_utf8(raw)
                            .map_err(|error| class_error(error.to_string()))?,
                    ),
                });
            }
            3 | 4 => {
                reader.u32().map_err(|error| class_error(error.to_string()))?;
            }
            5 | 6 => {
                reader.u64().map_err(|error| class_error(error.to_string()))?;
                // Long and double take two slots.
                index += 1;
            }
            7 => {
                let name = reader
                    .u16()
                    .map_err(|error| class_error(error.to_string()))?;
                class_names[index] = Some(name);
                class_entries.push(name);
            }
            8 => {
                reader.u16().map_err(|error| class_error(error.to_string()))?;
            }
            9 | 10 | 11 => {
                let class = reader
                    .u16()
                    .map_err(|error| class_error(error.to_string()))?;
                let nat = reader
                    .u16()
                    .map_err(|error| class_error(error.to_string()))?;
                member_entries.push((class, nat, tag == 10 || tag == 11));
            }
            12 => {
                let name = reader
                    .u16()
                    .map_err(|error| class_error(error.to_string()))?;
                let descriptor = reader
                    .u16()
                    .map_err(|error| class_error(error.to_string()))?;
                nat_entries[index] = Some((name, descriptor));
            }
            15 => {
                reader.u8().map_err(|error| class_error(error.to_string()))?;
                reader.u16().map_err(|error| class_error(error.to_string()))?;
            }
            16 | 19 | 20 => {
                reader.u16().map_err(|error| class_error(error.to_string()))?;
            }
            17 | 18 => {
                reader.u16().map_err(|error| class_error(error.to_string()))?;
                reader.u16().map_err(|error| class_error(error.to_string()))?;
            }
            other => {
                return Err(class_error(format!(
                    "unknown constant pool tag {other} at index {index}"
                )))
            }
        }
        index += 1;
    }

    let mut out = Vec::new();
    for &name_index in &class_entries {
        let Some(name) = utf8_at(&utf8, name_index) else {
            continue;
        };
        if name.starts_with('[') {
            // Array classes are descriptors; the element type is the node.
            for internal in descriptor_class_names(name) {
                dot_into(internal, scratch);
                out.push(PoolRef {
                    target: strings.intern(scratch)?,
                    kind: EdgeKind::References,
                    class_entry: true,
                });
            }
            continue;
        }
        dot_into(name, scratch);
        out.push(PoolRef {
            target: strings.intern(scratch)?,
            kind: EdgeKind::References,
            class_entry: true,
        });
    }
    for &(class_index, nat_index, is_call) in &member_entries {
        let Some(class_name_index) = class_names
            .get(class_index as usize)
            .copied()
            .flatten()
        else {
            continue;
        };
        let Some(class) = utf8_at(&utf8, class_name_index) else {
            continue;
        };
        dot_into(class, scratch);
        out.push(PoolRef {
            target: strings.intern(scratch)?,
            kind: if is_call {
                EdgeKind::Calls
            } else {
                EdgeKind::References
            },
            class_entry: false,
        });
        let Some((_, descriptor_index)) = nat_entries[nat_index as usize] else {
            continue;
        };
        let Some(descriptor) = utf8_at(&utf8, descriptor_index) else {
            continue;
        };
        for internal in descriptor_class_names(descriptor) {
            dot_into(internal, scratch);
            out.push(PoolRef {
                target: strings.intern(scratch)?,
                kind: EdgeKind::References,
                class_entry: false,
            });
        }
    }
    Ok(out)
}

// ---------------------------------------------------------------- tests

#[cfg(test)]
mod tests {
    use super::*;
    use crate::classfile::{ACC_ABSTRACT, ACC_PUBLIC};

    /// Minimal class-file assembler for tests: pool entries are pushed in any
    /// order, indices resolve forward like the real format allows.
    struct TestClass {
        pool: Vec<Vec<u8>>,
        fields: Vec<(u16, u16)>,
        methods: Vec<(u16, u16)>,
    }

    impl TestClass {
        fn new() -> Self {
            Self {
                pool: Vec::new(),
                fields: Vec::new(),
                methods: Vec::new(),
            }
        }

        fn entry(&mut self, bytes: Vec<u8>) -> u16 {
            assert!(self.pool.len() < u16::MAX as usize - 8);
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

        fn member_ref(&mut self, tag: u8, class: &str, name: &str, descriptor: &str) -> u16 {
            let class = self.class(class);
            let nat = self.name_and_type(name, descriptor);
            let mut entry = vec![tag];
            entry.extend_from_slice(&class.to_be_bytes());
            entry.extend_from_slice(&nat.to_be_bytes());
            self.entry(entry)
        }

        fn method_ref(&mut self, class: &str, name: &str, descriptor: &str) -> u16 {
            self.member_ref(10, class, name, descriptor)
        }

        fn field_ref(&mut self, class: &str, name: &str, descriptor: &str) -> u16 {
            self.member_ref(9, class, name, descriptor)
        }

        fn method(&mut self, name: &str, descriptor: &str) {
            let name = self.utf8(name);
            let descriptor = self.utf8(descriptor);
            self.methods.push((name, descriptor));
        }

        fn field(&mut self, name: &str, descriptor: &str) {
            let name = self.utf8(name);
            let descriptor = self.utf8(descriptor);
            self.fields.push((name, descriptor));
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
            out.extend_from_slice(&(self.fields.len() as u16).to_be_bytes());
            for (name, descriptor) in &self.fields {
                out.extend_from_slice(&ACC_PUBLIC.to_be_bytes());
                out.extend_from_slice(&name.to_be_bytes());
                out.extend_from_slice(&descriptor.to_be_bytes());
                out.extend_from_slice(&0u16.to_be_bytes());
            }
            out.extend_from_slice(&(self.methods.len() as u16).to_be_bytes());
            for (name, descriptor) in &self.methods {
                out.extend_from_slice(&ACC_PUBLIC.to_be_bytes());
                out.extend_from_slice(&name.to_be_bytes());
                out.extend_from_slice(&descriptor.to_be_bytes());
                out.extend_from_slice(&0u16.to_be_bytes());
            }
            out.extend_from_slice(&0u16.to_be_bytes()); // attributes
            out
        }
    }

    fn graph_of(classes: &[(&str, Vec<u8>)]) -> ClassGraph {
        ClassGraph::from_classes(classes.iter().map(|(label, bytes)| (*label, bytes)))
            .expect("graph builds")
    }

    #[test]
    fn builds_hierarchy_and_members() {
        let parent = TestClass::new().build(ACC_PUBLIC, "a/Parent", Some("java/lang/Object"), &[]);
        let marker = TestClass::new().build(
            ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
            "a/Marker",
            Some("java/lang/Object"),
            &[],
        );
        let mut child = TestClass::new();
        child.method("run", "()V");
        child.field("count", "I");
        let child = child.build(ACC_PUBLIC, "a/Child", Some("a/Parent"), &["a/Marker"]);

        let graph = graph_of(&[
            ("Parent.class", parent),
            ("Marker.class", marker),
            ("Child.class", child),
        ]);

        assert_eq!(graph.class_count(), 3);
        assert!(graph.class("a.Marker").expect("marker").is_interface);
        assert!(!graph.class("a.Child").expect("child").is_interface);
        assert!(graph.has_class("a.Child"));
        assert!(!graph.has_class("a.Missing"));

        assert_eq!(
            graph.superclass_chain("a.Child"),
            vec!["a.Parent".to_string(), "java.lang.Object".to_string()]
        );
        assert_eq!(graph.subclasses("a.Parent"), vec!["a.Child".to_string()]);
        assert_eq!(graph.subclasses("a.Marker"), vec!["a.Child".to_string()]);
        assert_eq!(graph.referrers("a.Parent"), vec!["a.Child".to_string()]);
        assert_eq!(
            graph.methods_named("run"),
            vec![("a.Child".to_string(), "run".to_string(), "()V".to_string())]
        );
        assert_eq!(graph.find_by_method("run"), vec!["a.Child".to_string()]);
        assert_eq!(graph.find_by_method("run ()V"), vec!["a.Child".to_string()]);
        assert!(graph.find_by_method("run (I)V").is_empty());

        assert!(graph
            .edges()
            .any(|edge| edge.from == "a.Child"
                && edge.to == "a.Marker"
                && edge.kind == EdgeKind::Implements));
    }

    #[test]
    fn records_method_and_field_references() {
        let target = TestClass::new().build(ACC_PUBLIC, "a/Target", Some("java/lang/Object"), &[]);
        let mut caller = TestClass::new();
        caller.method_ref("a/Target", "go", "(La/Param;)V");
        caller.field_ref("a/Target", "value", "La/FieldType;");
        let caller = caller.build(ACC_PUBLIC, "a/Caller", Some("java/lang/Object"), &[]);

        let graph = graph_of(&[("Target.class", target), ("Caller.class", caller)]);

        assert_eq!(graph.referrers("a.Target"), vec!["a.Caller".to_string()]);
        assert_eq!(graph.referrers("a.Param"), vec!["a.Caller".to_string()]);
        assert_eq!(graph.referrers("a.FieldType"), vec!["a.Caller".to_string()]);
        assert_eq!(
            graph.referrers("java.lang.Object"),
            vec!["a.Caller".to_string(), "a.Target".to_string()]
        );

        let calls: Vec<EdgeRef<'_>> = graph
            .edges()
            .filter(|edge| edge.kind == EdgeKind::Calls)
            .collect();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].from, "a.Caller");
        assert_eq!(calls[0].to, "a.Target");

        let stats = graph.stats();
        assert_eq!(stats.classes, 2);
        assert_eq!(stats.extends, 2);
        assert_eq!(stats.calls, 1);
        // a.Param and a.FieldType from descriptors, plus the field ref to
        // a.Target itself (a field access is a reference, not a call).
        assert_eq!(stats.references, 3);
        assert_eq!(stats.implements, 0);
        assert_eq!(stats.edges, 6);
    }

    #[test]
    fn cycles_terminate_in_every_query() {
        let a = TestClass::new().build(ACC_PUBLIC, "c/A", Some("c/B"), &[]);
        let b = TestClass::new().build(ACC_PUBLIC, "c/B", Some("c/A"), &[]);
        let i1 = TestClass::new().build(
            ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
            "c/I1",
            Some("java/lang/Object"),
            &["c/I2"],
        );
        let i2 = TestClass::new().build(
            ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
            "c/I2",
            Some("java/lang/Object"),
            &["c/I1"],
        );
        let graph = graph_of(&[
            ("A.class", a),
            ("B.class", b),
            ("I1.class", i1),
            ("I2.class", i2),
        ]);

        assert_eq!(graph.superclass_chain("c.A"), vec!["c.B".to_string()]);
        assert_eq!(graph.superclass_chain("c.B"), vec!["c.A".to_string()]);
        assert_eq!(graph.subclasses("c.I1"), vec!["c.I2".to_string()]);
        assert_eq!(graph.subclasses("c.I2"), vec!["c.I1".to_string()]);
        assert_eq!(
            graph.shortest_path("c.A", "c.B"),
            Some(vec!["c.A".to_string(), "c.B".to_string()])
        );
        assert_eq!(
            graph.shortest_path("c.A", "c.A"),
            Some(vec!["c.A".to_string()])
        );
    }

    #[test]
    fn shortest_path_is_breadth_first() {
        let a = TestClass::new().build(ACC_PUBLIC, "p/A", Some("p/B"), &[]);
        let b = TestClass::new().build(ACC_PUBLIC, "p/B", Some("p/C"), &[]);
        let c = TestClass::new().build(ACC_PUBLIC, "p/C", Some("java/lang/Object"), &[]);
        let graph = graph_of(&[("A.class", a), ("B.class", b), ("C.class", c)]);

        assert_eq!(
            graph.shortest_path("p.A", "p.C"),
            Some(vec![
                "p.A".to_string(),
                "p.B".to_string(),
                "p.C".to_string()
            ])
        );
        assert_eq!(graph.shortest_path("p.A", "p.Missing"), None);
    }

    #[test]
    fn duplicate_class_keeps_the_first() {
        let bytes = TestClass::new().build(ACC_PUBLIC, "d/Dup", Some("java/lang/Object"), &[]);
        let graph = graph_of(&[("first.class", bytes.clone()), ("second.class", bytes)]);
        assert_eq!(graph.class_count(), 1);
    }

    #[test]
    fn caps_are_enforced() {
        assert!(check_class_cap(MAX_CLASSES - 1).is_ok());
        assert!(matches!(
            check_class_cap(MAX_CLASSES),
            Err(GraphError::TooManyClasses { limit }) if limit == MAX_CLASSES
        ));
        assert!(check_edge_cap(MAX_EDGES - 1).is_ok());
        assert!(matches!(
            check_edge_cap(MAX_EDGES),
            Err(GraphError::TooManyEdges { limit }) if limit == MAX_EDGES
        ));

        let mut interner = Interner::default();
        assert!(interner.intern(&"y".repeat(MAX_STRING)).is_ok());
        assert!(matches!(
            interner.intern(&"z".repeat(MAX_STRING + 1)),
            Err(GraphError::StringTooLong { len, limit })
                if len == MAX_STRING + 1 && limit == MAX_STRING
        ));

        // The same cap fires through a real class file, on the node name.
        let long_name = "L".repeat(MAX_STRING + 1);
        let bytes = TestClass::new().build(ACC_PUBLIC, &long_name, Some("java/lang/Object"), &[]);
        let error = ClassGraph::from_classes([("long.class", bytes)]).unwrap_err();
        assert!(matches!(error, GraphError::StringTooLong { .. }), "{error}");
    }

    #[test]
    fn rejects_unparsable_class() {
        let error = ClassGraph::from_classes([("bad.class", vec![0u8; 4])]).unwrap_err();
        assert!(matches!(error, GraphError::Class { .. }), "{error}");
    }

    #[test]
    fn load_dir_is_deterministic() {
        let root = std::env::temp_dir().join(format!("ojbs-class-graph-{}", std::process::id()));
        let nested = root.join("nested");
        fs::create_dir_all(&nested).expect("temp dir");
        let parent = TestClass::new().build(ACC_PUBLIC, "w/Parent", Some("java/lang/Object"), &[]);
        let child = TestClass::new().build(ACC_PUBLIC, "w/Child", Some("w/Parent"), &[]);
        fs::write(root.join("Parent.class"), &parent).expect("write");
        fs::write(nested.join("Child.class"), &child).expect("write");
        fs::write(root.join("notes.txt"), b"not a class").expect("write");

        let first = ClassGraph::load_dir(&root).expect("first load");
        let second = ClassGraph::load_dir(&root).expect("second load");
        assert_eq!(first.class_count(), 2);
        assert_eq!(first.class_count(), second.class_count());
        assert_eq!(first.edge_count(), second.edge_count());
        assert_eq!(
            first.subclasses("w.Parent"),
            vec!["w.Child".to_string()]
        );

        let capped = ClassGraph::load_dir_capped(&root, 1).expect("capped load");
        assert_eq!(capped.class_count(), 1);
        // Sorted order: "Parent.class" sorts before "nested/Child.class".
        assert!(capped.has_class("w.Parent"));

        fs::remove_dir_all(&root).expect("cleanup");
    }

    fn helper_out() -> Option<PathBuf> {
        let mut dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        loop {
            let candidate = dir.join("java").join("ojbs-helper").join("out");
            if candidate.is_dir() {
                return Some(candidate);
            }
            if !dir.pop() {
                return None;
            }
        }
    }

    /// Count the .class files under a directory tree (the helper build's real output).
    fn count_class_files(dir: &Path) -> usize {
        let mut total = 0;
        let Ok(entries) = fs::read_dir(dir) else {
            return 0;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                total += count_class_files(&path);
            } else if path.extension().map(|e| e == "class").unwrap_or(false) {
                total += 1;
            }
        }
        total
    }

    #[test]
    fn loads_real_helper_classes_when_present() {
        let Some(out) = helper_out() else {
            eprintln!("java/ojbs-helper/out not present, skipping");
            return;
        };
        let graph = ClassGraph::load_dir(&out).expect("helper classes load");
        let expected = count_class_files(&out);
        assert!(expected > 0, "helper out has class files");
        assert_eq!(graph.class_count(), expected, "every helper class file loads");
        for node in graph.classes() {
            assert!(graph.class(&node.name).is_some());
            // Every chain must terminate, even through java.* ancestors.
            graph.superclass_chain(&node.name);
        }
        eprintln!("helper scan: {:?}", graph.stats());
    }

    #[test]
    fn scans_capped_lunar_corpus_when_present() {
        let dir = std::env::temp_dir().join("lunar-re");
        if !dir.is_dir() {
            eprintln!("lunar-re not present, skipping");
            return;
        }
        let graph = ClassGraph::load_dir_capped(&dir, 2_000).expect("lunar classes load");
        assert!(graph.class_count() > 0);
        assert!(graph.class_count() <= 2_000);
        let stats = graph.stats();
        assert!(stats.edges > 0);
        eprintln!("lunar-re capped scan: {stats:?}");
    }

    #[test]
    fn detects_cycles_and_isolated_nodes() {
        let a = TestClass::new().build(ACC_PUBLIC, "k/A", Some("k/B"), &[]);
        let b = TestClass::new().build(ACC_PUBLIC, "k/B", Some("k/A"), &[]);
        let c = TestClass::new().build(ACC_PUBLIC, "k/C", Some("k/A"), &[]);
        let lonely = TestClass::new().build(ACC_PUBLIC, "k/Lonely", None, &[]);
        let graph = graph_of(&[
            ("A.class", a),
            ("B.class", b),
            ("C.class", c),
            ("Lonely.class", lonely),
        ]);

        assert_eq!(
            graph.cycles(),
            vec![vec!["k.A".to_string(), "k.B".to_string()]]
        );
        assert_eq!(graph.isolated_nodes(), vec!["k.Lonely".to_string()]);
        let stats = graph.stats();
        assert_eq!(stats.cycles, 1);
        assert_eq!(stats.cycle_nodes, 2);
        assert_eq!(stats.isolated, 1);
    }

    #[test]
    fn focus_walks_both_directions_to_the_hop_limit() {
        let a = TestClass::new().build(ACC_PUBLIC, "d/A", Some("d/B"), &[]);
        let b = TestClass::new().build(ACC_PUBLIC, "d/B", Some("d/C"), &[]);
        let c = TestClass::new().build(ACC_PUBLIC, "d/C", Some("d/D"), &[]);
        let d = TestClass::new().build(ACC_PUBLIC, "d/D", Some("java/lang/Object"), &[]);
        let e = TestClass::new().build(ACC_PUBLIC, "d/E", Some("d/C"), &[]);
        let graph = graph_of(&[
            ("A.class", a),
            ("B.class", b),
            ("C.class", c),
            ("D.class", d),
            ("E.class", e),
        ]);

        let zero = graph.focus("d.C", 0);
        assert_eq!(zero.center.as_deref(), Some("d.C"));
        assert_eq!(zero.nodes, vec!["d.C".to_string()]);
        assert_eq!(zero.edge_count(), 0);

        let one = graph.focus("d.C", 1);
        assert_eq!(
            one.nodes,
            vec![
                "d.B".to_string(),
                "d.C".to_string(),
                "d.D".to_string(),
                "d.E".to_string()
            ]
        );
        assert_eq!(one.edge_count(), 3);

        let two = graph.focus("d.C", 2);
        assert_eq!(
            two.nodes,
            vec![
                "d.A".to_string(),
                "d.B".to_string(),
                "d.C".to_string(),
                "d.D".to_string(),
                "d.E".to_string()
            ]
        );
        // The hop count is capped, and a missing centre is an empty view.
        assert_eq!(graph.focus("d.C", usize::MAX), two);
        assert_eq!(graph.focus("d.Missing", 2), SubGraph::default());
    }

    #[test]
    fn whole_and_packages_cover_every_class() {
        let parent = TestClass::new().build(ACC_PUBLIC, "g/Parent", Some("java/lang/Object"), &[]);
        let child = TestClass::new().build(ACC_PUBLIC, "g/Child", Some("g/Parent"), &[]);
        let other = TestClass::new().build(ACC_PUBLIC, "h/Other", Some("g/Parent"), &[]);
        let graph = graph_of(&[
            ("Parent.class", parent),
            ("Child.class", child),
            ("Other.class", other),
        ]);

        let whole = graph.whole();
        assert_eq!(whole.node_count(), 3);
        assert_eq!(
            whole.nodes,
            vec![
                "g.Child".to_string(),
                "g.Parent".to_string(),
                "h.Other".to_string()
            ]
        );
        // All edges are kept in the whole slice, including the extends edge to
        // the unloaded java.lang.Object.
        assert_eq!(whole.edge_count(), 3);

        let packages = whole.packages();
        assert_eq!(packages.len(), 2);
        assert_eq!(packages[0].0, "g");
        assert_eq!(packages[0].1, vec!["g.Child", "g.Parent"]);
        assert_eq!(packages[1].0, "h");
    }
}
