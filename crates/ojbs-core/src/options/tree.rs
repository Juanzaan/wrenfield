//! Parent/child graph over the flat option registry.
//!
//! Lunar's option surface is flat on disk but nested in the menu: an
//! `OptionJsonProvider` row carries a `children` list, and the installed-jar
//! dump records each option as a path such as `["sba", "enabled"]`
//! (`research/69-lunar-option-type-system.md` §1.5, §2.3). This module rebuilds
//! that hierarchy from the flat [`ConstOptionSpec`] rows in
//! [`MODULE_OPTIONS`](crate::modules::module_options::MODULE_OPTIONS):
//!
//! - A dotted key (`"backgroundColor.chroma"`) nests under its prefix. Missing
//!   intermediate rows become [`FactoryMethod::Method15`] label nodes, which is
//!   exactly what Lunar's `LabelOption` is: a heading with no value.
//! - An explicit [`ParentHint`] re-parents a node after the dotted forest is
//!   built (Lunar's `volume` child of `sound`, or the modifier keybind child of
//!   an auto-text hotkey are declared in code, not in the id).
//! - A hint marked [`inheriting`](ParentHint::inheriting) declares a child that
//!   mirrors its parent's value; [`OptionTree::set_value`] propagates along
//!   those edges.
//!
//! Everything is bounded: [`MAX_DEPTH`] levels, [`MAX_NODES`] nodes,
//! [`MAX_ID_LEN`] bytes per id, [`MAX_EXPANSION_ENTRIES`] serialized expansion
//! entries. Parent hints are checked for cycles before any traversal, so a
//! `a -> b -> a` loop is a [`TreeError::Cycle`], never a hang.
//!
//! A node's *label* is its last path segment (`"chromaSpeed"` for
//! `"backgroundColor.chromaSpeed"`); search matches both the full id and the
//! label, and always keeps the ancestors of a match.

use std::collections::{HashMap, HashSet, VecDeque};
use std::fmt;

use serde::de::{self, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};

use super::factory::FactoryMethod;
use super::spec::ConstOptionSpec;
use super::validate::validate_value_for_spec;
use super::value::OptionValue;

/// Maximum number of levels in a tree (`depth` runs `0..MAX_DEPTH`).
pub const MAX_DEPTH: usize = 32;
/// Maximum number of nodes in one tree.
pub const MAX_NODES: usize = 8192;
/// Maximum byte length of one node id.
pub const MAX_ID_LEN: usize = 512;
/// Maximum number of ids carried by one serialized expansion state.
pub const MAX_EXPANSION_ENTRIES: usize = MAX_NODES;
/// Version written into [`ExpansionState`]; older versions are still accepted.
pub const EXPANSION_STATE_VERSION: u32 = 1;
/// One indentation level in [`UiRow::indent`].
pub const INDENT: &str = "  ";

/// One row of the option graph.
///
/// `spec` is the registry row the node was built from. Intermediate nodes that
/// only exist because a child id has a dotted prefix get a synthetic
/// [`FactoryMethod::Method15`] label spec under the segment's own name.
#[derive(Debug, Clone, PartialEq)]
pub struct OptionNode {
    /// Full dotted path, unique in the tree (`"backgroundColor.chroma"`).
    pub id: String,
    /// Static registry row for this node.
    pub spec: ConstOptionSpec,
    /// Child node indices, in insertion order.
    pub children: Vec<usize>,
    /// Parent node index; `None` for a root.
    pub parent: Option<usize>,
    /// Distance from the root, `0` for roots.
    pub depth: usize,
}

/// One explicit parent edge applied after the dotted forest is built.
///
/// `inherit` marks a child that follows its parent's value on
/// [`OptionTree::set_value`]. Only mark a child inheriting when its own spec
/// accepts the parent's value shape: the propagated value is copied verbatim.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParentHint<'a> {
    /// The node that moves.
    pub child: &'a str,
    /// The node it moves under.
    pub parent: &'a str,
    /// Whether the child mirrors the parent's value.
    pub inherit: bool,
}

impl<'a> ParentHint<'a> {
    /// A plain parent edge.
    pub const fn new(child: &'a str, parent: &'a str) -> Self {
        ParentHint {
            child,
            parent,
            inherit: false,
        }
    }

    /// A parent edge whose child mirrors the parent's value.
    pub const fn inheriting(child: &'a str, parent: &'a str) -> Self {
        ParentHint {
            child,
            parent,
            inherit: true,
        }
    }

    /// Turns inheritance on for this hint.
    pub const fn with_inherit(mut self) -> Self {
        self.inherit = true;
        self
    }
}

/// One visible row of the UI flattening.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiRow {
    /// Node index in the tree.
    pub index: usize,
    /// Full node id.
    pub id: String,
    /// Node depth, copied from [`OptionNode::depth`].
    pub depth: usize,
    /// `INDENT` repeated `depth` times.
    pub indent: String,
}

/// Serialized expansion state: which nodes were open when the menu closed.
///
/// Deserialization is bounded: more than [`MAX_EXPANSION_ENTRIES`] ids or one
/// id longer than [`MAX_ID_LEN`] is a serde error, not an allocation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExpansionState {
    /// Format version. `0` is accepted as legacy; anything above
    /// [`EXPANSION_STATE_VERSION`] is refused by
    /// [`OptionTree::apply_expansion_state`].
    #[serde(default = "default_expansion_version")]
    pub version: u32,
    /// Ids of expanded nodes, in tree order.
    #[serde(default, deserialize_with = "deserialize_expanded")]
    pub expanded: Vec<String>,
}

impl ExpansionState {
    /// An empty state at the current version.
    pub fn new() -> Self {
        ExpansionState {
            version: EXPANSION_STATE_VERSION,
            expanded: Vec::new(),
        }
    }
}

impl Default for ExpansionState {
    fn default() -> Self {
        Self::new()
    }
}

fn default_expansion_version() -> u32 {
    EXPANSION_STATE_VERSION
}

