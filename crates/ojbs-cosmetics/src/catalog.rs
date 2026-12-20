//! Offline query/stats over Lunar's local `cosmetics.json` catalogue.
//!
//! Parsing goes through [`CosmeticCatalog`] and asset presence through
//! [`resolve_local_asset`], so a hostile catalogue can only ever produce bounded ASCII
//! output and never touches paths outside the Lunar install. Every entry point fails
//! closed: a missing or malformed catalogue is an error, never a partial result.
//! Catalogue size and entry count have no roof; only the file actually being readable
//! JSON of the expected shape matters.

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use ojbs_core::cosmetics::{resolve_local_asset, CosmeticCatalog, CosmeticCatalogEntry};

/// Default row count for a query.
pub const DEFAULT_QUERY_LIMIT: usize = 200;

/// Why a local catalogue could not be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CatalogError {
    /// No regular file at the expected path.
    Missing(PathBuf),
    /// The file was too large to use. Retained for API compatibility; loading no
    /// longer enforces a byte cap.
    TooLarge { path: PathBuf, bytes: u64, max: u64 },
    /// The file exists but could not be read.
    Read { path: PathBuf, error: String },
    /// The file is not a valid catalogue array.
    Parse { path: PathBuf, error: String },
    /// The parsed catalogue had too many entries. Retained for API compatibility;
    /// loading no longer enforces an entry cap.
    TooManyEntries { path: PathBuf, entries: usize, max: usize },
}

impl fmt::Display for CatalogError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing(path) => write!(f, "catalogue not found at {}", path.display()),
            Self::TooLarge { path, bytes, max } => {
                write!(f, "catalogue {} is {bytes} bytes (cap {max})", path.display())
            }
            Self::Read { path, error } => write!(f, "cannot read {}: {error}", path.display()),
            Self::Parse { path, error } => {
                write!(f, "invalid catalogue {}: {error}", path.display())
            }
            Self::TooManyEntries { path, entries, max } => {
                write!(f, "catalogue {} has {entries} entries (cap {max})", path.display())
            }
        }
    }
}

impl std::error::Error for CatalogError {}

/// Load and validate a catalogue file, returning it with its on-disk size in bytes.
pub fn load_catalog_file(path: &Path) -> Result<(CosmeticCatalog, u64), CatalogError> {
    let metadata = match fs::metadata(path) {
        Ok(metadata) => metadata,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err(CatalogError::Missing(path.to_path_buf()));
        }
        Err(e) => {
            return Err(CatalogError::Read {
                path: path.to_path_buf(),
                error: e.to_string(),
            });
        }
    };
    if !metadata.is_file() {
        return Err(CatalogError::Missing(path.to_path_buf()));
    }
    let bytes = metadata.len();
    let text = fs::read_to_string(path).map_err(|e| CatalogError::Read {
        path: path.to_path_buf(),
        error: e.to_string(),
    })?;
    let catalog = CosmeticCatalog::from_json_str(&text).map_err(|e| CatalogError::Parse {
        path: path.to_path_buf(),
        error: e.to_string(),
    })?;
    Ok((catalog, bytes))
}

/// Sort order for a catalogue query.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CatalogSort {
    /// Ascending cosmetic id (catalogue order).
    #[default]
    Id,
    /// Case-insensitive name, id as the tie-breaker.
    Name,
}

impl CatalogSort {
    pub fn parse(value: &str) -> Option<Self> {
        match value.to_ascii_lowercase().as_str() {
            "id" => Some(Self::Id),
            "name" => Some(Self::Name),
            _ => None,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Id => "id",
            Self::Name => "name",
        }
    }
}

/// Filters for [`query_catalog`]. Unset fields match everything.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogQuery {
    /// Exact category, case-insensitive (`cloak`, `dragon_wings`, `hat`, ...).
    pub category: Option<String>,
    /// `Some(true)` = GeckoLib only, `Some(false)` = non-GeckoLib only.
    pub geckolib: Option<bool>,
    /// Case-insensitive name substring.
    pub name: Option<String>,
    /// `Some(true)` = local asset file exists, `Some(false)` = it is missing.
    pub asset_present: Option<bool>,
    pub sort: CatalogSort,
    /// Requested rows; the caller's own bound on how many to print.
    pub limit: usize,
}

impl Default for CatalogQuery {
    fn default() -> Self {
        Self {
            category: None,
            geckolib: None,
            name: None,
            asset_present: None,
            sort: CatalogSort::Id,
            limit: DEFAULT_QUERY_LIMIT,
        }
    }
}

impl CatalogQuery {
    /// The effective row count: exactly what the caller asked for.
    pub fn effective_limit(&self) -> usize {
        self.limit
    }
}

/// One filtered catalogue entry, ready for display.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogRow {
    pub id: i64,
    pub name: String,
    pub category: String,
    pub slots: Vec<String>,
    pub resource_kind: &'static str,
    /// A local file for `resource` exists under the Lunar install.
    pub asset_ok: bool,
}

