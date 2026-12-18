//! `ojbs-cosmetics` — Route A helper CLI: public Lunar appearance lookup, cache refresh and
//! local catalogue/asset resolution.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use ojbs_core::cosmetics::{
    catalog_path, default_lunar_root, normalize_uuid, now_ms, resolve_equipped, resolve_local_asset,
    AppearanceCache, CosmeticCatalog, CosmeticsUser,
};
use ojbs_cosmetics::{
    ascii_bounded, catalog_stats, default_cache_path, fetch_outcome, format_query_table,
    load_catalog_file, query_catalog, refresh_many, CatalogQuery, CatalogSort, FetchOutcome,
    RefreshResult, DEFAULT_QUERY_LIMIT, MAX_QUERY_ROWS,
};

const HELP: &str = "\
ojbs-cosmetics — Route A cosmetics helper

USAGE:
    ojbs-cosmetics fetch <uuid> [--lunar-dir <dir>] [--json]
        Public appearance lookup (GET /v1/user/{uuid}/appearance), resolved against the
        local Lunar catalogue/assets when present.

    ojbs-cosmetics refresh <uuid>... [--cache <file>] [--max <n>]
        Refresh the persistent appearance cache, respecting the 60 s TTL and 429 backoff.

    ojbs-cosmetics cache <uuid>... [--cache <file>]
        Show cached entries (fresh or stale) without any network call.

    ojbs-cosmetics catalog [--lunar-dir <dir>] [--json]
        Summarize the local Lunar cosmetics catalogue and how many assets are cached.

    ojbs-cosmetics catalog query [--category <name>] [--geckolib|--no-geckolib]
                                 [--name <text>] [--asset|--missing-asset]
                                 [--sort id|name] [--limit <n>] [--json]
        Filter the local catalogue and print a compact table
        (id, name, category, slots, kind, asset ok/missing; max 200 rows).

    ojbs-cosmetics catalog stats [--lunar-dir <dir>] [--json]
        Per-category counts, GeckoLib/image split, local asset coverage and catalogue bytes.

OPTIONS:
    --lunar-dir <dir>   Lunar install root (default: $OJBS_LUNAR_DIR or %USERPROFILE%\\.lunarclient)
    --cache <file>      Appearance cache JSON (default: %APPDATA%\\ojbs\\appearance-cache.json)
    --max <n>           Max network requests per refresh batch (default: 16)
    --category <name>   catalog query: exact category, case-insensitive
    --geckolib          catalog query: GeckoLib entries only
    --no-geckolib       catalog query: non-GeckoLib entries only
    --name <text>       catalog query: case-insensitive name substring
    --asset             catalog query: only entries with a local asset file
    --missing-asset     catalog query: only entries without a local asset file
    --sort <id|name>    catalog query sort order (default: id)
    --limit <n>         catalog query rows (default and hard cap: 200)
    --json              Print machine-readable JSON where supported
    -h, --help          Show this help
";

fn lunar_root(flag: Option<&str>) -> Option<PathBuf> {
    if let Some(path) = flag {
        return Some(PathBuf::from(path));
    }
    if let Some(env) = std::env::var_os("OJBS_LUNAR_DIR") {
        if !env.is_empty() {
            return Some(PathBuf::from(env));
        }
    }
    default_lunar_root()
}

fn load_catalog(root: Option<&Path>) -> Option<CosmeticCatalog> {
    let root = root?;
    let path = catalog_path(root);
    if !path.is_file() {
        return None;
    }
    match CosmeticCatalog::load(&path) {
        Ok(catalog) => Some(catalog),
        Err(e) => {
            eprintln!("warning: could not load catalogue {}: {e}", path.display());
            None
        }
    }
}