fn deserialize_expanded<'de, D>(deserializer: D) -> Result<Vec<String>, D::Error>
where
    D: Deserializer<'de>,
{
    struct ExpandedVisitor;

    impl<'de> Visitor<'de> for ExpandedVisitor {
        type Value = Vec<String>;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(
                formatter,
                "at most {MAX_EXPANSION_ENTRIES} expanded option ids of at most {MAX_ID_LEN} bytes"
            )
        }

        fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
        where
            A: SeqAccess<'de>,
        {
            let mut expanded: Vec<String> = Vec::new();
            while let Some(id) = seq.next_element::<String>()? {
                if expanded.len() >= MAX_EXPANSION_ENTRIES {
                    return Err(de::Error::custom(format!(
                        "expansion state carries more than {MAX_EXPANSION_ENTRIES} ids"
                    )));
                }
                if id.len() > MAX_ID_LEN {
                    return Err(de::Error::custom(format!(
                        "expanded id is {} bytes, cap is {MAX_ID_LEN}",
                        id.len()
                    )));
                }
                expanded.push(id);
            }
            Ok(expanded)
        }
    }

    deserializer.deserialize_seq(ExpandedVisitor)
}

/// What went wrong building or mutating an [`OptionTree`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TreeError {
    /// A dotted id had an empty segment (`"a..b"`, `".a"`, `""`).
    EmptySegment { id: String },
    /// The same full id appeared twice.
    DuplicateId { id: String },
    /// The node cap was reached.
    TooManyNodes { max: usize },
    /// A node would sit at or below [`MAX_DEPTH`].
    TooDeep { id: String, depth: usize, max: usize },
    /// An id is longer than [`MAX_ID_LEN`].
    IdTooLong { id: String, len: usize, max: usize },
    /// No node carries this id.
    UnknownId { id: String },
    /// A node index is outside the tree.
    UnknownIndex { index: usize, len: usize },
    /// Parent hints formed a loop (`a -> b -> a`).
    Cycle { ids: Vec<String> },
    /// A value was rejected by its spec.
    InvalidValue { id: String, message: String },
    /// The expansion state was written by a newer version.
    ExpansionVersion { got: u32, max: u32 },
    /// The expansion state carries more entries than the cap.
    ExpansionTooLarge { count: usize, max: usize },
}

impl fmt::Display for TreeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TreeError::EmptySegment { id } => {
                write!(f, "option id {id:?} has an empty path segment")
            }
            TreeError::DuplicateId { id } => write!(f, "option id {id:?} appears twice"),
            TreeError::TooManyNodes { max } => write!(f, "option tree exceeds {max} nodes"),
            TreeError::TooDeep { id, depth, max } => {
                write!(f, "option id {id:?} at depth {depth} hits the depth cap {max}")
            }
            TreeError::IdTooLong { id, len, max } => {
                write!(f, "option id is {len} bytes, cap is {max}: {id:?}")
            }
            TreeError::UnknownId { id } => write!(f, "no option with id {id:?}"),
            TreeError::UnknownIndex { index, len } => {
                write!(f, "node index {index} is out of range (len {len})")
            }
            TreeError::Cycle { ids } => {
                write!(f, "option parent hints form a cycle: {}", ids.join(" -> "))
            }
            TreeError::InvalidValue { id, message } => write!(f, "option {id:?}: {message}"),
            TreeError::ExpansionVersion { got, max } => {
                write!(f, "expansion state version {got} is newer than {max}")
            }
            TreeError::ExpansionTooLarge { count, max } => {
                write!(f, "expansion state has {count} entries, cap is {max}")
            }
        }
    }
}

impl std::error::Error for TreeError {}

/// Parent/child graph over a flat option list, plus per-node value, inheritance
/// and expansion state.
///
/// Build one with [`from_specs`](OptionTree::from_specs),
/// [`from_specs_with_hints`](OptionTree::from_specs_with_hints),
/// [`from_module`](OptionTree::from_module) or
/// [`from_registry`](OptionTree::from_registry). Node indices are stable for
/// the lifetime of the tree; ids index the same nodes.
#[derive(Debug, Clone, PartialEq)]
pub struct OptionTree {
    nodes: Vec<OptionNode>,
    index: HashMap<String, usize>,
    roots: Vec<usize>,
    values: Vec<OptionValue>,
    defaults: Vec<OptionValue>,
    overridden: Vec<bool>,
    inherits: Vec<bool>,
    expanded: Vec<bool>,
}

impl OptionTree {
    /// An empty tree.
    pub fn new() -> Self {
        OptionTree {
            nodes: Vec::new(),
            index: HashMap::new(),
            roots: Vec::new(),
            values: Vec::new(),
            defaults: Vec::new(),
            overridden: Vec::new(),
            inherits: Vec::new(),
            expanded: Vec::new(),
        }
    }

    /// Builds a forest from one flat spec list.
    ///
    /// Dotted keys nest; a missing intermediate row becomes a label node. Fails
    /// on empty segments, duplicate ids, over-long ids and over-deep paths.
    pub fn from_specs(specs: &[ConstOptionSpec]) -> Result<Self, TreeError> {
        Self::from_specs_with_hints(specs, &[])
    }