/// Result of [`query_catalog`]: the printed rows plus the full match count.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogQueryResult {
    pub rows: Vec<CatalogRow>,
    /// Entries matching every filter, before the row cap.
    pub matched: usize,
    /// Entries in the loaded catalogue.
    pub catalog_entries: usize,
    /// Effective row cap used for this query.
    pub limit: usize,
}

impl CatalogQueryResult {
    pub fn printed(&self) -> usize {
        self.rows.len()
    }

    /// Matches that were not printed because of the row cap.
    pub fn more(&self) -> usize {
        self.matched.saturating_sub(self.rows.len())
    }
}

/// Filter, sort and cap `catalog`. Asset presence is resolved through
/// [`resolve_local_asset`]; without a Lunar root every entry reports `asset_ok = false`
/// (so `asset_present: Some(true)` matches nothing rather than lying).
pub fn query_catalog(
    catalog: &CosmeticCatalog,
    lunar_root: Option<&Path>,
    query: &CatalogQuery,
) -> CatalogQueryResult {
    let name_filter = query
        .name
        .as_ref()
        .map(|name| name.to_ascii_lowercase());
    let mut rows: Vec<CatalogRow> = Vec::new();
    for entry in catalog.entries() {
        if let Some(category) = &query.category {
            if !entry.category.eq_ignore_ascii_case(category) {
                continue;
            }
        }
        if let Some(geckolib) = query.geckolib {
            if entry.geckolib_cosmetic != geckolib {
                continue;
            }
        }
        if let Some(needle) = &name_filter {
            if !entry.name.to_ascii_lowercase().contains(needle) {
                continue;
            }
        }
        let asset = lunar_root.and_then(|root| resolve_local_asset(root, &entry.resource));
        if let Some(present) = query.asset_present {
            if asset.is_some() != present {
                continue;
            }
        }
        rows.push(CatalogRow {
            id: entry.id,
            name: entry.name.clone(),
            category: entry.category.clone(),
            slots: entry.slots.clone(),
            resource_kind: entry.resource_kind(),
            asset_ok: asset.is_some(),
        });
    }
    let matched = rows.len();
    match query.sort {
        CatalogSort::Id => rows.sort_by_key(|row| row.id),
        CatalogSort::Name => rows.sort_by_key(|row| (row.name.to_ascii_lowercase(), row.id)),
    }
    let limit = query.effective_limit();
    rows.truncate(limit);
    CatalogQueryResult {
        rows,
        matched,
        catalog_entries: catalog.len(),
        limit,
    }
}

/// Sanitise `text` to printable ASCII and cut it to at most `max` characters
/// (`...` marks a cut when there is room). Always returns at most `max` bytes.
pub fn ascii_bounded(text: &str, max: usize) -> String {
    if max == 0 {
        return String::new();
    }
    let mut out = String::with_capacity(max);
    let mut chars = text.chars();
    for _ in 0..max {
        match chars.next() {
            Some(ch) => out.push(if ch.is_ascii_graphic() || ch == ' ' {
                ch
            } else if ch.is_ascii_whitespace() {
                ' '
            } else {
                '?'
            }),
            None => return out,
        }
    }
    if chars.next().is_some() {
        if max > 3 {
            out.truncate(max - 3);
            out.push_str("...");
        }
    }
    out
}

/// Compact ASCII table for a query result (header, capped rows, `... (N more)` tail).
pub fn format_query_table(result: &CatalogQueryResult) -> String {
    let mut out = format!(
        "{:<7} {:<30} {:<16} {:<20} {:<9} asset",
        "id", "name", "category", "slots", "kind"
    );
    for row in &result.rows {
        let slots = if row.slots.is_empty() {
            "-".to_string()
        } else {
            row.slots.join(",")
        };
        out.push('\n');
        out.push_str(&format!(
            "{:<7} {:<30} {:<16} {:<20} {:<9} {}",
            row.id,
            ascii_bounded(&row.name, 30),
            ascii_bounded(&row.category, 16),
            ascii_bounded(&slots, 20),
            row.resource_kind,
            if row.asset_ok { "ok" } else { "missing" },
        ));
    }
    let more = result.more();
    if more > 0 {
        out.push('\n');
        out.push_str(&format!("... ({more} more)"));
    }
    out
}

/// Aggregate counts for the `catalog stats` command.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CatalogStats {
    pub entries: usize,
    /// Size of the catalogue file on disk.
    pub catalog_bytes: u64,
    /// Entries per [`ojbs_core::cosmetics::CosmeticCatalogEntry::resource_kind`].
    pub kind_counts: BTreeMap<String, usize>,
    pub geckolib: usize,
    pub image: usize,
    /// Entries whose `lunar:` resource resolves to a local file.
    pub assets_present: usize,
    pub assets_missing: usize,
    pub categories: BTreeMap<String, usize>,
    /// Entries with an empty `category` field.
    pub uncategorized: usize,
}

