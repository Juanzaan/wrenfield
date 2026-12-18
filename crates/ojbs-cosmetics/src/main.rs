//! `ojbs-cosmetics` — Route A helper CLI: public Lunar appearance lookup, cache refresh and
//! local catalogue/asset resolution.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use ojbs_core::cosmetics::{
    catalog_path, default_lunar_root, normalize_uuid, now_ms, resolve_equipped, resolve_local_asset,
    AppearanceCache, CosmeticCatalog, CosmeticsUser,
};
use ojbs_cosmetics::{
    default_cache_path, fetch_outcome, refresh_many, FetchOutcome, RefreshResult,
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

OPTIONS:
    --lunar-dir <dir>   Lunar install root (default: $OJBS_LUNAR_DIR or %USERPROFILE%\\.lunarclient)
    --cache <file>      Appearance cache JSON (default: %APPDATA%\\ojbs\\appearance-cache.json)
    --max <n>           Max network requests per refresh batch (default: 16)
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
            let catalog = match CosmeticCatalog::load(&path) {
                Ok(catalog) => catalog,
                Err(e) => {
                    eprintln!("cannot load catalogue {}: {e}", path.display());
                    return ExitCode::from(1);
                }
            };
            let mut cached = 0usize;
            let mut geckolib = 0usize;
            for entry in catalog.entries() {
                if entry.geckolib_cosmetic {
                    geckolib += 1;
                }
                if resolve_local_asset(&root, &entry.resource).is_some() {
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
        other => {
            eprintln!("unknown command '{other}' (try --help)");
            ExitCode::from(2)
        }
    }
}

fn main() -> ExitCode {
    run()
}