fn print_user(user: &CosmeticsUser, root: Option<&Path>, catalog: Option<&CosmeticCatalog>, json: bool) {
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(user).unwrap_or_else(|_| "{}".to_string())
        );
        return;
    }
    println!("uuid      {}", user.uuid);
    println!("username  {}", user.username);
    if !user.rank.id.is_empty() || !user.rank.name.is_empty() {
        println!(
            "rank      {} ({}) {}",
            user.rank.name,
            user.rank.id,
            user.rank.color_hex.as_deref().unwrap_or("")
        );
    }
    if let Some(badge) = &user.equipped_badge {
        println!("badge     {} (id {})", badge.name, badge.id);
    }
    if let Some(plus) = &user.lunar_plus_color_hex {
        println!("lunar+    {plus}");
    }
    println!("cosmetics {} equipped", user.cosmetics.len());
    let resolved = match catalog {
        Some(catalog) => resolve_equipped(catalog, root, user),
        None => Vec::new(),
    };
    if resolved.is_empty() {
        for c in &user.cosmetics {
            println!("  #{} {} [{}] {}", c.id, c.name, c.category, c.image_url);
        }
        return;
    }
    for item in resolved {
        let kind = item
            .catalog
            .as_ref()
            .map(|e| e.resource_kind())
            .unwrap_or("uncatalogued");
        let asset = match &item.local_asset {
            Some(path) => format!("cached {}", path.display()),
            None => "asset not cached locally".to_string(),
        };
        println!("  #{} {} [{}] {} — {}", item.id, item.name, item.category, kind, asset);
    }
}

fn default_cache() -> Option<PathBuf> {
    default_cache_path()
}

/// Load a catalogue through the bounded, fail-closed library loader.
fn load_checked(path: &Path) -> Result<(CosmeticCatalog, u64), ExitCode> {
    match load_catalog_file(path) {
        Ok(loaded) => Ok(loaded),
        Err(e) => {
            eprintln!("{e}");
            Err(ExitCode::from(1))
        }
    }
}

fn run_catalog_summary(root: &Path, path: &Path, json: bool) -> ExitCode {
    let (catalog, _bytes) = match load_checked(path) {
        Ok(loaded) => loaded,
        Err(code) => return code,
    };
    let mut cached = 0usize;
    let mut geckolib = 0usize;
    for entry in catalog.entries() {
        if entry.geckolib_cosmetic {
            geckolib += 1;
        }
        if resolve_local_asset(root, &entry.resource).is_some() {
            cached += 1;
        }
    }
    if json {
        let counts = catalog.category_counts();
        let value = serde_json::json!({
            "root": root,
            "catalog": path,
            "entries": catalog.len(),
            "geckolib": geckolib,
            "assets_cached": cached,
            "categories": counts,
        });
        println!("{}", serde_json::to_string_pretty(&value).unwrap_or_default());
    } else {
        println!("lunar root    {}", root.display());
        println!("catalogue     {} ({} entries)", path.display(), catalog.len());
        println!("geckolib      {geckolib}");
        println!("assets cached {cached}/{}", catalog.len());
        let counts = catalog.category_counts();
        let parts: Vec<String> = counts
            .iter()
            .map(|(name, count)| format!("{name} {count}"))
            .collect();
        println!("categories    {}", parts.join(", "));
    }
    ExitCode::SUCCESS
}

fn run_catalog_query(root: &Path, path: &Path, query: &CatalogQuery, json: bool) -> ExitCode {
    let (catalog, _bytes) = match load_checked(path) {
        Ok(loaded) => loaded,
        Err(code) => return code,
    };
    let result = query_catalog(&catalog, Some(root), query);
    if json {
        let rows: Vec<serde_json::Value> = result
            .rows
            .iter()
            .map(|row| {
                serde_json::json!({
                    "id": row.id,
                    "name": row.name,
                    "category": row.category,
                    "slots": row.slots,
                    "kind": row.resource_kind,
                    "asset": if row.asset_ok { "ok" } else { "missing" },
                })
            })
            .collect();
        let value = serde_json::json!({
            "root": root,
            "catalog": path,
            "entries": result.catalog_entries,
            "matched": result.matched,
            "printed": result.printed(),
            "limit": result.limit,
            "sort": query.sort.label(),
            "rows": rows,
        });
        println!("{}", serde_json::to_string_pretty(&value).unwrap_or_default());
    } else {
        println!("lunar root    {}", root.display());
        println!(
            "catalogue     {} ({} entries)",
            path.display(),
            result.catalog_entries
        );
        println!(
            "matches       {} (showing {} of max {})",
            result.matched,
            result.printed(),
            result.limit
        );
        println!("{}", format_query_table(&result));
    }
    ExitCode::SUCCESS
}