impl CatalogStats {
    /// Share of entries with a local asset, in whole percent.
    pub fn asset_percent(&self) -> usize {
        if self.entries == 0 {
            0
        } else {
            self.assets_present.saturating_mul(100) / self.entries
        }
    }
}

/// Count per-category, per-kind and local-asset coverage for `catalog`.
pub fn catalog_stats(
    catalog: &CosmeticCatalog,
    lunar_root: Option<&Path>,
    catalog_bytes: u64,
) -> CatalogStats {
    let mut stats = CatalogStats {
        entries: catalog.len(),
        catalog_bytes,
        categories: catalog.category_counts(),
        ..Default::default()
    };
    for entry in catalog.entries() {
        let kind = entry.resource_kind();
        *stats.kind_counts.entry(kind.to_string()).or_insert(0) += 1;
        if entry.geckolib_cosmetic {
            stats.geckolib += 1;
        }
        if kind == "image" {
            stats.image += 1;
        }
        if entry.category.is_empty() {
            stats.uncategorized += 1;
        }
        if lunar_root
            .and_then(|root| resolve_local_asset(root, &entry.resource))
            .is_some()
        {
            stats.assets_present += 1;
        }
    }
    stats.assets_missing = stats.entries.saturating_sub(stats.assets_present);
    stats
}

// ---------------------------------------------------------------------------
// Own-all availability projection.
//
// The local install carries no owned lists, so a Locker built from it renders zero
// cosmetics. Policy is gate nothing: every catalogue entry is available and owned.
// This projection is the single source for that view - sorted per-category id lists
// for the UI's tab counts and one pipe row per entry for the Java helper's payload.
// ---------------------------------------------------------------------------

/// Hard ceiling on the entries one own-all projection carries.
pub const OWN_ALL_MAX_ENTRIES: usize = 20_000;
/// Longest name kept in a Locker row.
pub const LOCKER_NAME_MAX: usize = 64;
/// Longest category kept in a Locker row.
pub const LOCKER_CATEGORY_MAX: usize = 48;
/// Longest asset path kept in a Locker row.
pub const LOCKER_ASSET_MAX: usize = 180;
/// Longest single colour or tag kept in a Locker row.
pub const LOCKER_TOKEN_MAX: usize = 24;
/// Most colours kept per Locker row.
pub const LOCKER_COLORS_MAX: usize = 16;
/// Most tags kept per Locker row.
pub const LOCKER_TAGS_MAX: usize = 16;
/// Fields in one Locker row: id, name, category, kind, asset, animated, scalable,
/// colors, tags, owned, equipped, favourite.
pub const LOCKER_ROW_FIELDS: usize = 12;
/// Category key used when an entry carries no category.
pub const LOCKER_UNCATEGORIZED: &str = "uncategorized";

/// One catalogue entry in the Locker's own-all view: available and owned, never
/// equipped or favourited by default, with its colour/tag metadata kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AvailableCosmetic {
    pub id: i64,
    pub name: String,
    pub category: String,
    /// [`CosmeticCatalogEntry::resource_kind`] of the entry.
    pub kind: &'static str,
    /// `lunar:cosmetics/...` resource path.
    pub asset: String,
    pub animated: bool,
    pub scalable: bool,
    pub colors: Vec<String>,
    pub tags: Vec<String>,
    pub owned: bool,
    pub equipped: bool,
    pub favourite: bool,
}

impl AvailableCosmetic {
    /// The category key, [`LOCKER_UNCATEGORIZED`] when the entry has none.
    pub fn category_key(&self) -> &str {
        if self.category.is_empty() {
            LOCKER_UNCATEGORIZED
        } else {
            &self.category
        }
    }

    /// Lunar Locker provider row:
    /// `id|name|category|kind|asset|animated|scalable|colors|tags|owned|equipped|favourite`.
    ///
    /// `colors` and `tags` are comma-joined (empty when absent); booleans are
    /// `true`/`false`. Fields never contain the separator: a `|` inside a catalogue
    /// string becomes `/` for text and `_` for list tokens.
    pub fn locker_row(&self) -> String {
        format!(
            "{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
            self.id,
            self.name,
            self.category_key(),
            self.kind,
            self.asset,
            self.animated,
            self.scalable,
            self.colors.join(","),
            self.tags.join(","),
            self.owned,
            self.equipped,
            self.favourite
        )
    }
}

/// Per-category id lists of an own-all projection. Every id is both available and
/// owned; the lists stay separate so a future gated policy can diverge them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CategoryAvailability {
    pub available: Vec<i64>,
    pub owned: Vec<i64>,
}

impl CategoryAvailability {
    /// Number of owned ids in the category.
    pub fn owned_count(&self) -> usize {
        self.owned.len()
    }
}