    /// [`from_specs`](OptionTree::from_specs) plus explicit parent edges.
    ///
    /// Hints are applied in order. A hint loop (including a self-parent) is
    /// rejected as [`TreeError::Cycle`] after all hints are applied.
    pub fn from_specs_with_hints(
        specs: &[ConstOptionSpec],
        hints: &[ParentHint<'_>],
    ) -> Result<Self, TreeError> {
        let mut tree = OptionTree::new();
        tree.add_specs(specs)?;
        for hint in hints {
            tree.apply_parent_hint(*hint)?;
        }
        tree.recompute_depths()?;
        Ok(tree)
    }

    /// Builds the tree of one registry module, ids exactly as the module
    /// declares them (no module prefix). Unknown module ids yield an empty tree.
    pub fn from_module(module_id: &str) -> Result<Self, TreeError> {
        Self::from_specs(crate::modules::module_options::module_options(module_id))
    }

    /// Builds one tree over the whole module registry: every
    /// [`REGISTRY`](crate::modules::REGISTRY) id is a root and its options hang
    /// below it (`"clock" -> "enabled"`), matching the installed-jar node
    /// paths. Modules without options keep an empty root.
    pub fn from_registry() -> Result<Self, TreeError> {
        let mut tree = OptionTree::new();
        for def in crate::modules::REGISTRY {
            let root = tree.push_node(
                def.id.to_owned(),
                ConstOptionSpec::new(def.id, FactoryMethod::Method15),
                None,
            )?;
            let specs = crate::modules::module_options::module_options(def.id);
            let module = OptionTree::from_specs(specs)?;
            tree.graft(root, &module)?;
        }
        tree.recompute_depths()?;
        Ok(tree)
    }

    // ---- structure -------------------------------------------------------

    /// Every node, in insertion order (parents before children).
    pub fn nodes(&self) -> &[OptionNode] {
        &self.nodes
    }

    /// Number of nodes.
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    /// True when there are no nodes.
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// Root node indices, in insertion order.
    pub fn root_nodes(&self) -> &[usize] {
        &self.roots
    }

    /// The node with this id.
    pub fn node(&self, id: &str) -> Option<&OptionNode> {
        self.index.get(id).map(|&index| &self.nodes[index])
    }

    /// The node at this index.
    pub fn node_at(&self, index: usize) -> Option<&OptionNode> {
        self.nodes.get(index)
    }

    /// Index of the node with this id.
    pub fn index_of(&self, id: &str) -> Result<usize, TreeError> {
        self.index
            .get(id)
            .copied()
            .ok_or_else(|| TreeError::UnknownId { id: id.to_owned() })
    }

    /// Children of the node with this id.
    pub fn children(&self, id: &str) -> Option<&[usize]> {
        self.index
            .get(id)
            .map(|&index| self.nodes[index].children.as_slice())
    }

    /// Children of the node at this index.
    pub fn children_at(&self, index: usize) -> Option<&[usize]> {
        self.nodes.get(index).map(|node| node.children.as_slice())
    }

    /// Depth of the node with this id.
    pub fn depth(&self, id: &str) -> Option<usize> {
        self.node(id).map(|node| node.depth)
    }

    /// Last path segment of the node at this index (`"chromaSpeed"`).
    pub fn label(&self, index: usize) -> Option<&str> {
        self.nodes.get(index).map(|node| {
            node.id
                .rsplit('.')
                .next()
                .unwrap_or(node.id.as_str())
        })
    }

    /// Finds a node by exact id, then by resolving the path segment by segment
    /// from the roots (first match at each level wins).
    pub fn find(&self, path: &str) -> Option<usize> {
        if let Some(&index) = self.index.get(path) {
            return Some(index);
        }
        if path.is_empty() {
            return None;
        }
        let mut current: Option<usize> = None;
        for segment in path.split('.') {
            if segment.is_empty() {
                return None;
            }
            let candidates: &[usize] = match current {
                Some(index) => &self.nodes[index].children,
                None => &self.roots,
            };
            current = candidates
                .iter()
                .copied()
                .find(|&candidate| self.label(candidate) == Some(segment));
            current?;
        }
        current
    }

    /// Depth-first pre-order over the whole forest, capped at `limit` nodes.
    pub fn walk_dfs(&self, limit: usize) -> Vec<usize> {
        let limit = limit.min(MAX_NODES);
        let mut out = Vec::new();
        for &root in &self.roots {
            if out.len() >= limit {
                break;
            }
            self.walk_dfs_into(root, limit, &mut out);
        }
        out
    }

    /// Depth-first pre-order over one subtree, capped at `limit` nodes.
    pub fn walk_dfs_from(&self, root: usize, limit: usize) -> Vec<usize> {
        if root >= self.nodes.len() {
            return Vec::new();
        }
        let mut out = Vec::new();
        self.walk_dfs_into(root, limit.min(MAX_NODES), &mut out);
        out
    }

    fn walk_dfs_into(&self, root: usize, limit: usize, out: &mut Vec<usize>) {
        let mut stack = vec![root];
        while let Some(index) = stack.pop() {
            if out.len() >= limit {
                return;
            }
            out.push(index);
            for &child in self.nodes[index].children.iter().rev() {
                stack.push(child);
            }
        }
    }

    /// Breadth-first order over the whole forest, capped at `limit` nodes.
    pub fn walk_bfs(&self, limit: usize) -> Vec<usize> {
        let limit = limit.min(MAX_NODES);
        let mut out = Vec::new();
        let mut queue: VecDeque<usize> = self.roots.iter().copied().collect();
        while let Some(index) = queue.pop_front() {
            if out.len() >= limit {
                break;
            }
            out.push(index);
            queue.extend(self.nodes[index].children.iter().copied());
        }
        out
    }

    /// Breadth-first order over one subtree, capped at `limit` nodes.
    pub fn walk_bfs_from(&self, root: usize, limit: usize) -> Vec<usize> {
        if root >= self.nodes.len() {
            return Vec::new();
        }
        let limit = limit.min(MAX_NODES);
        let mut out = Vec::new();
        let mut queue = VecDeque::from([root]);
        while let Some(index) = queue.pop_front() {
            if out.len() >= limit {
                break;
            }
            out.push(index);
            queue.extend(self.nodes[index].children.iter().copied());
        }
        out
    }

    // ---- visibility ------------------------------------------------------

    /// Nodes visible with the tree's own expansion state: roots, plus the
    /// children of every expanded node, recursively.
    pub fn visible(&self) -> Vec<usize> {
        let mut out = Vec::new();
        for &root in &self.roots {
            self.collect_visible_state(root, &mut out);
        }
        out
    }

    fn collect_visible_state(&self, index: usize, out: &mut Vec<usize>) {
        out.push(index);
        if self.expanded[index] {
            for &child in &self.nodes[index].children {
                self.collect_visible_state(child, out);
            }
        }
    }

    /// Nodes visible under an external expansion set.
    ///
    /// A node is visible only when every ancestor is in `expanded`; a child of
    /// a collapsed parent stays hidden even if the child itself is expanded.
    /// Unknown ids in the set are ignored.
    pub fn visible_options(&self, expanded: &HashSet<String>) -> Vec<usize> {
        let mut out = Vec::new();
        for &root in &self.roots {
            self.collect_visible_set(root, expanded, &mut out);
        }
        out
    }

    fn collect_visible_set(
        &self,
        index: usize,
        expanded: &HashSet<String>,
        out: &mut Vec<usize>,
    ) {
        out.push(index);
        if expanded.contains(self.nodes[index].id.as_str()) {
            for &child in &self.nodes[index].children {
                self.collect_visible_set(child, expanded, out);
            }
        }
    }

    /// Visible rows under an external expansion set, with depth and indent.
    pub fn flatten_for_ui(&self, expanded: &HashSet<String>) -> Vec<UiRow> {
        self.visible_options(expanded)
            .into_iter()
            .map(|index| {
                let node = &self.nodes[index];
                UiRow {
                    index,
                    id: node.id.clone(),
                    depth: node.depth,
                    indent: INDENT.repeat(node.depth),
                }
            })
            .collect()
    }

    /// [`flatten_for_ui`](OptionTree::flatten_for_ui) with the tree's own
    /// expansion state.
    pub fn flatten_expanded(&self) -> Vec<UiRow> {
        self.flatten_for_ui(&self.expanded_set())
    }

    /// The tree's expanded ids as a set.
    pub fn expanded_set(&self) -> HashSet<String> {
        self.nodes
            .iter()
            .enumerate()
            .filter(|(index, _)| self.expanded[*index])
            .map(|(_, node)| node.id.clone())
            .collect()
    }

    /// Case-insensitive search over full ids and labels.
    ///
    /// Every ancestor of a match is kept, and the result is in DFS order.
    /// An empty or whitespace-only query matches nothing.
    pub fn search(&self, query: &str) -> Vec<usize> {
        self.search_limited(query, MAX_NODES)
    }

    /// [`search`](OptionTree::search) capped at `limit` rows.
    pub fn search_limited(&self, query: &str, limit: usize) -> Vec<usize> {
        let needle = query.trim().to_ascii_lowercase();
        if needle.is_empty() {
            return Vec::new();
        }
        let mut keep = vec![false; self.nodes.len()];
        for (index, node) in self.nodes.iter().enumerate() {
            let label = self.label(index).unwrap_or(node.id.as_str());
            if node.id.to_ascii_lowercase().contains(&needle)
                || label.to_ascii_lowercase().contains(&needle)
            {
                keep[index] = true;
                let mut ancestor = node.parent;
                while let Some(parent) = ancestor {
                    keep[parent] = true;
                    ancestor = self.nodes[parent].parent;
                }
            }
        }
        self.walk_dfs(MAX_NODES)
            .into_iter()
            .filter(|&index| keep[index])
            .take(limit.min(MAX_NODES))
            .collect()
    }

    // ---- expansion -------------------------------------------------------

    /// Whether the node with this id is expanded.
    pub fn is_expanded(&self, id: &str) -> Option<bool> {
        self.index.get(id).map(|&index| self.expanded[index])
    }

    /// Sets the expansion flag of one node.
    pub fn set_expanded(&mut self, id: &str, expanded: bool) -> Result<(), TreeError> {
        let index = self.index_of(id)?;
        self.expanded[index] = expanded;
        Ok(())
    }

    /// Opens one node.
    pub fn expand(&mut self, id: &str) -> Result<(), TreeError> {
        self.set_expanded(id, true)
    }

    /// Closes one node.
    pub fn collapse(&mut self, id: &str) -> Result<(), TreeError> {
        self.set_expanded(id, false)
    }

    /// Flips one node; returns the new state.
    pub fn toggle_expanded(&mut self, id: &str) -> Result<bool, TreeError> {
        let index = self.index_of(id)?;
        self.expanded[index] = !self.expanded[index];
        Ok(self.expanded[index])
    }

    /// The current expansion state, in tree order.
    pub fn expansion_state(&self) -> ExpansionState {
        ExpansionState {
            version: EXPANSION_STATE_VERSION,
            expanded: self
                .nodes
                .iter()
                .enumerate()
                .filter(|(index, _)| self.expanded[*index])
                .map(|(_, node)| node.id.clone())
                .collect(),
        }
    }

    /// Replaces the expansion state from a serialized one.
    ///
    /// Unknown ids are skipped (the registry grew or shrank since the save),
    /// duplicates count once. Returns how many known nodes were expanded.
    pub fn apply_expansion_state(&mut self, state: &ExpansionState) -> Result<usize, TreeError> {
        if state.version > EXPANSION_STATE_VERSION {
            return Err(TreeError::ExpansionVersion {
                got: state.version,
                max: EXPANSION_STATE_VERSION,
            });
        }
        if state.expanded.len() > MAX_EXPANSION_ENTRIES {
            return Err(TreeError::ExpansionTooLarge {
                count: state.expanded.len(),
                max: MAX_EXPANSION_ENTRIES,
            });
        }
        for flag in &mut self.expanded {
            *flag = false;
        }
        let mut applied = 0usize;
        for id in &state.expanded {
            if id.len() > MAX_ID_LEN {
                return Err(TreeError::IdTooLong {
                    id: id.clone(),
                    len: id.len(),
                    max: MAX_ID_LEN,
                });
            }
            if let Some(&index) = self.index.get(id.as_str()) {
                if !self.expanded[index] {
                    self.expanded[index] = true;
                    applied += 1;
                }
            }
        }
        Ok(applied)
    }

    // ---- values ----------------------------------------------------------

    /// Current value of the node with this id.
    pub fn value(&self, id: &str) -> Option<&OptionValue> {
        self.index.get(id).map(|&index| &self.values[index])
    }

    /// Current value at this index.
    pub fn value_at(&self, index: usize) -> Option<&OptionValue> {
        self.values.get(index)
    }

    /// Spec default of the node with this id.
    pub fn default_value(&self, id: &str) -> Option<&OptionValue> {
        self.index.get(id).map(|&index| &self.defaults[index])
    }

    /// Whether the node's value was set explicitly since the last reset.
    pub fn is_overridden(&self, id: &str) -> Option<bool> {
        self.index.get(id).map(|&index| self.overridden[index])
    }

    /// Whether the node mirrors its parent's value.
    pub fn is_inheriting(&self, id: &str) -> Option<bool> {
        self.index.get(id).map(|&index| self.inherits[index])
    }

    /// Marks (or unmarks) one node as inheriting its parent's value.
    pub fn set_inherits(&mut self, id: &str, inherits: bool) -> Result<(), TreeError> {
        let index = self.index_of(id)?;
        self.inherits[index] = inherits;
        Ok(())
    }

    /// Sets one value, validating it against the node's spec.
    ///
    /// An explicit set makes the node independent (its `inherits` flag is
    /// cleared). The value is then copied into every descendant that still
    /// inherits: a non-inheriting child stops the propagation for its branch.
    ///
    /// Returns every node whose value changed, the target first.
    pub fn set_value(
        &mut self,
        id: &str,
        value: OptionValue,
    ) -> Result<Vec<usize>, TreeError> {
        let index = self.index_of(id)?;
        self.set_value_at(index, value)
    }

    /// [`set_value`](OptionTree::set_value) by node index.
    pub fn set_value_at(
        &mut self,
        index: usize,
        value: OptionValue,
    ) -> Result<Vec<usize>, TreeError> {
        let node = self.nodes.get(index).ok_or(TreeError::UnknownIndex {
            index,
            len: self.nodes.len(),
        })?;
        let id = node.id.clone();
        let spec = node.spec;
        let value = validate_value_for_spec(&spec, value).map_err(|error| {
            TreeError::InvalidValue {
                id: id.clone(),
                message: error.to_string(),
            }
        })?;
        self.values[index] = value.clone();
        self.overridden[index] = true;
        self.inherits[index] = false;
        let mut changed = vec![index];
        self.propagate(index, &value, &mut changed);
        Ok(changed)
    }

    fn propagate(&mut self, parent: usize, value: &OptionValue, changed: &mut Vec<usize>) {
        let child_count = self.nodes[parent].children.len();
        for position in 0..child_count {
            let child = self.nodes[parent].children[position];
            if !self.inherits[child] {
                continue;
            }
            self.values[child] = value.clone();
            self.overridden[child] = false;
            changed.push(child);
            self.propagate(child, value, changed);
        }
    }

    /// Resets one subtree to spec defaults.
    ///
    /// Values go back to their defaults, overrides clear, and every node in the
    /// subtree (the root included) is collapsed. Inheritance flags are
    /// structural and stay as they are. Returns the number of nodes reset.
    pub fn reset_subtree(&mut self, id: &str) -> Result<usize, TreeError> {
        let root = self.index_of(id)?;
        let indices = self.walk_dfs_from(root, MAX_NODES);
        for &index in &indices {
            self.values[index] = self.defaults[index].clone();
            self.overridden[index] = false;
            self.expanded[index] = false;
        }
        Ok(indices.len())
    }

    // ---- construction helpers -------------------------------------------

    fn push_node(
        &mut self,
        id: String,
        spec: ConstOptionSpec,
        parent: Option<usize>,
    ) -> Result<usize, TreeError> {
        if id.len() > MAX_ID_LEN {
            let len = id.len();
            return Err(TreeError::IdTooLong {
                id,
                len,
                max: MAX_ID_LEN,
            });
        }
        if self.nodes.len() >= MAX_NODES {
            return Err(TreeError::TooManyNodes { max: MAX_NODES });
        }
        if self.index.contains_key(&id) {
            return Err(TreeError::DuplicateId { id });
        }
        let depth = match parent {
            Some(parent) => self.nodes[parent].depth.saturating_add(1),
            None => 0,
        };
        if depth >= MAX_DEPTH {
            return Err(TreeError::TooDeep {
                id,
                depth,
                max: MAX_DEPTH,
            });
        }
        let index = self.nodes.len();
        let default = spec.default_value().unwrap_or_default();
        self.nodes.push(OptionNode {
            id: id.clone(),
            spec,
            children: Vec::new(),
            parent,
            depth,
        });
        self.index.insert(id, index);
        match parent {
            Some(parent) => self.nodes[parent].children.push(index),
            None => self.roots.push(index),
        }
        self.values.push(default.clone());
        self.defaults.push(default);
        self.overridden.push(false);
        self.inherits.push(false);
        self.expanded.push(false);
        Ok(index)
    }

    fn add_specs(&mut self, specs: &[ConstOptionSpec]) -> Result<(), TreeError> {
        let mut known: HashMap<String, ConstOptionSpec> = HashMap::with_capacity(specs.len());
        for spec in specs {
            validate_key(spec.key)?;
            if known.insert(spec.key.to_owned(), *spec).is_some() {
                return Err(TreeError::DuplicateId {
                    id: spec.key.to_owned(),
                });
            }
        }
        for spec in specs {
            let key: &'static str = spec.key;
            let mut parent: Option<usize> = None;
            let mut prefix = String::new();
            for segment in key.split('.') {
                if !prefix.is_empty() {
                    prefix.push('.');
                }
                prefix.push_str(segment);
                parent = Some(match self.index.get(&prefix).copied() {
                    Some(index) => index,
                    None => {
                        let node_spec = known
                            .get(prefix.as_str())
                            .copied()
                            .unwrap_or_else(|| {
                                ConstOptionSpec::new(segment, FactoryMethod::Method15)
                            });
                        self.push_node(prefix.clone(), node_spec, parent)?
                    }
                });
            }
            let last = parent.expect("a validated key has at least one segment");
            self.nodes[last].spec = *spec;
            let default = spec.default_value().unwrap_or_default();
            self.defaults[last] = default.clone();
            self.values[last] = default;
        }
        Ok(())
    }

    fn apply_parent_hint(&mut self, hint: ParentHint<'_>) -> Result<(), TreeError> {
        let child = self
            .index
            .get(hint.child)
            .copied()
            .ok_or_else(|| TreeError::UnknownId {
                id: hint.child.to_owned(),
            })?;
        let parent = self
            .index
            .get(hint.parent)
            .copied()
            .ok_or_else(|| TreeError::UnknownId {
                id: hint.parent.to_owned(),
            })?;
        if child == parent {
            return Err(TreeError::Cycle {
                ids: vec![hint.child.to_owned()],
            });
        }
        if self.nodes[child].parent == Some(parent) {
            self.inherits[child] = hint.inherit;
            return Ok(());
        }
        match self.nodes[child].parent {
            Some(old_parent) => self.nodes[old_parent].children.retain(|&index| index != child),
            None => self.roots.retain(|&index| index != child),
        }
        self.nodes[child].parent = Some(parent);
        self.nodes[parent].children.push(child);
        self.inherits[child] = hint.inherit;
        Ok(())
    }

    /// Rejects parent loops and recomputes roots and depths.
    fn recompute_depths(&mut self) -> Result<(), TreeError> {
        let len = self.nodes.len();
        // Colour walk on the parent pointers: 1 = on the current path, 2 = done.
        let mut state = vec![0u8; len];
        for start in 0..len {
            if state[start] == 2 {
                continue;
            }
            let mut path: Vec<usize> = Vec::new();
            let mut current = Some(start);
            while let Some(index) = current {
                match state[index] {
                    1 => {
                        let position =
                            path.iter().position(|&node| node == index).unwrap_or(0);
                        let ids: Vec<String> = path[position..]
                            .iter()
                            .map(|&node| self.nodes[node].id.clone())
                            .collect();
                        return Err(TreeError::Cycle { ids });
                    }
                    2 => break,
                    _ => {
                        state[index] = 1;
                        path.push(index);
                        current = self.nodes[index].parent;
                    }
                }
            }
            for index in path {
                state[index] = 2;
            }
        }
        self.roots = (0..len)
            .filter(|&index| self.nodes[index].parent.is_none())
            .collect();
        let mut depth = vec![usize::MAX; len];
        let mut stack = Vec::new();
        for &root in &self.roots {
            depth[root] = 0;
            stack.push(root);
        }
        while let Some(index) = stack.pop() {
            let current = depth[index];
            if current >= MAX_DEPTH {
                return Err(TreeError::TooDeep {
                    id: self.nodes[index].id.clone(),
                    depth: current,
                    max: MAX_DEPTH,
                });
            }
            self.nodes[index].depth = current;
            for &child in &self.nodes[index].children {
                if depth[child] != usize::MAX {
                    continue;
                }
                depth[child] = current + 1;
                stack.push(child);
            }
        }
        if let Some(index) = depth.iter().position(|&value| value == usize::MAX) {
            // Unreachable from any root: a parent loop the colour walk missed
            // cannot be traversed, so fail closed rather than hand back a tree
            // with orphaned nodes.
            return Err(TreeError::Cycle {
                ids: vec![self.nodes[index].id.clone()],
            });
        }
        Ok(())
    }

    /// Attaches every node of `other` under `parent`, prefixing ids with the
    /// parent's id.
    fn graft(&mut self, parent: usize, other: &OptionTree) -> Result<(), TreeError> {
        if parent >= self.nodes.len() {
            return Err(TreeError::UnknownIndex {
                index: parent,
                len: self.nodes.len(),
            });
        }
        let base = self.nodes[parent].id.clone();
        let mut mapping = Vec::with_capacity(other.nodes.len());
        for (old_index, node) in other.nodes.iter().enumerate() {
            let new_parent = match node.parent {
                Some(old_parent) => Some(mapping[old_parent]),
                None => Some(parent),
            };
            let new_index = self.push_node(
                format!("{base}.{}", node.id),
                node.spec,
                new_parent,
            )?;
            mapping.push(new_index);
            self.values[new_index] = other.values[old_index].clone();
            self.overridden[new_index] = other.overridden[old_index];
            self.inherits[new_index] = other.inherits[old_index];
            self.expanded[new_index] = other.expanded[old_index];
        }
        Ok(())
    }
}

impl Default for OptionTree {
    fn default() -> Self {
        Self::new()
    }
}

fn validate_key(key: &str) -> Result<(), TreeError> {
    if key.len() > MAX_ID_LEN {
        return Err(TreeError::IdTooLong {
            id: key.to_owned(),
            len: key.len(),
            max: MAX_ID_LEN,
        });
    }
    let mut segments = 0usize;
    for segment in key.split('.') {
        if segment.is_empty() {
            return Err(TreeError::EmptySegment { id: key.to_owned() });
        }
        segments += 1;
    }
    if segments > MAX_DEPTH {
        return Err(TreeError::TooDeep {
            id: key.to_owned(),
            depth: segments - 1,
            max: MAX_DEPTH,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_specs() -> Vec<ConstOptionSpec> {
        vec![
            ConstOptionSpec::new("enabled", FactoryMethod::Method7).with_default("true"),
            ConstOptionSpec::new("backgroundColor", FactoryMethod::Method8)
                .with_default("#FF112233"),
            ConstOptionSpec::new("backgroundColor.chroma", FactoryMethod::Method7)
                .with_default("false"),
            ConstOptionSpec::new("backgroundColor.chromaSpeed", FactoryMethod::Method4)
                .with_default("40")
                .with_range(1.0, 100.0),
            ConstOptionSpec::new("hud", FactoryMethod::Method15),
            ConstOptionSpec::new("hud.x", FactoryMethod::Method4).with_default("0"),
            ConstOptionSpec::new("hud.y", FactoryMethod::Method4).with_default("0"),
        ]
    }

    fn sample_tree() -> OptionTree {
        OptionTree::from_specs(&sample_specs()).expect("sample specs build")
    }

    fn ids<'a>(tree: &'a OptionTree, indices: &[usize]) -> Vec<&'a str> {
        indices
            .iter()
            .map(|&index| tree.node_at(index).expect("index exists").id.as_str())
            .collect()
    }

    #[test]
    fn builds_the_dotted_forest() {
        let tree = sample_tree();
        assert_eq!(tree.len(), 7);
        assert_eq!(ids(&tree, tree.root_nodes()), ["enabled", "backgroundColor", "hud"]);
        assert_eq!(tree.depth("enabled"), Some(0));
        assert_eq!(tree.depth("backgroundColor.chroma"), Some(1));
        assert_eq!(
            tree.node("backgroundColor.chroma").unwrap().parent,
            tree.find("backgroundColor")
        );
        // A prefix that is also a real spec keeps the real spec, not the label.
        assert_eq!(tree.node("backgroundColor").unwrap().spec.factory, FactoryMethod::Method8);
        // Synthetic intermediate nodes are labels.
        let synthetic = OptionTree::from_specs(&[ConstOptionSpec::new(
            "group.item",
            FactoryMethod::Method7,
        )
        .with_default("false")])
        .unwrap();
        assert_eq!(synthetic.node("group").unwrap().spec.factory, FactoryMethod::Method15);
    }

    #[test]
    fn walks_dfs_and_bfs_in_order() {
        let tree = sample_tree();
        assert_eq!(
            ids(&tree, &tree.walk_dfs(usize::MAX)),
            [
                "enabled",
                "backgroundColor",
                "backgroundColor.chroma",
                "backgroundColor.chromaSpeed",
                "hud",
                "hud.x",
                "hud.y",
            ]
        );
        assert_eq!(
            ids(&tree, &tree.walk_bfs(usize::MAX)),
            [
                "enabled",
                "backgroundColor",
                "hud",
                "backgroundColor.chroma",
                "backgroundColor.chromaSpeed",
                "hud.x",
                "hud.y",
            ]
        );
        assert_eq!(tree.walk_dfs(2).len(), 2);
        assert_eq!(ids(&tree, &tree.walk_dfs_from(tree.find("hud").unwrap(), 2)), ["hud", "hud.x"]);
        assert!(tree.walk_bfs_from(99, 10).is_empty());
    }

    #[test]
    fn visibility_respects_collapsed_parents() {
        let tree = sample_tree();
        let mut expanded = HashSet::new();
        assert_eq!(ids(&tree, &tree.visible_options(&expanded)), ["enabled", "backgroundColor", "hud"]);
        expanded.insert("backgroundColor".to_string());
        assert_eq!(
            ids(&tree, &tree.visible_options(&expanded)),
            ["enabled", "backgroundColor", "backgroundColor.chroma", "backgroundColor.chromaSpeed", "hud"]
        );
        // The child is expanded but its parent is collapsed: still hidden.
        expanded.insert("backgroundColor.chroma".to_string());
        expanded.remove("backgroundColor");
        assert_eq!(ids(&tree, &tree.visible_options(&expanded)), ["enabled", "backgroundColor", "hud"]);
        // An unknown id in the set is inert.
        expanded.insert("not-a-node".to_string());
        assert_eq!(ids(&tree, &tree.visible_options(&expanded)), ["enabled", "backgroundColor", "hud"]);
    }

    #[test]
    fn internal_expansion_drives_visibility_and_flattening() {
        let mut tree = sample_tree();
        tree.expand("hud").unwrap();
        assert_eq!(ids(&tree, &tree.visible()), ["enabled", "backgroundColor", "hud", "hud.x", "hud.y"]);
        let rows = tree.flatten_expanded();
        assert_eq!(rows.len(), 5);
        assert_eq!(rows[2].id, "hud");
        assert_eq!(rows[2].depth, 0);
        assert_eq!(rows[2].indent, "");
        assert_eq!(rows[3].depth, 1);
        assert_eq!(rows[3].indent, INDENT);
        assert_eq!(tree.toggle_expanded("hud").unwrap(), false);
        assert_eq!(tree.visible().len(), 3);
        assert!(tree.expand("nope").is_err());
    }

    #[test]
    fn search_keeps_ancestors() {
        let tree = sample_tree();
        assert_eq!(
            ids(&tree, &tree.search("chroma")),
            ["backgroundColor", "backgroundColor.chroma", "backgroundColor.chromaSpeed"]
        );
        assert_eq!(
            ids(&tree, &tree.search("SPEED")),
            ["backgroundColor", "backgroundColor.chromaSpeed"]
        );
        assert_eq!(ids(&tree, &tree.search("hud.y")), ["hud", "hud.y"]);
        assert!(tree.search("   ").is_empty());
        assert!(tree.search("no-such-thing").is_empty());
        assert_eq!(tree.search_limited("a", 1).len(), 1);
    }

    #[test]
    fn find_resolves_exact_and_segment_paths() {
        let tree = sample_tree();
        assert_eq!(tree.find("hud.x"), tree.find("hud.x"));
        assert!(tree.find("hud.x").is_some());
        assert!(tree.find("nope").is_none());
        assert!(tree.find("").is_none());
        assert!(tree.find("hud..x").is_none());
        assert_eq!(
            tree.node_at(tree.find("hud.x").unwrap()).unwrap().id,
            "hud.x"
        );
    }

    #[test]
    fn parent_hints_reparent_and_mark_inheritance() {
        let specs = [
            ConstOptionSpec::new("sound", FactoryMethod::Method12).with_default("none"),
            ConstOptionSpec::new("volume", FactoryMethod::Method4).with_default("25"),
        ];
        let hints = [ParentHint::inheriting("volume", "sound")];
        let tree = OptionTree::from_specs_with_hints(&specs, &hints).unwrap();
        let sound = tree.find("sound").unwrap();
        let volume = tree.find("volume").unwrap();
        assert_eq!(tree.root_nodes(), [sound]);
        assert_eq!(tree.children("sound").unwrap(), [volume]);
        assert_eq!(tree.depth("volume"), Some(1));
        assert!(tree.is_inheriting("volume").unwrap());
        assert!(!tree.is_inheriting("sound").unwrap());
    }

    #[test]
    fn set_value_propagates_only_through_inheriting_children() {
        let specs = [
            ConstOptionSpec::new("count", FactoryMethod::Method4).with_default("1"),
            ConstOptionSpec::new("child", FactoryMethod::Method4).with_default("1"),
            ConstOptionSpec::new("grandchild", FactoryMethod::Method4).with_default("1"),
            ConstOptionSpec::new("independent", FactoryMethod::Method4).with_default("1"),
        ];
        let hints = [
            ParentHint::inheriting("child", "count"),
            ParentHint::inheriting("grandchild", "child"),
            ParentHint::new("independent", "count"),
        ];
        let mut tree = OptionTree::from_specs_with_hints(&specs, &hints).unwrap();
        let changed = tree.set_value("count", OptionValue::Integer(7)).unwrap();
        assert_eq!(changed.len(), 3);
        assert_eq!(tree.value("count"), Some(&OptionValue::Integer(7)));
        assert_eq!(tree.value("child"), Some(&OptionValue::Integer(7)));
        assert_eq!(tree.value("grandchild"), Some(&OptionValue::Integer(7)));
        assert_eq!(tree.value("independent"), Some(&OptionValue::Integer(1)));
        // An explicit set on an inheriting child makes it independent.
        tree.set_value("child", OptionValue::Integer(3)).unwrap();
        assert!(!tree.is_inheriting("child").unwrap());
        tree.set_value("count", OptionValue::Integer(9)).unwrap();
        assert_eq!(tree.value("child"), Some(&OptionValue::Integer(3)));
        assert_eq!(tree.value("grandchild"), Some(&OptionValue::Integer(3)));
        assert_eq!(tree.is_overridden("child"), Some(true));
        assert_eq!(tree.is_overridden("grandchild"), Some(false));
        // A value the spec refuses is an error, not a stored value.
        assert!(matches!(
            tree.set_value("count", OptionValue::Boolean(true)),
            Err(TreeError::InvalidValue { .. })
        ));
        assert_eq!(tree.value("count"), Some(&OptionValue::Integer(9)));
    }

    #[test]
    fn reset_subtree_restores_defaults_and_collapses() {
        let mut tree = sample_tree();
        tree.set_value("backgroundColor.chroma", OptionValue::Boolean(true)).unwrap();
        tree.set_value("backgroundColor.chromaSpeed", OptionValue::Integer(80)).unwrap();
        tree.expand("backgroundColor").unwrap();
        tree.expand("backgroundColor.chroma").unwrap();
        let reset = tree.reset_subtree("backgroundColor").unwrap();
        assert_eq!(reset, 3);
        assert_eq!(tree.value("backgroundColor.chroma"), tree.default_value("backgroundColor.chroma"));
        assert_eq!(tree.value("backgroundColor.chromaSpeed"), tree.default_value("backgroundColor.chromaSpeed"));
        assert!(!tree.is_expanded("backgroundColor").unwrap());
        assert!(!tree.is_expanded("backgroundColor.chroma").unwrap());
        assert_eq!(tree.is_overridden("backgroundColor.chroma"), Some(false));
    }

    #[test]
    fn parent_hint_cycles_are_errors_not_hangs() {
        let hints = [ParentHint::new("hud.x", "hud.y"), ParentHint::new("hud.y", "hud.x")];
        assert!(matches!(
            OptionTree::from_specs_with_hints(&sample_specs(), &hints),
            Err(TreeError::Cycle { .. })
        ));
        let self_hint = [ParentHint::new("hud", "hud")];
        assert!(matches!(
            OptionTree::from_specs_with_hints(&sample_specs(), &self_hint),
            Err(TreeError::Cycle { .. })
        ));
        let unknown = [ParentHint::new("hud", "nope")];
        assert!(matches!(
            OptionTree::from_specs_with_hints(&sample_specs(), &unknown),
            Err(TreeError::UnknownId { .. })
        ));
    }

    #[test]
    fn depth_cap_is_enforced_and_bounded() {
        let deep: &'static str = "a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a";
        assert_eq!(deep.split('.').count(), MAX_DEPTH + 1);
        let specs = [ConstOptionSpec::new(deep, FactoryMethod::Method7).with_default("false")];
        assert!(matches!(OptionTree::from_specs(&specs), Err(TreeError::TooDeep { .. })));
        let at_cap: &'static str = &deep[..deep.len() - 2];
        assert_eq!(at_cap.split('.').count(), MAX_DEPTH);
        let specs = [ConstOptionSpec::new(at_cap, FactoryMethod::Method7).with_default("false")];
        let tree = OptionTree::from_specs(&specs).unwrap();
        assert_eq!(tree.len(), MAX_DEPTH);
        assert_eq!(tree.depth(at_cap), Some(MAX_DEPTH - 1));
    }

    #[test]
    fn malformed_and_duplicate_ids_are_rejected() {
        let duplicate = [
            ConstOptionSpec::new("a", FactoryMethod::Method7),
            ConstOptionSpec::new("a", FactoryMethod::Method7),
        ];
        assert!(matches!(OptionTree::from_specs(&duplicate), Err(TreeError::DuplicateId { .. })));
        let empty_segment = [ConstOptionSpec::new("a..b", FactoryMethod::Method7)];
        assert!(matches!(
            OptionTree::from_specs(&empty_segment),
            Err(TreeError::EmptySegment { .. })
        ));
        let empty = [ConstOptionSpec::new("", FactoryMethod::Method7)];
        assert!(matches!(OptionTree::from_specs(&empty), Err(TreeError::EmptySegment { .. })));
        assert!(OptionTree::from_specs(&[]).unwrap().is_empty());
    }

    #[test]
    fn expansion_state_serializes_and_reapplies() {
        let mut tree = sample_tree();
        tree.expand("backgroundColor").unwrap();
        tree.expand("hud.x").unwrap();
        let state = tree.expansion_state();
        assert_eq!(state.expanded.len(), 2);
        let json = serde_json::to_string(&state).unwrap();
        let parsed: ExpansionState = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed, state);
        let mut fresh = sample_tree();
        assert_eq!(fresh.apply_expansion_state(&parsed).unwrap(), 2);
        assert_eq!(fresh.expansion_state(), parsed);
        assert!(fresh.is_expanded("backgroundColor").unwrap());
        assert!(!fresh.is_expanded("hud").unwrap());
        // A saved id that no longer exists is skipped, not fatal.
        let stale = ExpansionState {
            version: EXPANSION_STATE_VERSION,
            expanded: vec!["gone".to_string(), "hud".to_string()],
        };
        assert_eq!(fresh.apply_expansion_state(&stale).unwrap(), 1);
        assert!(fresh.is_expanded("hud").unwrap());
        // A state from the future is refused.
        let future = ExpansionState {
            version: EXPANSION_STATE_VERSION + 1,
            expanded: Vec::new(),
        };
        assert!(matches!(
            fresh.apply_expansion_state(&future),
            Err(TreeError::ExpansionVersion { .. })
        ));
    }

    #[test]
    fn expansion_deserialization_is_bounded() {
        let too_many = ExpansionState {
            version: EXPANSION_STATE_VERSION,
            expanded: vec!["x".to_string(); MAX_EXPANSION_ENTRIES + 1],
        };
        let json = serde_json::to_string(&too_many).unwrap();
        assert!(serde_json::from_str::<ExpansionState>(&json).is_err());
        let too_long = ExpansionState {
            version: EXPANSION_STATE_VERSION,
            expanded: vec!["x".repeat(MAX_ID_LEN + 1)],
        };
        let json = serde_json::to_string(&too_long).unwrap();
        assert!(serde_json::from_str::<ExpansionState>(&json).is_err());
        // Missing fields take their defaults.
        let empty: ExpansionState = serde_json::from_str("{}").unwrap();
        assert_eq!(empty.version, EXPANSION_STATE_VERSION);
        assert!(empty.expanded.is_empty());
    }

    #[test]
    fn registry_tree_wraps_module_options() {
        let tree = OptionTree::from_registry().unwrap();
        assert_eq!(tree.root_nodes().len(), crate::modules::REGISTRY.len());
        assert_eq!(
            tree.len(),
            crate::modules::module_options::option_count() + crate::modules::REGISTRY.len()
        );
        assert!(tree.find("clock.enabled").is_some());
        // An optionless registry row is still a root.
        assert!(tree.find("servercommandconfig").is_some());
        assert!(tree.children("servercommandconfig").unwrap().is_empty());
        let clock = OptionTree::from_module("clock").unwrap();
        assert_eq!(clock.len(), crate::modules::module_options::module_options("clock").len());
        assert!(clock.find("enabled").is_some());
        assert!(OptionTree::from_module("no-such-module").unwrap().is_empty());
    }
}