fn run_catalog_stats(root: &Path, path: &Path, json: bool) -> ExitCode {
    let (catalog, bytes) = match load_checked(path) {
        Ok(loaded) => loaded,
        Err(code) => return code,
    };
    let stats = catalog_stats(&catalog, Some(root), bytes);
    if json {
        let value = serde_json::json!({
            "root": root,
            "catalog": path,
            "entries": stats.entries,
            "bytes": stats.catalog_bytes,
            "geckolib": stats.geckolib,
            "image": stats.image,
            "kinds": stats.kind_counts,
            "assets_present": stats.assets_present,
            "assets_missing": stats.assets_missing,
            "categories": stats.categories,
            "uncategorized": stats.uncategorized,
        });
        println!("{}", serde_json::to_string_pretty(&value).unwrap_or_default());
    } else {
        println!("lunar root     {}", root.display());
        println!(
            "catalogue      {} ({} entries, {} bytes)",
            path.display(),
            stats.entries,
            stats.catalog_bytes
        );
        let kinds: Vec<String> = stats
            .kind_counts
            .iter()
            .map(|(kind, count)| format!("{kind} {count}"))
            .collect();
        println!(
            "kinds          {}",
            if kinds.is_empty() { "-".to_string() } else { kinds.join(", ") }
        );
        println!("geckolib       {}", stats.geckolib);
        println!("image          {}", stats.image);
        println!(
            "assets present {}/{} ({}%, missing {})",
            stats.assets_present,
            stats.entries,
            stats.asset_percent(),
            stats.assets_missing
        );
        let categories: Vec<String> = stats
            .categories
            .iter()
            .map(|(name, count)| format!("{} {}", ascii_bounded(name, 24), count))
            .collect();
        println!(
            "categories     {}",
            if categories.is_empty() {
                "-".to_string()
            } else {
                categories.join(", ")
            }
        );
        if stats.uncategorized > 0 {
            println!("uncategorized  {}", stats.uncategorized);
        }
    }
    ExitCode::SUCCESS
}