/// The whole own-all projection: entries sorted by id plus their per-category index.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OwnAllProjection {
    /// Projected entries, ascending id.
    pub items: Vec<AvailableCosmetic>,
    /// Category key -> id lists; keys and ids sorted.
    pub by_category: BTreeMap<String, CategoryAvailability>,
    /// Catalogue entries left out because of the entry cap.
    pub skipped: usize,
}

impl OwnAllProjection {
    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// First entry with `id` (entries are sorted, so this is a binary search).
    pub fn get(&self, id: i64) -> Option<&AvailableCosmetic> {
        self.items
            .binary_search_by_key(&id, |item| item.id)
            .ok()
            .map(|index| &self.items[index])
    }

    /// Category -> available ids, sorted by category and id.
    pub fn available_by_category(&self) -> BTreeMap<String, Vec<i64>> {
        self.by_category
            .iter()
            .map(|(category, availability)| (category.clone(), availability.available.clone()))
            .collect()
    }

    /// Category -> owned ids, sorted by category and id.
    pub fn owned_by_category(&self) -> BTreeMap<String, Vec<i64>> {
        self.by_category
            .iter()
            .map(|(category, availability)| (category.clone(), availability.owned.clone()))
            .collect()
    }

    /// Category -> owned count, sorted by category.
    pub fn category_counts(&self) -> BTreeMap<String, usize> {
        self.by_category
            .iter()
            .map(|(category, availability)| (category.clone(), availability.owned_count()))
            .collect()
    }

    /// Every Locker row, in the same deterministic order as [`Self::items`].
    pub fn locker_rows(&self) -> impl Iterator<Item = String> + '_ {
        self.items.iter().map(AvailableCosmetic::locker_row)
    }
}

/// Project every catalogue entry as available and owned, capped at
/// [`OWN_ALL_MAX_ENTRIES`].
pub fn own_all_projection(catalog: &CosmeticCatalog) -> OwnAllProjection {
    own_all_projection_limited(catalog, OWN_ALL_MAX_ENTRIES)
}

/// [`own_all_projection`] with an explicit bound (clamped to [`OWN_ALL_MAX_ENTRIES`]).
///
/// Entries are visited in ascending id order regardless of catalogue input order, so
/// the item list, the category lists and the emitted rows are deterministic. Ids past
/// the cap are counted in [`OwnAllProjection::skipped`], never silently dropped.
pub fn own_all_projection_limited(
    catalog: &CosmeticCatalog,
    max_entries: usize,
) -> OwnAllProjection {
    let cap = max_entries.min(OWN_ALL_MAX_ENTRIES);
    let mut entries: Vec<&CosmeticCatalogEntry> = catalog.entries().collect();
    entries.sort_by_key(|entry| entry.id);
    let total = entries.len();
    let mut projection = OwnAllProjection::default();
    for entry in entries.into_iter().take(cap) {
        let item = project_entry(entry);
        let category = item.category_key().to_string();
        let availability = projection.by_category.entry(category).or_default();
        availability.available.push(item.id);
        availability.owned.push(item.id);
        projection.items.push(item);
    }
    projection.skipped = total.saturating_sub(projection.items.len());
    projection
}

fn project_entry(entry: &CosmeticCatalogEntry) -> AvailableCosmetic {
    AvailableCosmetic {
        id: entry.id,
        name: row_field(&entry.name, LOCKER_NAME_MAX),
        category: row_field(&entry.category, LOCKER_CATEGORY_MAX),
        kind: entry.resource_kind(),
        asset: row_field(&entry.resource, LOCKER_ASSET_MAX),
        animated: entry.animated,
        scalable: entry.scalable,
        colors: row_tokens(&entry.colors, LOCKER_COLORS_MAX),
        tags: row_tokens(&entry.tags, LOCKER_TAGS_MAX),
        owned: true,
        equipped: false,
        favourite: false,
    }
}

/// One free-text row field: trimmed, separator-safe, ASCII, bounded.
fn row_field(text: &str, max: usize) -> String {
    ascii_bounded(&text.trim().replace('|', "/"), max)
}

/// One list-token row field: trimmed, no separator or list comma, ASCII, bounded.
fn row_token(text: &str) -> String {
    ascii_bounded(&text.trim().replace(['|', ','], "_"), LOCKER_TOKEN_MAX)
}

/// Bounded list tokens for one row field; empty tokens are dropped.
fn row_tokens(values: &[String], max: usize) -> Vec<String> {
    let mut out = Vec::new();
    for value in values {
        if out.len() >= max {
            break;
        }
        let token = row_token(value);
        if !token.is_empty() {
            out.push(token);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const SYNTHETIC: &str = r#"[
        {"id":1,"name":"Alpha Cloak","resource":"lunar:cosmetics/cloaks/alpha.webp","category":"cloak","slots":["cloak"],"geckolibCosmetic":false},
        {"id":2,"name":"Beta Wings","resource":"lunar:cosmetics/wings/beta.gek.json","category":"dragon_wings","slots":["wings","back"],"geckolibCosmetic":true},
        {"id":3,"name":"Gamma Hat","resource":"lunar:cosmetics/hats/gamma.webp","category":"hat","slots":[],"geckolibCosmetic":false},
        {"id":4,"name":"alpha Emote","resource":"lunar:cosmetics/emotes/alpha.gek.json","category":"emote","slots":["emote"],"geckolibCosmetic":true}
    ]"#;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "ojbs-cosmetics-catalog-{tag}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_catalog(dir: &Path, json: &str) -> PathBuf {
        let path = dir.join("cosmetics.json");
        std::fs::write(&path, json).unwrap();
        path
    }

    /// Fake install with exactly one cached asset (id 1, `cloaks/alpha.webp`).
    fn fake_lunar_root(dir: &Path) -> PathBuf {
        let root = dir.join("lunar");
        let asset_dir = root
            .join("jit")
            .join("assets")
            .join("lunar-jit")
            .join("cosmetics")
            .join("cloaks");
        std::fs::create_dir_all(&asset_dir).unwrap();
        std::fs::write(asset_dir.join("alpha.webp"), b"webp").unwrap();
        root
    }

    fn synthetic(dir: &Path) -> (CosmeticCatalog, PathBuf, PathBuf) {
        let path = write_catalog(dir, SYNTHETIC);
        let (catalog, bytes) = load_catalog_file(&path).unwrap();
        assert_eq!(bytes, SYNTHETIC.len() as u64);
        let root = fake_lunar_root(dir);
        (catalog, root, path)
    }

    fn ids(result: &CatalogQueryResult) -> Vec<i64> {
        result.rows.iter().map(|row| row.id).collect()
    }

    #[test]
    fn query_no_filters_is_catalog_order_and_complete() {
        let dir = temp_dir("all");
        let (catalog, root, _) = synthetic(&dir);
        let result = query_catalog(&catalog, Some(&root), &CatalogQuery::default());
        assert_eq!(result.catalog_entries, 4);
        assert_eq!(result.matched, 4);
        assert_eq!(result.printed(), 4);
        assert_eq!(result.more(), 0);
        assert_eq!(ids(&result), vec![1, 2, 3, 4]);
        assert!(result.rows[0].asset_ok);
        assert!(!result.rows[1].asset_ok);
        assert_eq!(result.rows[1].resource_kind, "geckolib");
        assert_eq!(result.rows[0].resource_kind, "image");
        assert_eq!(result.rows[1].slots, vec!["wings", "back"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn query_category_filter_is_exact_and_case_insensitive() {
        let dir = temp_dir("category");
        let (catalog, root, _) = synthetic(&dir);
        let query = |category: &str| CatalogQuery {
            category: Some(category.to_string()),
            ..Default::default()
        };
        assert_eq!(ids(&query_catalog(&catalog, Some(&root), &query("cloak"))), vec![1]);
        assert_eq!(ids(&query_catalog(&catalog, Some(&root), &query("CLOAK"))), vec![1]);
        assert_eq!(
            ids(&query_catalog(&catalog, Some(&root), &query("dragon_wings"))),
            vec![2]
        );
        assert_eq!(ids(&query_catalog(&catalog, Some(&root), &query("hat"))), vec![3]);
        let none = query_catalog(&catalog, Some(&root), &query("clo"));
        assert_eq!(none.matched, 0);
        assert!(none.rows.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn query_geckolib_filter_both_values() {
        let dir = temp_dir("geckolib");
        let (catalog, root, _) = synthetic(&dir);
        let geckolib = CatalogQuery {
            geckolib: Some(true),
            ..Default::default()
        };
        let image = CatalogQuery {
            geckolib: Some(false),
            ..Default::default()
        };
        assert_eq!(ids(&query_catalog(&catalog, Some(&root), &geckolib)), vec![2, 4]);
        assert_eq!(ids(&query_catalog(&catalog, Some(&root), &image)), vec![1, 3]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn query_name_substring_is_case_insensitive() {
        let dir = temp_dir("name");
        let (catalog, root, _) = synthetic(&dir);
        let query = |name: &str| CatalogQuery {
            name: Some(name.to_string()),
            ..Default::default()
        };
        assert_eq!(ids(&query_catalog(&catalog, Some(&root), &query("alpha"))), vec![1, 4]);
        assert_eq!(ids(&query_catalog(&catalog, Some(&root), &query("WINGS"))), vec![2]);
        assert_eq!(ids(&query_catalog(&catalog, Some(&root), &query("a"))), vec![1, 2, 3, 4]);
        assert_eq!(query_catalog(&catalog, Some(&root), &query("zzz")).matched, 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn query_asset_presence_filter_and_fail_closed_without_root() {
        let dir = temp_dir("asset");
        let (catalog, root, _) = synthetic(&dir);
        let present = CatalogQuery {
            asset_present: Some(true),
            ..Default::default()
        };
        let missing = CatalogQuery {
            asset_present: Some(false),
            ..Default::default()
        };
        assert_eq!(ids(&query_catalog(&catalog, Some(&root), &present)), vec![1]);
        assert_eq!(ids(&query_catalog(&catalog, Some(&root), &missing)), vec![2, 3, 4]);

        // No Lunar root: nothing is ever reported as present.
        let without = query_catalog(&catalog, None, &present);
        assert_eq!(without.matched, 0);
        assert!(without.rows.iter().all(|row| !row.asset_ok));
        assert_eq!(query_catalog(&catalog, None, &missing).matched, 4);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn query_sort_by_name_is_case_insensitive_with_id_tiebreak() {
        let dir = temp_dir("sort");
        let (catalog, root, _) = synthetic(&dir);
        let by_name = CatalogQuery {
            sort: CatalogSort::Name,
            ..Default::default()
        };
        // alpha cloak, alpha emote, beta wings, gamma hat
        assert_eq!(ids(&query_catalog(&catalog, Some(&root), &by_name)), vec![1, 4, 2, 3]);
        assert_eq!(CatalogSort::parse("NAME"), Some(CatalogSort::Name));
        assert_eq!(CatalogSort::parse("id"), Some(CatalogSort::Id));
        assert_eq!(CatalogSort::parse("size"), None);
        assert_eq!(CatalogSort::Name.label(), "name");
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn many_entries_json(count: usize) -> String {
        let entries: Vec<String> = (1..=count)
            .map(|i| {
                format!(
                    r#"{{"id":{i},"name":"Item {i:03}","resource":"lunar:cosmetics/bulk/{i}.webp","category":"bulk","slots":["x"],"geckolibCosmetic":{}}}"#,
                    i % 2 == 0
                )
            })
            .collect();
        format!("[{}]", entries.join(","))
    }

    #[test]
    fn query_limit_caps_rows_and_reports_the_remainder() {
        let dir = temp_dir("limit");
        let path = write_catalog(&dir, &many_entries_json(210));
        let (catalog, _) = load_catalog_file(&path).unwrap();
        assert_eq!(catalog.len(), 210);

        let small = CatalogQuery {
            limit: 5,
            ..Default::default()
        };
        let result = query_catalog(&catalog, None, &small);
        assert_eq!(result.matched, 210);
        assert_eq!(result.printed(), 5);
        assert_eq!(result.more(), 205);
        assert_eq!(result.limit, 5);
        assert!(format_query_table(&result).ends_with("... (205 more)"));

        // A request above the old 200-row cap prints every requested row.
        let huge = CatalogQuery {
            limit: 10_000,
            ..Default::default()
        };
        let result = query_catalog(&catalog, None, &huge);
        assert_eq!(result.limit, 10_000);
        assert_eq!(result.printed(), 210);
        assert_eq!(result.more(), 0);
        assert!(!format_query_table(&result).contains("more)"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_catalog_fails_closed() {
        let dir = temp_dir("missing");
        let path = dir.join("nope").join("cosmetics.json");
        assert_eq!(
            load_catalog_file(&path),
            Err(CatalogError::Missing(path.clone()))
        );
        let message = CatalogError::Missing(path.clone()).to_string();
        assert!(message.contains("catalogue not found"));
        assert!(message.is_ascii());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn malformed_catalog_fails_closed() {
        let dir = temp_dir("malformed");
        for (tag, text) in [
            ("truncated", "[{\"id\":1,"),
            ("not-array", "{\"id\":1}"),
            ("entry-shape", "[{\"id\":\"one\"}]"),
            ("empty", ""),
        ] {
            let path = dir.join(format!("{tag}.json"));
            std::fs::write(&path, text).unwrap();
            match load_catalog_file(&path) {
                Err(CatalogError::Parse { path: reported, .. }) => assert_eq!(reported, path),
                other => panic!("{tag}: expected Parse error, got {other:?}"),
            }
        }
        // A directory is not a catalogue file.
        let sub = dir.join("sub");
        std::fs::create_dir_all(&sub).unwrap();
        assert!(matches!(load_catalog_file(&sub), Err(CatalogError::Missing(_))));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn table_output_is_ascii_and_bounded() {
        let dir = temp_dir("ascii");
        let json = r#"[
            {"id":1,"name":"Ünïcode\u0007Name That Is Far Too Long For The Column","resource":"lunar:x.webp","category":"wéird\ncategory","slots":["a","b","c","d","e","f","g","h","i","j","k"],"geckolibCosmetic":false}
        ]"#;
        let path = write_catalog(&dir, json);
        let (catalog, _) = load_catalog_file(&path).unwrap();
        let result = query_catalog(&catalog, None, &CatalogQuery::default());
        let table = format_query_table(&result);
        assert!(table.is_ascii(), "table must be ASCII: {table}");
        assert!(table.contains('?'), "non-ASCII name is replaced: {table}");
        let name_line = table.lines().nth(1).unwrap();
        assert!(name_line.contains("..."), "long name is truncated: {name_line}");
        assert!(name_line.len() <= 100, "row stays bounded: {name_line}");

        assert_eq!(ascii_bounded("abc", 10), "abc");
        assert_eq!(ascii_bounded("abcdef", 5), "ab...");
        assert_eq!(ascii_bounded("abcdef", 3), "abc");
        assert_eq!(ascii_bounded("abcdef", 0), "");
        assert_eq!(ascii_bounded("a\tb\nc", 10), "a b c");
        assert_eq!(ascii_bounded("é", 1), "?");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn stats_counts_kinds_categories_and_assets() {
        let dir = temp_dir("stats");
        let (catalog, root, path) = synthetic(&dir);
        let bytes = std::fs::metadata(&path).unwrap().len();
        let stats = catalog_stats(&catalog, Some(&root), bytes);
        assert_eq!(stats.entries, 4);
        assert_eq!(stats.catalog_bytes, bytes);
        assert_eq!(stats.geckolib, 2);
        assert_eq!(stats.image, 2);
        assert_eq!(stats.kind_counts.get("geckolib"), Some(&2));
        assert_eq!(stats.kind_counts.get("image"), Some(&2));
        assert_eq!(stats.assets_present, 1);
        assert_eq!(stats.assets_missing, 3);
        assert_eq!(stats.asset_percent(), 25);
        assert_eq!(stats.categories.get("cloak"), Some(&1));
        assert_eq!(stats.categories.get("dragon_wings"), Some(&1));
        assert_eq!(stats.categories.len(), 4);
        assert_eq!(stats.uncategorized, 0);

        // Without a root nothing is covered, and an empty catalogue divides by zero safely.
        let without = catalog_stats(&catalog, None, bytes);
        assert_eq!(without.assets_present, 0);
        assert_eq!(without.assets_missing, 4);
        let empty = catalog_stats(&CosmeticCatalog::default(), None, 0);
        assert_eq!(empty.asset_percent(), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn own_all_projection_is_owned_and_never_equipped() {
        let dir = temp_dir("own-all");
        let (catalog, _, _) = synthetic(&dir);
        let projection = own_all_projection(&catalog);
        assert_eq!(projection.len(), 4);
        assert_eq!(projection.skipped, 0);
        assert!(!projection.is_empty());
        assert!(projection
            .items
            .iter()
            .all(|item| item.owned && !item.equipped && !item.favourite));

        let by_category = projection.available_by_category();
        assert_eq!(by_category.get("cloak"), Some(&vec![1]));
        assert_eq!(by_category.get("dragon_wings"), Some(&vec![2]));
        assert_eq!(by_category.get("hat"), Some(&vec![3]));
        assert_eq!(by_category.get("emote"), Some(&vec![4]));
        assert_eq!(by_category.len(), 4);
        assert_eq!(projection.owned_by_category(), by_category);
        assert_eq!(projection.category_counts().get("cloak"), Some(&1));

        let wings = projection.get(2).unwrap();
        assert_eq!(wings.kind, "geckolib");
        assert_eq!(wings.category_key(), "dragon_wings");
        assert_eq!(projection.get(99), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn own_all_projection_order_is_deterministic() {
        let dir = temp_dir("own-all-order");
        let (catalog, _, _) = synthetic(&dir);
        let first = own_all_projection(&catalog);
        let second = own_all_projection(&catalog);
        assert_eq!(first, second);
        let ids: Vec<i64> = first.items.iter().map(|item| item.id).collect();
        assert_eq!(ids, vec![1, 2, 3, 4]);
        assert_eq!(first.locker_rows().collect::<Vec<_>>(), second.locker_rows().collect::<Vec<_>>());
        // Categories are BTreeMap-ordered, ids inside each are ascending.
        let categories: Vec<&String> = first.by_category.keys().collect();
        let mut sorted = categories.clone();
        sorted.sort();
        assert_eq!(categories, sorted);
        for availability in first.by_category.values() {
            let mut ids = availability.owned.clone();
            ids.sort();
            assert_eq!(ids, availability.owned);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn own_all_projection_is_bounded_and_reports_the_remainder() {
        let dir = temp_dir("own-all-bound");
        let path = write_catalog(&dir, &many_entries_json(210));
        let (catalog, _) = load_catalog_file(&path).unwrap();
        let capped = own_all_projection_limited(&catalog, 5);
        assert_eq!(capped.len(), 5);
        assert_eq!(capped.skipped, 205);
        assert_eq!(capped.items.len(), 5);
        assert_eq!(capped.category_counts().get("bulk"), Some(&5));

        // An oversized request is clamped to the published ceiling, never beyond it.
        let oversized = own_all_projection_limited(&catalog, usize::MAX);
        assert_eq!(oversized.len(), 210);
        assert_eq!(oversized.skipped, 0);

        let zero = own_all_projection_limited(&catalog, 0);
        assert!(zero.is_empty());
        assert_eq!(zero.skipped, 210);

        let empty = own_all_projection(&CosmeticCatalog::default());
        assert!(empty.is_empty());
        assert_eq!(empty.skipped, 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn locker_row_is_the_documented_pipe_format() {
        let entry = CosmeticCatalogEntry {
            id: 7,
            name: "Gold | Cloak".into(),
            category: "cloak".into(),
            resource: "lunar:cosmetics/cloaks/gold.webp".into(),
            animated: true,
            scalable: true,
            colors: vec!["BLACK".into(), "GOLD".into()],
            tags: vec!["LOGO".into()],
            ..Default::default()
        };
        let catalog = CosmeticCatalog::from_entries(vec![entry]);
        let projection = own_all_projection(&catalog);
        let row = projection.items[0].locker_row();
        let fields: Vec<&str> = row.split('|').collect();
        assert_eq!(fields.len(), LOCKER_ROW_FIELDS);
        assert_eq!(fields[0], "7");
        assert_eq!(fields[1], "Gold / Cloak");
        assert_eq!(fields[2], "cloak");
        assert_eq!(fields[3], "image");
        assert_eq!(fields[4], "lunar:cosmetics/cloaks/gold.webp");
        assert_eq!(fields[5], "true");
        assert_eq!(fields[6], "true");
        assert_eq!(fields[7], "BLACK,GOLD");
        assert_eq!(fields[8], "LOGO");
        assert_eq!(fields[9], "true");
        assert_eq!(fields[10], "false");
        assert_eq!(fields[11], "false");
    }

    #[test]
    fn locker_rows_are_ascii_and_bounded() {
        let long_name = "ü".repeat(400);
        let long_asset = format!("lunar:{}", "deep/".repeat(400));
        let colors: Vec<String> = (0..40)
            .map(|i| format!("C{},|comma", i))
            .collect();
        let tags: Vec<String> = (0..40).map(|i| format!("TAG {i}")).collect();
        let entry = CosmeticCatalogEntry {
            id: i64::MAX,
            name: long_name,
            category: "cat|egory".repeat(50),
            resource: long_asset,
            colors,
            tags,
            ..Default::default()
        };
        let catalog = CosmeticCatalog::from_entries(vec![entry]);
        let projection = own_all_projection(&catalog);
        let item = &projection.items[0];
        assert!(item.name.len() <= LOCKER_NAME_MAX);
        assert!(item.category.len() <= LOCKER_CATEGORY_MAX);
        assert!(item.asset.len() <= LOCKER_ASSET_MAX);
        assert!(item.colors.len() <= LOCKER_COLORS_MAX);
        assert!(item.tags.len() <= LOCKER_TAGS_MAX);
        assert!(item.colors.iter().all(|token| token.len() <= LOCKER_TOKEN_MAX
            && !token.contains(',')
            && !token.contains('|')));
        let row = item.locker_row();
        assert!(row.is_ascii(), "row must be ASCII: {row}");
        assert_eq!(row.split('|').count(), LOCKER_ROW_FIELDS);
        assert!(
            row.len() <= 20 + LOCKER_NAME_MAX + LOCKER_CATEGORY_MAX + 10
                + LOCKER_ASSET_MAX + 2 * 5
                + LOCKER_COLORS_MAX * (LOCKER_TOKEN_MAX + 1)
                + LOCKER_TAGS_MAX * (LOCKER_TOKEN_MAX + 1)
                + 5 * 3 + LOCKER_ROW_FIELDS,
            "row length {} is bounded",
            row.len()
        );
    }

    /// Reads the real Lunar catalogue when this machine has one; skips otherwise.
    /// The count is not pinned: a Lunar update changes it, which is not a failure.
    #[test]
    fn real_lunar_catalog_when_present() {
        let Some(root) = ojbs_core::cosmetics::default_lunar_root() else {
            eprintln!("skipping real catalogue test: no home directory");
            return;
        };
        let path = ojbs_core::cosmetics::catalog_path(&root);
        if !path.is_file() {
            eprintln!("skipping real catalogue test: {} not present", path.display());
            return;
        }
        let (catalog, bytes) = load_catalog_file(&path).expect("real catalogue loads");
        assert!(bytes > 0);
        let len = catalog.len();
        if len != 5866 {
            eprintln!("note: catalogue count changed from the documented 5866 to {len}");
        }
        assert!(len > 5000, "real catalogue unexpectedly small: {len}");
        let stats = catalog_stats(&catalog, Some(&root), bytes);
        assert_eq!(stats.entries, len);
        assert!(stats.geckolib > 0);
        assert!(stats.image > 0);
        assert!(stats.assets_present <= stats.entries);
        let query = CatalogQuery {
            category: Some("cloak".to_string()),
            limit: 3,
            ..Default::default()
        };
        let result = query_catalog(&catalog, Some(&root), &query);
        assert!(result.matched > 0, "a real catalogue has cloaks");
        assert!(result.printed() <= 3);
        assert!(format_query_table(&result).is_ascii());
    }
}