fn run() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || args.iter().any(|a| a == "-h" || a == "--help") {
        print!("{HELP}");
        return ExitCode::SUCCESS;
    }
    let mut positional: Vec<String> = Vec::new();
    let mut lunar_flag: Option<String> = None;
    let mut cache_flag: Option<String> = None;
    let mut max_requests: usize = 16;
    let mut json = false;
    let mut query_category: Option<String> = None;
    let mut query_geckolib: Option<bool> = None;
    let mut query_name: Option<String> = None;
    let mut query_asset: Option<bool> = None;
    let mut query_sort = CatalogSort::Id;
    let mut query_limit = DEFAULT_QUERY_LIMIT;
    let mut query_flags = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--lunar-dir" => {
                i += 1;
                lunar_flag = args.get(i).cloned();
            }
            "--cache" => {
                i += 1;
                cache_flag = args.get(i).cloned();
            }
            "--max" => {
                i += 1;
                match args.get(i).and_then(|v| v.parse::<usize>().ok()) {
                    Some(n) if n > 0 => max_requests = n,
                    _ => {
                        eprintln!("--max needs a positive integer");
                        return ExitCode::from(2);
                    }
                }
            }
            "--category" => {
                i += 1;
                match args.get(i) {
                    Some(value) => query_category = Some(value.clone()),
                    None => {
                        eprintln!("--category needs a value");
                        return ExitCode::from(2);
                    }
                }
                query_flags = true;
            }
            "--name" => {
                i += 1;
                match args.get(i) {
                    Some(value) => query_name = Some(value.clone()),
                    None => {
                        eprintln!("--name needs a value");
                        return ExitCode::from(2);
                    }
                }
                query_flags = true;
            }
            "--geckolib" => {
                query_geckolib = Some(true);
                query_flags = true;
            }
            "--no-geckolib" => {
                query_geckolib = Some(false);
                query_flags = true;
            }
            "--asset" => {
                query_asset = Some(true);
                query_flags = true;
            }
            "--missing-asset" => {
                query_asset = Some(false);
                query_flags = true;
            }
            "--sort" => {
                i += 1;
                match args.get(i).and_then(|value| CatalogSort::parse(value)) {
                    Some(sort) => query_sort = sort,
                    None => {
                        eprintln!("--sort needs one of: id, name");
                        return ExitCode::from(2);
                    }
                }
                query_flags = true;
            }
            "--limit" => {
                i += 1;
                match args.get(i).and_then(|v| v.parse::<usize>().ok()) {
                    Some(n) if n > 0 => query_limit = n.min(MAX_QUERY_ROWS),
                    _ => {
                        eprintln!("--limit needs a positive integer");
                        return ExitCode::from(2);
                    }
                }
                query_flags = true;
            }
            "--json" => json = true,
            other if other.starts_with("--") => {
                eprintln!("unknown option '{other}' (try --help)");
                return ExitCode::from(2);
            }
            other => positional.push(other.to_string()),
        }
        i += 1;
    }
    let Some(command) = positional.first().cloned() else {
        print!("{HELP}");
        return ExitCode::SUCCESS;
    };
    let rest = &positional[1..];
    let root = lunar_root(lunar_flag.as_deref());
    let is_query = command == "catalog" && rest.first().map(String::as_str) == Some("query");
    if query_flags && !is_query {
        eprintln!("catalogue query options only apply to 'catalog query'");
        return ExitCode::from(2);
    }
    let query = CatalogQuery {
        category: query_category,
        geckolib: query_geckolib,
        name: query_name,
        asset_present: query_asset,
        sort: query_sort,
        limit: query_limit,
    };

    match command.as_str() {
        "fetch" => {
            let Some(raw_uuid) = rest.first() else {
                eprintln!("fetch needs a UUID");
                return ExitCode::from(2);
            };
            let Some(uuid) = normalize_uuid(raw_uuid) else {
                eprintln!("invalid UUID '{raw_uuid}'");
                return ExitCode::from(2);
            };
            match fetch_outcome(&uuid) {
                Ok(FetchOutcome::Found(user)) => {
                    let catalog = load_catalog(root.as_deref());
                    print_user(&user, root.as_deref(), catalog.as_ref(), json);
                    ExitCode::SUCCESS
                }
                Ok(FetchOutcome::NotFound) => {
                    println!("no Lunar user for {uuid}");
                    ExitCode::from(3)
                }
                Ok(FetchOutcome::RateLimited { retry_after_ms }) => {
                    eprintln!(
                        "rate limited (429 RATE_LIMITED){}",
                        retry_after_ms
                            .map(|ms| format!(", retry after ~{ms} ms"))
                            .unwrap_or_default()
                    );
                    ExitCode::from(4)
                }
                Err(e) => {
                    eprintln!("fetch failed: {e}");
                    ExitCode::from(1)
                }
            }
        }
        "refresh" => {
            if rest.is_empty() {
                eprintln!("refresh needs at least one UUID");
                return ExitCode::from(2);
            }
            let Some(cache_path) = cache_flag.map(PathBuf::from).or_else(default_cache) else {
                eprintln!("cannot determine cache path (pass --cache <file>)");
                return ExitCode::from(2);
            };
            let mut cache = match AppearanceCache::load_or_default(&cache_path) {
                Ok(cache) => cache,
                Err(e) => {
                    eprintln!("cannot load cache {}: {e}", cache_path.display());
                    return ExitCode::from(1);
                }
            };
            let summary = refresh_many(&mut cache, rest, now_ms(), max_requests, &mut |uuid| {
                fetch_outcome(uuid)
            });
            if let Err(e) = cache.save(&cache_path) {
                eprintln!("cannot save cache {}: {e}", cache_path.display());
                return ExitCode::from(1);
            }
            println!(
                "requests={} rate_limited={} cache={}",
                summary.requests,
                summary.rate_limited,
                cache_path.display()
            );
            for (uuid, result) in &summary.results {
                match result {
                    RefreshResult::Failed(e) => println!("  {uuid}  failed: {e}"),
                    other => println!("  {uuid}  {}", other.label()),
                }
            }
            ExitCode::SUCCESS
        }
        "cache" => {
            let Some(cache_path) = cache_flag.map(PathBuf::from).or_else(default_cache) else {
                eprintln!("cannot determine cache path (pass --cache <file>)");
                return ExitCode::from(2);
            };
            let cache = match AppearanceCache::load_or_default(&cache_path) {
                Ok(cache) => cache,
                Err(e) => {
                    eprintln!("cannot load cache {}: {e}", cache_path.display());
                    return ExitCode::from(1);
                }
            };
            let now = now_ms();
            if cache.in_backoff(now) {
                println!(
                    "backoff active for {} ms (last_error={})",
                    cache.backoff_until_ms.saturating_sub(now),
                    cache.last_error.as_deref().unwrap_or("")
                );
            }
            for raw in rest {
                let Some(uuid) = normalize_uuid(raw) else {
                    println!("{raw}  invalid UUID");
                    continue;
                };
                match cache.lookup_fresh(&uuid, now) {
                    Some(Some(user)) => {
                        println!(
                            "{uuid}  fresh  {} equipped ({})",
                            user.cosmetics.len(),
                            user.username
                        );
                    }
                    Some(None) => println!("{uuid}  fresh  no Lunar user"),
                    None => match cache.lookup_any(&uuid) {
                        Some(entry) if entry.appearance.is_some() => {
                            println!("{uuid}  stale  {} equipped", entry.appearance.as_ref().unwrap().cosmetics.len())
                        }
                        Some(_) => println!("{uuid}  stale  no Lunar user"),
                        None => println!("{uuid}  not cached"),
                    },
                }
            }
            ExitCode::SUCCESS
        }
        "catalog" => {
            let Some(root) = root else {
                eprintln!("cannot determine Lunar directory (pass --lunar-dir <dir>)");
                return ExitCode::from(2);
            };
            let path = catalog_path(&root);
            match rest.first().map(String::as_str) {
                Some("query") => {
                    if rest.len() > 1 {
                        eprintln!("unexpected argument '{}'", rest[1]);
                        return ExitCode::from(2);
                    }
                    run_catalog_query(&root, &path, &query, json)
                }
                Some("stats") => {
                    if rest.len() > 1 {
                        eprintln!("unexpected argument '{}'", rest[1]);
                        return ExitCode::from(2);
                    }
                    run_catalog_stats(&root, &path, json)
                }
                Some(other) => {
                    eprintln!("unknown catalog subcommand '{other}' (try query or stats)");
                    ExitCode::from(2)
                }
                None => run_catalog_summary(&root, &path, json),
            }
        }
        other => {
            eprintln!("unknown command '{other}' (try --help)");
            ExitCode::from(2)
        }
    }
}

fn main() -> ExitCode {
    run()
}
