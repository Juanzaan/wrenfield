//! `ojbs-accounts` - import, inspect and switch Microsoft/Minecraft accounts.
//!
//! Works against two stores:
//! - the ojbs store (`%APPDATA%\ojbs\accounts.json`, override with `--store`)
//! - Lunar Client's own `accounts.json` (`%USERPROFILE%\.lunarclient`, override with `--lunar-dir`)
//!
//! Nothing here prints token material unless the `token` command is used explicitly.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::{json, Value};

use ojbs_accounts::auth::{self, MinecraftProfile};
use ojbs_accounts::cookie::{self, ParsedCredentials};
use ojbs_accounts::jwt;
use ojbs_accounts::lunar::{self, LunarAccount, LunarStore};
use ojbs_accounts::lunar_alt::{self as lunar_alt, AltAccount, AltStore};
use ojbs_accounts::lunar_api;
use ojbs_accounts::store::{AccountStore, StoredAccount};

const VERSION: &str = env!("CARGO_PKG_VERSION");

const USAGE: &str = "\
ojbs-accounts - Microsoft/Minecraft account importer and switcher (ojbs)

USAGE:
    ojbs-accounts [GLOBAL OPTIONS] <COMMAND> [ARGS]

GLOBAL OPTIONS:
    --store <path>        ojbs store (default: %APPDATA%\\ojbs\\accounts.json)
    --lunar-dir <path>    Lunar Client data dir (default: %USERPROFILE%\\.lunarclient)
    --mc-data-dir <path>  Minecraft data dir for altmanager (default: --lunar-dir)
    --live                allow networked social commands (requires token file)
    --token-file <path>   token file for --live social commands
    --offline             skip network for lunar-api commands
    --json                machine-readable output
    -h, --help            show this help
    -V, --version         show version

COMMANDS:
    check [FILE]                  Offline parse of an import file (or stdin): format, cookie
                                  names/domains, token presence. Never prints secrets.
    import [FILE]                 Parse a cookie jar / Localts token / refresh token / JWT /
                                  mcToken JSON, resolve it online, store it.
        --stdin                   read the import data from stdin instead of FILE
        --label <text>            label for the stored account
        --activate                make it the active ojbs account
        --lunar                   also write it into Lunar's accounts.json and activate it there
    list                          List accounts in the ojbs store
        --lunar                   list Lunar Client's accounts instead
    use <query>                   Make an account active (name, UUID, local id or unique prefix)
        --lunar                   switch the active account in Lunar's accounts.json
    remove <query>                Remove an account
        --lunar                   remove from Lunar's accounts.json
    refresh [query]               Get a fresh access token via the refresh token (or check the
                                  access token when no refresh token is stored)
        --all                     refresh every account
        --lunar                   refresh inside Lunar's accounts.json
    pull <query>                  Copy an account from Lunar's accounts.json into the ojbs store
    push <query>                  Copy a stored account into Lunar's accounts.json (activates it)
    token [query]                 Print the access token of an account (for scripting)
        --lunar                   read the token from Lunar's accounts.json
    alt list/add/remove/use       Lunar in-game alt manager (lunar/altmanager.json)
        list                      list alt accounts
        add <user> [...]          add an alt (offline by default)
        remove <query>            remove an alt
        use <query>               mark an alt as most recently used
    social status/friends/...     Social websocket views (mock-only; network needs --live + token file)
        status                    show social status
        friends                   list friends
        conversations             list conversations
        messages <id>             list messages
    social-session ...            Social session store: friends/requests/conversations/note/favourite/mute/privacy
    lunar-api appearance/refresh  Public keyless Lunar appearance endpoint
        appearance <uuid>         fetch appearance (--offline to skip network)
        refresh <uuid>...         refresh appearance for one or more uuids

QUERIES:
    A query matches an account by exact local id, Minecraft UUID (dashes optional), player
    name, label, or any unique prefix of those. Multiple matches are reported, never guessed.

IMPORT FORMATS (auto-detected):
    Netscape cookie jar (tabs or spaces, #HttpOnly_ lines), semicolon cookie header,
    Localts token (M -> C... with optional username), Microsoft refresh token (M.C..., M...,
    0... or 80+ char opaque), raw Minecraft JWT (eyJ...), JSON \"mcToken\", Bearer / MCToken
    prefixed tokens, username:token lines. Several records may be separated by \"Source:\"
    headers, repeated Netscape headers or \"---\" lines.

LUNAR INTEROP:
    Lunar stores accounts unencrypted in settings/game/accounts.json. Writes made by this
    tool back the file up to accounts.json.ojbs.bak first, then replace it atomically. Close
    or restart Lunar Client after switching accounts.

EXAMPLES:
    ojbs-accounts check cookies.txt
    ojbs-accounts import cookies.txt --label alt --activate
    ojbs-accounts import --stdin < localts.txt --lunar
    ojbs-accounts list --lunar
    ojbs-accounts use alt --lunar
    ojbs-accounts refresh --lunar
";

#[derive(Default, Clone)]
struct Args {
    command: Option<String>,
    positionals: Vec<String>,
    store: Option<PathBuf>,
    lunar_dir: Option<PathBuf>,
    json: bool,
    stdin: bool,
    label: String,
    activate: bool,
    lunar: bool,
    all: bool,
    help: bool,
    version: bool,
    live: bool,
    token_file: Option<PathBuf>,
    mc_data_dir: Option<PathBuf>,
    offline: bool,
    social_store: Option<PathBuf>,
}

fn parse_args() -> Result<Args, String> {
    let mut args = Args::default();
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--store" => {
                let v = it.next().ok_or_else(|| "--store needs a path".to_string())?;
                args.store = Some(PathBuf::from(v));
            }
            "--lunar-dir" => {
                let v = it.next().ok_or_else(|| "--lunar-dir needs a path".to_string())?;
                args.lunar_dir = Some(PathBuf::from(v));
            }
            "--label" => {
                let v = it.next().ok_or_else(|| "--label needs text".to_string())?;
                args.label = v;
            }
            "--json" => args.json = true,
            "--stdin" => args.stdin = true,
            "--activate" => args.activate = true,
            "--lunar" => args.lunar = true,
            "--all" => args.all = true,
            "--live" => args.live = true,
            "--token-file" | "--token" => {
                let v = it.next().ok_or_else(|| "--token-file needs a path".to_string())?;
                args.token_file = Some(PathBuf::from(v));
            }
            "--mc-data-dir" => {
                let v = it.next().ok_or_else(|| "--mc-data-dir needs a path".to_string())?;
                args.mc_data_dir = Some(PathBuf::from(v));
            }
            "--offline" => args.offline = true,
            "--social-store" => {
                let v = it.next().ok_or_else(|| "--social-store needs a path".to_string())?;
                args.social_store = Some(PathBuf::from(v));
            }
            "-h" | "--help" => args.help = true,
            "-V" | "--version" => args.version = true,
            other if other.starts_with('-') && other.len() > 1 => {
                return Err(format!("unknown option: {other}"));
            }
            other => {
                if args.command.is_none() {
                    args.command = Some(other.to_string());
                } else {
                    args.positionals.push(other.to_string());
                }
            }
        }
    }
    Ok(args)
}

struct Ctx {
    store_path: PathBuf,
    lunar_path: PathBuf,
    lunar_dir: PathBuf,
    mc_data_dir: PathBuf,
    json: bool,
}

impl Ctx {
    fn new(args: &Args) -> Self {
        let store_path = args.store.clone().unwrap_or_else(ojbs_accounts::store::default_store_path);
        let lunar_dir = args.lunar_dir.clone().unwrap_or_else(lunar::default_lunar_dir);
        let lunar_path = lunar::accounts_path(&lunar_dir);
        let mc_data_dir = args.mc_data_dir.clone().unwrap_or_else(|| lunar_dir.clone());
        Self { store_path, lunar_path, lunar_dir, mc_data_dir, json: args.json }
    }
}

fn main() -> ExitCode {
    let args = match parse_args() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("ojbs-accounts: {e}\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    if args.help {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    if args.version {
        println!("ojbs-accounts {VERSION}");
        return ExitCode::SUCCESS;
    }
    let Some(command) = args.command.clone() else {
        eprintln!("ojbs-accounts: missing command\n\n{USAGE}");
        return ExitCode::from(2);
    };
    if command == "help" {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }

    let mut command = command;
    let mut args = args;
    match command.as_str() {
        "alt-list" => { args.positionals.insert(0, "list".to_string()); command = "alt".to_string(); }
        "alt-add" => { args.positionals.insert(0, "add".to_string()); command = "alt".to_string(); }
        "alt-remove" => { args.positionals.insert(0, "remove".to_string()); command = "alt".to_string(); }
        "alt-use" => { args.positionals.insert(0, "use".to_string()); command = "alt".to_string(); }
        "social-status" => { args.positionals.insert(0, "status".to_string()); command = "social".to_string(); }
        "social-friends" => { args.positionals.insert(0, "friends".to_string()); command = "social".to_string(); }
        "social-conversations" => { args.positionals.insert(0, "conversations".to_string()); command = "social".to_string(); }
        "social-messages" => { args.positionals.insert(0, "messages".to_string()); command = "social".to_string(); }
        "lunar-api-appearance" | "lunar_api_appearance" => { args.positionals.insert(0, "appearance".to_string()); command = "lunar-api".to_string(); }
        "lunar-api-refresh" | "lunar_api_refresh" => { args.positionals.insert(0, "refresh".to_string()); command = "lunar-api".to_string(); }
        _ => {}
    }
    let ctx = Ctx::new(&args);
    let result = match command.as_str() {
        "check" => cmd_check(&ctx, &args),
        "import" => cmd_import(&ctx, &args),
        "list" => cmd_list(&ctx, &args),
        "use" => cmd_use(&ctx, &args),
        "remove" => cmd_remove(&ctx, &args),
        "refresh" => cmd_refresh(&ctx, &args),
        "pull" => cmd_pull(&ctx, &args),
        "push" => cmd_push(&ctx, &args),
        "token" => cmd_token(&ctx, &args),
        "alt" => cmd_alt(&ctx, &args),
        "social" => cmd_social(&ctx, &args),
        "social-session" | "social_session" | "socialsession" => cmd_social_session(&ctx, &args),
        "lunar-api" | "lunar_api" => cmd_lunar_api(&ctx, &args),
        other => Err(format!("unknown command: {other}")),
    };
    match result {
        Ok(0) => ExitCode::SUCCESS,
        Ok(code) => ExitCode::from(code),
        Err(e) => {
            eprintln!("ojbs-accounts: {e}");
            ExitCode::from(1)
        }
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn require_max_positionals(args: &Args, max: usize) -> Result<(), String> {
    if args.positionals.len() > max {
        return Err(format!(
            "unexpected argument: {}",
            args.positionals[max]
        ));
    }
    Ok(())
}

fn require_one_positional(args: &Args, what: &str) -> Result<String, String> {
    match args.positionals.as_slice() {
        [one] => Ok(one.clone()),
        [] => Err(format!("missing {what}")),
        [_, extra, ..] => Err(format!("unexpected argument: {extra}")),
    }
}

fn read_import_bytes(args: &Args) -> Result<Vec<u8>, String> {
    require_max_positionals(args, 1)?;
    if let Some(path) = args.positionals.first() {
        if args.stdin {
            return Err("give either FILE or --stdin, not both".to_string());
        }
        return fs::read(path).map_err(|e| format!("{path}: {e}"));
    }
    let mut bytes = Vec::new();
    std::io::stdin()
        .read_to_end(&mut bytes)
        .map_err(|e| format!("cannot read stdin: {e}"))?;
    if bytes.is_empty() {
        return Err("no import data (give FILE or pipe data on stdin)".to_string());
    }
    Ok(bytes)
}

fn load_store_or_default(path: &Path) -> Result<AccountStore, String> {
    if path.exists() {
        AccountStore::load(path).map_err(|e| e.to_string())
    } else {
        Ok(AccountStore::default())
    }
}

fn load_existing_store(path: &Path) -> Result<AccountStore, String> {
    if !path.exists() {
        return Err(format!("no account store at {} (import an account first)", path.display()));
    }
    AccountStore::load(path).map_err(|e| e.to_string())
}

fn load_lunar_existing(ctx: &Ctx) -> Result<LunarStore, String> {
    LunarStore::load(&ctx.lunar_path).map_err(|e| e.to_string())
}

fn load_lunar_for_write(ctx: &Ctx) -> Result<LunarStore, String> {
    if ctx.lunar_path.exists() {
        LunarStore::load(&ctx.lunar_path).map_err(|e| e.to_string())
    } else {
        LunarStore::from_value(ctx.lunar_path.clone(), json!({ "accounts": {} }))
            .map_err(|e| e.to_string())
    }
}

fn note_lunar_running(ctx: &Ctx) {
    let pids = lunar::running_pids(&ctx.lunar_dir);
    if !pids.is_empty() {
        let list = pids.iter().map(u32::to_string).collect::<Vec<_>>().join(", ");
        eprintln!(
            "note: Lunar Client is running (pid {list}); restart it for the account change to take effect"
        );
    }
}

fn short_expiry(exp: Option<u64>) -> String {
    match exp {
        None => "unknown".to_string(),
        Some(t) => {
            let iso = jwt::format_iso8601(t);
            let short = format!("{} {}", &iso[..10], &iso[11..16]);
            if t <= jwt::now_unix() {
                format!("{short} UTC (expired)")
            } else {
                format!("{short} UTC")
            }
        }
    }
}

fn store_expiry(a: &StoredAccount) -> Option<u64> {
    a.expires_at.or_else(|| jwt::expiry_unix(&a.access_token))
}

fn lunar_expiry(a: &LunarAccount) -> Option<u64> {
    a.expiry_unix().or_else(|| jwt::expiry_unix(&a.access_token))
}

fn profile_from_lunar(a: &LunarAccount) -> MinecraftProfile {
    MinecraftProfile {
        name: if a.profile_name.is_empty() {
            a.username.clone()
        } else {
            a.profile_name.clone()
        },
        uuid: a.profile_id.clone(),
        access_token: a.access_token.clone(),
        refresh_token: a.refresh_token.clone(),
    }
}

fn lunar_from_stored(a: &StoredAccount) -> LunarAccount {
    let claims = jwt::token_claims(&a.access_token);
    let exp = a.expires_at.or_else(|| claims.as_ref().and_then(|c| c.exp));
    LunarAccount {
        local_id: String::new(),
        username: a.name.clone(),
        account_type: "Xbox".to_string(),
        remote_id: claims.and_then(|c| c.xuid),
        profile_id: lunar::normalize_uuid(&a.uuid),
        profile_name: a.name.clone(),
        access_token: a.access_token.clone(),
        access_token_expires_at: exp.map(jwt::format_iso8601),
        refresh_token: a.refresh_token.clone(),
    }
}

/// Renews a profile: Microsoft refresh token first (it also rotates and returns a new
/// refresh token), falling back to validating the access token when no refresh token exists.
fn renew_profile(access_token: &str, refresh_token: &str) -> Result<MinecraftProfile, String> {
    if !refresh_token.trim().is_empty() {
        auth::profile_from_refresh_token(refresh_token).map_err(|e| e.to_string())
    } else if !access_token.trim().is_empty() {
        auth::profile_from_access_token(access_token).map_err(|e| e.to_string())
    } else {
        Err("account has neither a refresh token nor an access token".to_string())
    }
}

// ---------------------------------------------------------------------------
// check
// ---------------------------------------------------------------------------

fn cmd_check(ctx: &Ctx, args: &Args) -> Result<u8, String> {
    let bytes = read_import_bytes(args)?;
    let text = cookie::decode_bytes(&bytes);
    let records = cookie::parse_records(&text);
    let mut failures = 0u32;
    let mut total = 0usize;
    let mut rows: Vec<Value> = Vec::new();

    for (index, record) in records.into_iter().enumerate() {
        total += 1;
        let number = index + 1;
        match record {
            Ok(creds) => {
                if ctx.json {
                    rows.push(check_json(number, &creds));
                } else {
                    print_check_human(number, &creds);
                }
            }
            Err(e) => {
                failures += 1;
                if ctx.json {
                    rows.push(json!({ "record": number, "ok": false, "error": e.to_string() }));
                } else {
                    println!("record {number}: ERROR {e}");
                }
            }
        }
    }

    if ctx.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({ "records": rows, "ok": failures == 0 }))
                .expect("json value serializes")
        );
    } else {
        println!(
            "{total} record(s), {} ok, {failures} failed (nothing was sent over the network)",
            total - failures as usize
        );
    }
    Ok(if failures == 0 { 0 } else { 1 })
}

fn check_json(record: usize, creds: &ParsedCredentials) -> Value {
    let cookies: Vec<Value> = creds
        .cookies
        .iter()
        .map(|c| json!({ "name": c.name, "domain": c.domain, "secure": c.secure }))
        .collect();
    json!({
        "record": record,
        "ok": true,
        "kind": creds.kind.label(),
        "cookies": cookies,
        "refreshTokenChars": creds.refresh_token.as_deref().map(str::len).unwrap_or(0),
        "accessTokenChars": creds.access_token.as_deref().map(str::len).unwrap_or(0),
    })
}

fn print_check_human(record: usize, creds: &ParsedCredentials) {
    println!("record {record}: {}", creds.kind.label());
    if !creds.cookies.is_empty() {
        let names: Vec<String> = creds
            .cookies
            .iter()
            .map(|c| format!("{}@{}", c.name, c.domain))
            .collect();
        println!("  cookies: {} ({})", creds.cookies.len(), names.join(", "));
        match creds.to_sisu_cookie_header() {
            Ok(header) => {
                let names: Vec<&str> = header
                    .split(';')
                    .filter_map(|p| p.trim().split('=').next())
                    .collect();
                println!("  SISU-eligible cookies: {}", names.join(", "));
            }
            Err(e) => println!("  SISU-eligible cookies: none ({e})"),
        }
    }
    if let Some(token) = &creds.refresh_token {
        let kind = if token.starts_with("M.C") { "Localts/M.C" } else { "Microsoft" };
        println!("  refresh token: yes ({kind}, {} chars)", token.len());
    }
    if let Some(token) = &creds.access_token {
        let claims = jwt::token_claims(token);
        let who = claims
            .as_ref()
            .and_then(|c| c.xuid.as_deref())
            .map(|x| format!(", xuid {x}"))
            .unwrap_or_default();
        let exp = claims
            .as_ref()
            .and_then(|c| c.exp)
            .map(|t| short_expiry(Some(t)))
            .unwrap_or_else(|| "unknown expiry".to_string());
        println!("  access token: yes (JWT, {} chars{who}, {exp})", token.len());
    }
}

// ---------------------------------------------------------------------------
// import
// ---------------------------------------------------------------------------

fn cmd_import(ctx: &Ctx, args: &Args) -> Result<u8, String> {
    let bytes = read_import_bytes(args)?;
    let text = cookie::decode_bytes(&bytes);
    let records = cookie::parse_records(&text);
    let mut store = load_store_or_default(&ctx.store_path)?;
    let mut lunar_store = if args.lunar {
        Some(load_lunar_for_write(ctx)?)
    } else {
        None
    };
    let mut store_changed = false;
    let mut lunar_changed = false;
    let mut failures = 0u32;
    let mut rows: Vec<Value> = Vec::new();
    let mut human: Vec<String> = Vec::new();

    for (index, record) in records.into_iter().enumerate() {
        let number = index + 1;
        let creds = match record {
            Ok(c) => c,
            Err(e) => {
                failures += 1;
                rows.push(json!({ "record": number, "ok": false, "error": e.to_string() }));
                human.push(format!("record {number}: FAILED {e}"));
                continue;
            }
        };
        let profile = match auth::authenticate(&creds) {
            Ok(p) => p,
            Err(e) => {
                failures += 1;
                rows.push(json!({
                    "record": number,
                    "ok": false,
                    "kind": creds.kind.label(),
                    "error": e.to_string(),
                }));
                human.push(format!("record {number} ({}): FAILED {e}", creds.kind.label()));
                continue;
            }
        };
        let source = creds.kind.label();
        let upserted = store.upsert_profile(&profile, &args.label, source);
        store_changed = true;
        if args.activate {
            store.set_active_id(&upserted.id).map_err(|e| e.to_string())?;
        }
        let store_active = store.active_id.as_deref() == Some(upserted.id.as_str());

        let mut lunar_json: Option<Value> = None;
        let mut lunar_note = String::new();
        if let Some(ls) = lunar_store.as_mut() {
            let incoming = LunarAccount::from_profile(&profile);
            match ls.upsert(&incoming) {
                Ok(outcome) => {
                    if let Err(e) = ls.set_active_local_id(&outcome.local_id) {
                        failures += 1;
                        human.push(format!(
                            "record {number} ({source}): stored as {} but Lunar activation failed: {e}",
                            profile.name
                        ));
                        rows.push(json!({
                            "record": number, "ok": false, "kind": source,
                            "profile": { "name": profile.name, "uuid": profile.uuid },
                            "store": { "id": upserted.id, "created": upserted.created, "active": store_active },
                            "error": e.to_string(),
                        }));
                        continue;
                    }
                    lunar_changed = true;
                    lunar_note = format!(
                        "; Lunar: localId {} ({} active)",
                        outcome.local_id,
                        if outcome.created { "new," } else { "updated," }
                    );
                    lunar_json = Some(json!({
                        "localId": outcome.local_id,
                        "created": outcome.created,
                        "active": true,
                    }));
                }
                Err(e) => {
                    failures += 1;
                    human.push(format!(
                        "record {number} ({source}): stored {} but Lunar write failed: {e}",
                        profile.name
                    ));
                    rows.push(json!({
                        "record": number, "ok": false, "kind": source,
                        "profile": { "name": profile.name, "uuid": profile.uuid },
                        "store": { "id": upserted.id, "created": upserted.created, "active": store_active },
                        "error": e.to_string(),
                    }));
                    continue;
                }
            }
        }

        human.push(format!(
            "record {number} ({source}): imported {} ({}) -> store id {} ({}{}){lunar_note}",
            profile.name,
            profile.uuid,
            upserted.id,
            if upserted.created { "new" } else { "updated" },
            if store_active { ", active" } else { "" },
        ));
        rows.push(json!({
            "record": number,
            "ok": true,
            "kind": source,
            "profile": { "name": profile.name, "uuid": profile.uuid },
            "store": { "id": upserted.id, "created": upserted.created, "active": store_active },
            "lunar": lunar_json,
        }));
    }

    if store_changed {
        store.save(&ctx.store_path).map_err(|e| e.to_string())?;
    }
    if lunar_changed {
        if let Some(ls) = lunar_store.as_ref() {
            ls.save().map_err(|e| e.to_string())?;
            note_lunar_running(ctx);
        }
    }

    if ctx.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "ok": failures == 0,
                "store": ctx.store_path,
                "lunar": if args.lunar { Some(&ctx.lunar_path) } else { None },
                "records": rows,
            }))
            .expect("json value serializes")
        );
    } else {
        for line in &human {
            println!("{line}");
        }
        if store_changed {
            println!(
                "store: {} ({} account(s)){}",
                ctx.store_path.display(),
                store.accounts.len(),
                if lunar_changed {
                    format!("; Lunar: {}", ctx.lunar_path.display())
                } else {
                    String::new()
                }
            );
        } else {
            println!("store: {} (unchanged)", ctx.store_path.display());
        }
    }
    Ok(if failures == 0 { 0 } else { 1 })
}

// ---------------------------------------------------------------------------
// list
// ---------------------------------------------------------------------------

fn cmd_list(ctx: &Ctx, args: &Args) -> Result<u8, String> {
    require_max_positionals(args, 0)?;
    if args.lunar {
        let ls = load_lunar_existing(ctx)?;
        let accounts = ls.accounts();
        let active = ls.active_local_id();
        if ctx.json {
            let rows: Vec<Value> = accounts
                .iter()
                .map(|a| {
                    let exp = lunar_expiry(a);
                    json!({
                        "active": active.as_deref() == Some(a.local_id.as_str()),
                        "localId": a.local_id,
                        "name": a.profile_name,
                        "username": a.username,
                        "uuid": a.profile_id,
                        "type": a.account_type,
                        "remoteId": a.remote_id,
                        "expiresAt": exp,
                        "expired": exp.map(|t| t <= jwt::now_unix()),
                        "hasRefreshToken": !a.refresh_token.trim().is_empty(),
                    })
                })
                .collect();
            println!(
                "{}",
                serde_json::to_string_pretty(&json!({
                    "store": "lunar",
                    "path": ctx.lunar_path,
                    "activeLocalId": active,
                    "accounts": rows,
                }))
                .expect("json value serializes")
            );
        } else if accounts.is_empty() {
            println!("no accounts in {} (active: {})", ctx.lunar_path.display(), active.as_deref().unwrap_or("none"));
        } else {
            println!("Lunar Client accounts: {}", ctx.lunar_path.display());
            for a in &accounts {
                let mark = if active.as_deref() == Some(a.local_id.as_str()) { "*" } else { " " };
                println!(
                    "{mark} {:<16} localId={} uuid={} expires={} refresh={} username={} type={}",
                    a.display_name(),
                    a.local_id,
                    if a.profile_id.is_empty() { "-" } else { &a.profile_id },
                    short_expiry(lunar_expiry(a)),
                    if a.refresh_token.trim().is_empty() { "no" } else { "yes" },
                    if a.username.is_empty() { "-" } else { &a.username },
                    if a.account_type.is_empty() { "-" } else { &a.account_type },
                );
            }
        }
        return Ok(0);
    }

    let store = load_store_or_default(&ctx.store_path)?;
    let active = store.active_id.clone();
    if ctx.json {
        let rows: Vec<Value> = store
            .accounts
            .iter()
            .map(|a| {
                let exp = store_expiry(a);
                json!({
                    "active": active.as_deref() == Some(a.id.as_str()),
                    "id": a.id,
                    "name": a.name,
                    "uuid": a.uuid,
                    "label": a.label,
                    "source": a.source,
                    "expiresAt": exp,
                    "expired": exp.map(|t| t <= jwt::now_unix()),
                    "hasRefreshToken": a.can_refresh(),
                    "addedAt": a.added_at,
                    "updatedAt": a.updated_at,
                })
            })
            .collect();
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "store": "ojbs",
                "path": ctx.store_path,
                "activeId": active,
                "accounts": rows,
            }))
            .expect("json value serializes")
        );
    } else if store.accounts.is_empty() {
        println!("no accounts stored in {} (import one with `ojbs-accounts import`)", ctx.store_path.display());
    } else {
        println!("ojbs account store: {}", ctx.store_path.display());
        for a in &store.accounts {
            let mark = if active.as_deref() == Some(a.id.as_str()) { "*" } else { " " };
            println!(
                "{mark} {:<16} id={} uuid={} expires={} refresh={} label={} source={}",
                a.name,
                a.id,
                if a.uuid.is_empty() { "-" } else { &a.uuid },
                short_expiry(store_expiry(a)),
                if a.can_refresh() { "yes" } else { "no" },
                if a.label.is_empty() { "-" } else { &a.label },
                if a.source.is_empty() { "-" } else { &a.source },
            );
        }
    }
    Ok(0)
}

// ---------------------------------------------------------------------------
// use / remove
// ---------------------------------------------------------------------------

fn cmd_use(ctx: &Ctx, args: &Args) -> Result<u8, String> {
    let query = require_one_positional(args, "account query")?;
    if args.lunar {
        let mut ls = load_lunar_existing(ctx)?;
        let account = ls.set_active(&query).map_err(|e| e.to_string())?;
        ls.save().map_err(|e| e.to_string())?;
        note_lunar_running(ctx);
        if ctx.json {
            println!(
                "{}",
                serde_json::to_string_pretty(&json!({
                    "ok": true, "store": "lunar", "activeLocalId": account.local_id,
                    "name": account.profile_name, "uuid": account.profile_id,
                }))
                .expect("json value serializes")
            );
        } else {
            println!(
                "Lunar active account: {} (localId {})",
                account.display_name(),
                account.local_id
            );
        }
        return Ok(0);
    }

    let mut store = load_existing_store(&ctx.store_path)?;
    let account = store.set_active(&query).map_err(|e| e.to_string())?.clone();
    store.save(&ctx.store_path).map_err(|e| e.to_string())?;
    if ctx.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "ok": true, "store": "ojbs", "activeId": account.id,
                "name": account.name, "uuid": account.uuid,
            }))
            .expect("json value serializes")
        );
    } else {
        println!("active account: {} (id {})", account.name, account.id);
    }
    Ok(0)
}

fn cmd_remove(ctx: &Ctx, args: &Args) -> Result<u8, String> {
    let query = require_one_positional(args, "account query")?;
    if args.lunar {
        let mut ls = load_lunar_existing(ctx)?;
        let removed = ls.remove(&query).map_err(|e| e.to_string())?;
        ls.save().map_err(|e| e.to_string())?;
        note_lunar_running(ctx);
        if ctx.json {
            println!(
                "{}",
                serde_json::to_string_pretty(&json!({
                    "ok": true, "store": "lunar", "removedLocalId": removed.local_id,
                    "name": removed.profile_name, "activeLocalId": ls.active_local_id(),
                }))
                .expect("json value serializes")
            );
        } else {
            println!(
                "removed from Lunar: {} (localId {}); active is now {}",
                removed.display_name(),
                removed.local_id,
                ls.active_local_id().as_deref().unwrap_or("none")
            );
        }
        return Ok(0);
    }

    let mut store = load_existing_store(&ctx.store_path)?;
    let removed = store.remove(&query).map_err(|e| e.to_string())?;
    store.save(&ctx.store_path).map_err(|e| e.to_string())?;
    if ctx.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "ok": true, "store": "ojbs", "removedId": removed.id,
                "name": removed.name, "activeId": store.active_id,
            }))
            .expect("json value serializes")
        );
    } else {
        println!(
            "removed: {} (id {}); active is now {}",
            removed.name,
            removed.id,
            store
                .active()
                .map(|a| format!("{} ({})", a.name, a.id))
                .unwrap_or_else(|| "none".to_string())
        );
    }
    Ok(0)
}

// ---------------------------------------------------------------------------
// refresh
// ---------------------------------------------------------------------------

fn cmd_refresh(ctx: &Ctx, args: &Args) -> Result<u8, String> {
    require_max_positionals(args, 1)?;
    if args.lunar {
        return refresh_lunar(ctx, args);
    }

    let mut store = load_existing_store(&ctx.store_path)?;
    let targets: Vec<StoredAccount> = if args.all {
        store.accounts.clone()
    } else {
        let query = match args.positionals.first() {
            Some(q) => q.clone(),
            None => store
                .active()
                .map(|a| a.id.clone())
                .ok_or_else(|| "no active account; pass a query or --all".to_string())?,
        };
        vec![store.find(&query).map_err(|e| e.to_string())?.clone()]
    };
    if targets.is_empty() {
        return Err("no accounts stored to refresh".to_string());
    }

    // Resolve against the file state first; each success updates the in-memory store.
    let mut failures = 0u32;
    let mut refreshed = 0u32;
    let mut rows: Vec<Value> = Vec::new();
    let mut human: Vec<String> = Vec::new();
    for account in &targets {
        match renew_profile(&account.access_token, &account.refresh_token) {
            Ok(profile) => {
                let updated = store.update_tokens(&account.id, &profile).map_err(|e| e.to_string())?.clone();
                refreshed += 1;
                let exp = store_expiry(&updated);
                human.push(format!(
                    "refreshed {} ({}): expires={} refresh={}",
                    updated.name,
                    updated.uuid,
                    short_expiry(exp),
                    if updated.can_refresh() { "yes" } else { "no" },
                ));
                rows.push(json!({
                    "id": updated.id, "ok": true, "name": updated.name, "uuid": updated.uuid,
                    "expiresAt": exp, "hasRefreshToken": updated.can_refresh(),
                }));
            }
            Err(e) => {
                failures += 1;
                human.push(format!("FAILED {} ({}): {e}", account.name, account.id));
                rows.push(json!({ "id": account.id, "ok": false, "name": account.name, "error": e }));
            }
        }
    }
    if refreshed > 0 {
        store.save(&ctx.store_path).map_err(|e| e.to_string())?;
    }
    if ctx.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({ "ok": failures == 0, "store": "ojbs", "results": rows }))
                .expect("json value serializes")
        );
    } else {
        for line in &human {
            println!("{line}");
        }
    }
    Ok(if failures == 0 { 0 } else { 1 })
}

fn refresh_lunar(ctx: &Ctx, args: &Args) -> Result<u8, String> {
    let mut ls = load_lunar_existing(ctx)?;
    let targets: Vec<LunarAccount> = if args.all {
        ls.accounts()
    } else {
        match args.positionals.first() {
            Some(q) => vec![ls.resolve(q).map_err(|e| e.to_string())?],
            None => {
                let active = ls
                    .active_local_id()
                    .ok_or_else(|| "Lunar has no active account; pass a query or --all".to_string())?;
                vec![ls.resolve(&active).map_err(|e| e.to_string())?]
            }
        }
    };
    if targets.is_empty() {
        return Err("Lunar accounts.json has no accounts to refresh".to_string());
    }

    let mut failures = 0u32;
    let mut refreshed = 0u32;
    let mut rows: Vec<Value> = Vec::new();
    let mut human: Vec<String> = Vec::new();
    for account in &targets {
        match renew_profile(&account.access_token, &account.refresh_token) {
            Ok(profile) => {
                let updated = ls
                    .update_from_profile(&account.local_id, &profile)
                    .map_err(|e| e.to_string())?;
                refreshed += 1;
                let exp = lunar_expiry(&updated);
                human.push(format!(
                    "refreshed Lunar {} (localId {}): expires={} refresh={}",
                    updated.display_name(),
                    updated.local_id,
                    short_expiry(exp),
                    if updated.refresh_token.trim().is_empty() { "no" } else { "yes" },
                ));
                rows.push(json!({
                    "localId": updated.local_id, "ok": true, "name": updated.profile_name,
                    "uuid": updated.profile_id, "expiresAt": exp,
                    "hasRefreshToken": !updated.refresh_token.trim().is_empty(),
                }));
            }
            Err(e) => {
                failures += 1;
                human.push(format!(
                    "FAILED Lunar {} (localId {}): {e}",
                    account.display_name(),
                    account.local_id
                ));
                rows.push(json!({
                    "localId": account.local_id, "ok": false,
                    "name": account.profile_name, "error": e,
                }));
            }
        }
    }
    if refreshed > 0 {
        ls.save().map_err(|e| e.to_string())?;
        note_lunar_running(ctx);
    }
    if ctx.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({ "ok": failures == 0, "store": "lunar", "results": rows }))
                .expect("json value serializes")
        );
    } else {
        for line in &human {
            println!("{line}");
        }
    }
    Ok(if failures == 0 { 0 } else { 1 })
}

// ---------------------------------------------------------------------------
// pull / push / token
// ---------------------------------------------------------------------------

fn cmd_pull(ctx: &Ctx, args: &Args) -> Result<u8, String> {
    let query = require_one_positional(args, "Lunar account query")?;
    let ls = load_lunar_existing(ctx)?;
    let account = ls.resolve(&query).map_err(|e| e.to_string())?;
    let profile = profile_from_lunar(&account);
    let mut store = load_store_or_default(&ctx.store_path)?;
    let upserted = store.upsert_profile(&profile, &args.label, "lunar-client");
    if args.activate {
        store.set_active_id(&upserted.id).map_err(|e| e.to_string())?;
    }
    store.save(&ctx.store_path).map_err(|e| e.to_string())?;
    if ctx.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "ok": true, "id": upserted.id, "created": upserted.created,
                "name": profile.name, "uuid": profile.uuid,
                "active": store.active_id.as_deref() == Some(upserted.id.as_str()),
                "expiresAt": store_expiry(store.find(&upserted.id).map_err(|e| e.to_string())?),
            }))
            .expect("json value serializes")
        );
    } else {
        println!(
            "pulled Lunar account {} ({}) -> store id {} ({}); run `refresh` if its token is expired",
            profile.name,
            profile.uuid,
            upserted.id,
            if upserted.created { "new" } else { "updated" }
        );
    }
    Ok(0)
}

fn cmd_push(ctx: &Ctx, args: &Args) -> Result<u8, String> {
    let query = require_one_positional(args, "stored account query")?;
    let store = load_existing_store(&ctx.store_path)?;
    let account = store.find(&query).map_err(|e| e.to_string())?.clone();
    if account.uuid.is_empty() {
        return Err(format!("stored account {} has no Minecraft UUID; refresh it first", account.name));
    }
    let mut ls = load_lunar_for_write(ctx)?;
    let incoming = lunar_from_stored(&account);
    let outcome = ls.upsert(&incoming).map_err(|e| e.to_string())?;
    ls.set_active_local_id(&outcome.local_id).map_err(|e| e.to_string())?;
    ls.save().map_err(|e| e.to_string())?;
    note_lunar_running(ctx);
    if ctx.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "ok": true, "localId": outcome.local_id, "created": outcome.created,
                "active": true, "name": account.name, "uuid": account.uuid,
                "lunarPath": ctx.lunar_path,
            }))
            .expect("json value serializes")
        );
    } else {
        println!(
            "pushed {} ({}) -> Lunar localId {} ({}; active)",
            account.name,
            account.uuid,
            outcome.local_id,
            if outcome.created { "new" } else { "updated" }
        );
    }
    Ok(0)
}

fn cmd_token(ctx: &Ctx, args: &Args) -> Result<u8, String> {
    require_max_positionals(args, 1)?;
    let token = if args.lunar {
        let ls = load_lunar_existing(ctx)?;
        let account = match args.positionals.first() {
            Some(q) => ls.resolve(q).map_err(|e| e.to_string())?,
            None => {
                let active = ls
                    .active_local_id()
                    .ok_or_else(|| "Lunar has no active account".to_string())?;
                ls.resolve(&active).map_err(|e| e.to_string())?
            }
        };
        account.access_token
    } else {
        let store = load_existing_store(&ctx.store_path)?;
        let account = match args.positionals.first() {
            Some(q) => store.find(q).map_err(|e| e.to_string())?,
            None => store
                .active()
                .ok_or_else(|| "no active account; pass a query".to_string())?,
        };
        account.access_token.clone()
    };
    if token.trim().is_empty() {
        return Err("account has no access token".to_string());
    }
    println!("{}", token.trim());
    Ok(0)
}
// ---------------------------------------------------------------------------
// alt
// ---------------------------------------------------------------------------

fn alt_path(ctx: &Ctx) -> PathBuf {
    lunar_alt::altmanager_path(&ctx.mc_data_dir)
}

fn load_alt_for_read(ctx: &Ctx) -> Result<AltStore, String> {
    let path = alt_path(ctx);
    if !path.exists() {
        return AltStore::from_json(path, "[]").map_err(|e| e.to_string());
    }
    AltStore::load(&path).map_err(|e| e.to_string())
}

fn load_alt_for_write(ctx: &Ctx) -> Result<AltStore, String> {
    let path = alt_path(ctx);
    if path.exists() {
        AltStore::load(&path).map_err(|e| e.to_string())
    } else {
        AltStore::from_json(path, "[]").map_err(|e| e.to_string())
    }
}

fn alt_subcommand(args: &Args) -> Result<String, String> {
    match args.positionals.first() {
        Some(s) => Ok(s.clone()),
        None => Err("missing alt subcommand (list, add, remove, use)".to_string()),
    }
}

fn alt_rest(args: &Args) -> &[String] {
    if args.positionals.is_empty() { &[] } else { &args.positionals[1..] }
}

fn cmd_alt(ctx: &Ctx, args: &Args) -> Result<u8, String> {
    let sub = alt_subcommand(args)?;
    match sub.as_str() {
        "list" => cmd_alt_list(ctx, args),
        "add" => cmd_alt_add(ctx, args),
        "remove" => cmd_alt_remove(ctx, args),
        "use" => cmd_alt_use(ctx, args),
        other => Err(format!("unknown alt subcommand: {other}")),
    }
}

fn cmd_alt_list(ctx: &Ctx, _args: &Args) -> Result<u8, String> {
    let store = load_alt_for_read(ctx)?;
    let accounts = store.accounts();
    let warnings = store.warnings();
    if ctx.json {
        let rows: Vec<serde_json::Value> = accounts
            .iter()
            .map(|a| serde_json::json!({
                "username": a.username,
                "uuid": a.uuid,
                "cracked": a.cracked,
                "lastUsed": a.last_used,
                "hasAccessToken": !a.access_token.trim().is_empty(),
                "hasRefreshToken": !a.refresh_token.trim().is_empty(),
            }))
            .collect();
        println!("{}", serde_json::to_string_pretty(&serde_json::json!({
            "store": "alt",
            "path": alt_path(ctx),
            "accounts": rows,
            "warnings": warnings,
        })).expect("json"));
    } else {
        println!("Lunar alt manager: {}", alt_path(ctx).display());
        if accounts.is_empty() {
            println!("no alt accounts");
        } else {
            for a in accounts {
                println!(
                    "{:<16} uuid={} cracked={} lastUsed={} access={} refresh={}",
                    a.username,
                    if a.uuid.is_empty() { "-" } else { &a.uuid },
                    a.cracked,
                    a.last_used,
                    if a.access_token.trim().is_empty() { "no" } else { "yes" },
                    if a.refresh_token.trim().is_empty() { "no" } else { "yes" },
                );
            }
        }
        for w in warnings {
            eprintln!("warning: {w}");
        }
    }
    Ok(0)
}

fn cmd_alt_add(ctx: &Ctx, args: &Args) -> Result<u8, String> {
    let rest = alt_rest(args);
    let mut username = String::new();
    let mut uuid = String::new();
    let mut access_token = String::new();
    let mut refresh_token = String::new();
    let mut cracked = false;
    let mut last_used: i64 = 0;
    let mut i = 0usize;
    while i < rest.len() {
        match rest[i].as_str() {
            "--uuid" => { i += 1; uuid = rest.get(i).cloned().ok_or("--uuid needs value")?; }
            "--access-token" => { i += 1; access_token = rest.get(i).cloned().ok_or("--access-token needs value")?; }
            "--refresh-token" => { i += 1; refresh_token = rest.get(i).cloned().ok_or("--refresh-token needs value")?; }
            "--cracked" => { cracked = true; }
            "--last-used" => { i += 1; last_used = rest.get(i).and_then(|v| v.parse().ok()).ok_or("--last-used needs integer")?; }
            other if other.starts_with("--") => return Err(format!("unexpected argument: {other}")),
            other => { if username.is_empty() { username = other.to_string(); } else { return Err(format!("unexpected argument: {other}")); } }
        }
        i += 1;
    }
    if username.is_empty() {
        return Err("missing username".to_string());
    }
    if cracked || (access_token.trim().is_empty() && refresh_token.trim().is_empty()) {
        cracked = true;
    }
    let account = if cracked {
        AltAccount::offline(&username, last_used).map_err(|e| e.to_string())?
    } else {
        if uuid.trim().is_empty() {
            uuid = lunar_alt::offline_uuid(&username);
        }
        AltAccount {
            username: username.clone(),
            uuid,
            access_token,
            refresh_token,
            cracked: false,
            last_used,
        }
    };
    account.validate().map_err(|e| e.to_string())?;
    let mut store = load_alt_for_write(ctx)?;
    store.add(account.clone()).map_err(|e| e.to_string())?;
    store.save().map_err(|e| e.to_string())?;
    if ctx.json {
        println!("{}", serde_json::to_string_pretty(&serde_json::json!({
            "ok": true, "path": alt_path(ctx), "username": account.username, "uuid": account.uuid, "cracked": account.cracked,
        })).expect("json"));
    } else {
        println!("added alt: {} ({})", account.username, account.uuid);
    }
    Ok(0)
}

fn cmd_alt_remove(ctx: &Ctx, args: &Args) -> Result<u8, String> {
    let rest = alt_rest(args);
    let query = rest.first().cloned().ok_or_else(|| "missing account query".to_string())?;
    let mut store = load_alt_for_write(ctx)?;
    let removed = store.remove(&query).map_err(|e| e.to_string())?;
    store.save().map_err(|e| e.to_string())?;
    if ctx.json {
        println!("{}", serde_json::to_string_pretty(&serde_json::json!({
            "ok": true, "removed": removed.username, "uuid": removed.uuid,
        })).expect("json"));
    } else {
        println!("removed alt: {}", removed.username);
    }
    Ok(0)
}

fn cmd_alt_use(ctx: &Ctx, args: &Args) -> Result<u8, String> {
    let rest = alt_rest(args);
    let query = rest.first().cloned().ok_or_else(|| "missing account query".to_string())?;
    let mut store = load_alt_for_write(ctx)?;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0);
    store.touch(&query, now).map_err(|e| e.to_string())?;
    store.save().map_err(|e| e.to_string())?;
    if ctx.json {
        println!("{}", serde_json::to_string_pretty(&serde_json::json!({
            "ok": true, "used": query,
        })).expect("json"));
    } else {
        println!("used alt: {query}");
    }
    Ok(0)
}

// ---------------------------------------------------------------------------
// social
// ---------------------------------------------------------------------------

fn cmd_social(ctx: &Ctx, args: &Args) -> Result<u8, String> {
    if args.positionals.first().map(|s| s.as_str()) == Some("session") {
        let mut forwarded = args.clone();
        forwarded.positionals.remove(0);
        return cmd_social_session(ctx, &forwarded);
    }
    let sub = args.positionals.first().cloned().ok_or_else(|| "missing social subcommand (status, friends, conversations, messages)".to_string())?;
    // optional positional token file after subcommand
    let token_path = args.token_file.clone().or_else(|| {
        args.positionals.get(1).map(PathBuf::from)
    });
    let has_token = token_path.as_ref().map(|p| p.is_file()).unwrap_or(false);
    if !(args.live && has_token) {
        println!("social: network disabled; rerun with --live and a token file");
        return Ok(1);
    }
    match sub.as_str() {
        "status" => {
            if ctx.json { println!("{}", serde_json::json!({"ok":false,"reason":"not implemented"})); }
            else { println!("social status: live mode not implemented in this build"); }
            Ok(1)
        }
        "friends" => {
            if ctx.json { println!("{}", serde_json::json!({"ok":false,"reason":"not implemented"})); }
            else { println!("social friends: live mode not implemented in this build"); }
            Ok(1)
        }
        "conversations" => {
            if ctx.json { println!("{}", serde_json::json!({"ok":false,"reason":"not implemented"})); }
            else { println!("social conversations: live mode not implemented in this build"); }
            Ok(1)
        }
        "messages" => {
            if ctx.json { println!("{}", serde_json::json!({"ok":false,"reason":"not implemented"})); }
            else { println!("social messages: live mode not implemented in this build"); }
            Ok(1)
        }
        other => Err(format!("unknown social subcommand: {other}")),
    }
}

// ---------------------------------------------------------------------------
// social-session (local store + gated network ops)
// ---------------------------------------------------------------------------
fn social_store_path(_ctx: &Ctx, args: &Args) -> PathBuf {
    if let Some(p) = args.social_store.clone() {
        return p;
    }
    if let Some(p) = args.store.clone() {
        return p;
    }
    if let Ok(v) = std::env::var("OJBS_SOCIAL_STORE") {
        if !v.is_empty() {
            return PathBuf::from(v);
        }
    }
    if let Ok(v) = std::env::var("SOCIAL_STORE") {
        if !v.is_empty() {
            return PathBuf::from(v);
        }
    }
    ojbs_accounts::social_store::default_social_path()
}

fn load_social_store(path: &Path) -> Result<ojbs_accounts::social_store::SocialStore, String> {
    ojbs_accounts::social_store::SocialStore::load_or_default(path).map_err(|e| e.to_string())
}

fn social_network_allowed(args: &Args) -> bool {
    if !args.live {
        return false;
    }
    let token_path = args.token_file.clone().or_else(|| {
        args.positionals
            .iter()
            .map(PathBuf::from)
            .find(|p| p.is_file())
    });
    token_path.map(|p| p.is_file()).unwrap_or(false)
}

fn cmd_social_session(ctx: &Ctx, args: &Args) -> Result<u8, String> {
    let tokens = args.positionals.clone();
    if tokens.is_empty() {
        return Err("missing social-session subcommand (friends, requests, conversations, note, favourite, mute, privacy)".to_string());
    }
    let path = social_store_path(ctx, args);

    let group = tokens[0].as_str();
    let rest: &[String] = if tokens.len() > 1 { &tokens[1..] } else { &[] };

    match group {
        "friends" | "friend" | "fr" => {
            let action = rest.first().cloned().unwrap_or_else(|| "list".to_string());
            let action_args = if rest.is_empty() { &[] as &[String] } else { &rest[1..] };
            match action.as_str() {
                "list" | "ls" => {
                    let store = load_social_store(&path)?;
                    if ctx.json {
                        let rows: Vec<Value> = store
                            .friends
                            .iter()
                            .map(|f| {
                                json!({
                                    "uuid": f.uuid,
                                    "name": f.name,
                                    "status": f.status.to_string(),
                                    "online": f.is_online(),
                                    "lastSeen": f.last_seen,
                                    "note": f.note,
                                    "favourite": f.favourite,
                                    "group": f.group,
                                })
                            })
                            .collect();
                        println!(
                            "{}",
                            serde_json::to_string_pretty(&json!({
                                "store": path,
                                "friends": rows,
                                "count": rows.len(),
                            }))
                            .expect("json")
                        );
                    } else {
                        println!("social friends: {}", path.display());
                        if store.friends.is_empty() {
                            println!("no friends");
                        } else {
                            let mut friends: Vec<&ojbs_accounts::social_store::StoredFriend> =
                                store.friends.iter().collect();
                            friends.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.uuid.cmp(&b.uuid)));
                            println!("{:<36} {:<16} {:<10} {:<4} {}", "UUID", "NAME", "STATUS", "FAV", "NOTE");
                            for f in friends {
                                println!(
                                    "{:<36} {:<16} {:<10} {:<4} {}",
                                    f.uuid,
                                    if f.name.is_empty() { "-" } else { &f.name },
                                    f.status.to_string(),
                                    if f.favourite { "yes" } else { "no" },
                                    if f.note.is_empty() { "-" } else { &f.note },
                                );
                            }
                        }
                    }
                    Ok(0)
                }
                "add" => {
                    if !social_network_allowed(args) {
                        println!("social-session: network disabled; rerun with --live and a token file");
                        return Ok(1);
                    }
                    println!("social-session friends add: live mode not implemented in this build");
                    Ok(1)
                }
                "remove" | "rm" | "delete" => {
                    if !social_network_allowed(args) {
                        println!("social-session: network disabled; rerun with --live and a token file");
                        return Ok(1);
                    }
                    println!("social-session friends remove: live mode not implemented in this build");
                    Ok(1)
                }
                "note" => {
                    if action_args.len() < 2 {
                        return Err("usage: social-session friends note <uuid> <text...>".to_string());
                    }
                    let uuid = &action_args[0];
                    let text = action_args[1..].join(" ");
                    let mut store = load_social_store(&path)?;
                    if !store.set_note(uuid, &text) {
                        return Err(format!("no friend {uuid} in the social store"));
                    }
                    store.save(&path).map_err(|e| e.to_string())?;
                    if ctx.json {
                        println!(
                            "{}",
                            serde_json::to_string_pretty(&json!({"ok": true, "uuid": uuid, "note": text})).expect("json")
                        );
                    } else {
                        println!("note set for {uuid}");
                    }
                    Ok(0)
                }
                "favourite" | "favorite" | "fav" | "pin" => {
                    if action_args.is_empty() {
                        return Err("usage: social-session friends favourite <uuid> [true|false]".to_string());
                    }
                    let uuid = &action_args[0];
                    let fav = action_args
                        .get(1)
                        .map(|v| matches!(v.to_ascii_lowercase().as_str(), "true" | "1" | "yes" | "on"))
                        .unwrap_or(true);
                    let mut store = load_social_store(&path)?;
                    if !store.set_favourite(uuid, fav) {
                        return Err(format!("no friend {uuid} in the social store"));
                    }
                    store.save(&path).map_err(|e| e.to_string())?;
                    if ctx.json {
                        println!(
                            "{}",
                            serde_json::to_string_pretty(&json!({"ok": true, "uuid": uuid, "favourite": fav})).expect("json")
                        );
                    } else {
                        println!("favourite set for {uuid}: {fav}");
                    }
                    Ok(0)
                }
                other => Err(format!("unknown friends subcommand: {other}")),
            }
        }
        "requests" | "request" | "req" => {
            let action = rest.first().cloned().unwrap_or_else(|| "list".to_string());
            match action.as_str() {
                "list" | "ls" => {
                    let store = load_social_store(&path)?;
                    if ctx.json {
                        let rows: Vec<Value> = store
                            .requests
                            .iter()
                            .map(|r| {
                                json!({
                                    "uuid": r.uuid,
                                    "name": r.name,
                                    "direction": r.direction.to_string(),
                                    "sentAt": r.sent_at,
                                })
                            })
                            .collect();
                        println!(
                            "{}",
                            serde_json::to_string_pretty(&json!({
                                "store": path,
                                "requests": rows,
                                "count": rows.len(),
                            }))
                            .expect("json")
                        );
                    } else {
                        println!("social requests: {}", path.display());
                        if store.requests.is_empty() {
                            println!("no pending requests");
                        } else {
                            println!("{:<36} {:<16} {:<10} {}", "UUID", "NAME", "DIRECTION", "SENT_AT");
                            for r in &store.requests {
                                println!(
                                    "{:<36} {:<16} {:<10} {}",
                                    r.uuid,
                                    if r.name.is_empty() { "-" } else { &r.name },
                                    r.direction.to_string(),
                                    r.sent_at,
                                );
                            }
                        }
                    }
                    Ok(0)
                }
                "accept" => {
                    if !social_network_allowed(args) {
                        println!("social-session: network disabled; rerun with --live and a token file");
                        return Ok(1);
                    }
                    println!("social-session requests accept: live mode not implemented in this build");
                    Ok(1)
                }
                "deny" => {
                    if !social_network_allowed(args) {
                        println!("social-session: network disabled; rerun with --live and a token file");
                        return Ok(1);
                    }
                    println!("social-session requests deny: live mode not implemented in this build");
                    Ok(1)
                }
                "cancel" => {
                    if !social_network_allowed(args) {
                        println!("social-session: network disabled; rerun with --live and a token file");
                        return Ok(1);
                    }
                    println!("social-session requests cancel: live mode not implemented in this build");
                    Ok(1)
                }
                other => Err(format!("unknown requests subcommand: {other}")),
            }
        }
        "conversations" | "conversation" | "conv" | "chats" => {
            let action = rest.first().cloned().unwrap_or_else(|| "list".to_string());
            let action_args = if rest.is_empty() { &[] as &[String] } else { &rest[1..] };
            match action.as_str() {
                "list" | "ls" => {
                    let store = load_social_store(&path)?;
                    if ctx.json {
                        let rows: Vec<Value> = store
                            .conversations
                            .iter()
                            .map(|(id, c)| {
                                json!({
                                    "id": id,
                                    "participants": c.participants,
                                    "unread": c.unread,
                                    "muted": c.muted,
                                    "lastMessage": c.last_message,
                                    "messageCount": c.messages.len(),
                                })
                            })
                            .collect();
                        println!(
                            "{}",
                            serde_json::to_string_pretty(&json!({
                                "store": path,
                                "conversations": rows,
                                "count": rows.len(),
                                "totalUnread": store.total_unread(),
                            }))
                            .expect("json")
                        );
                    } else {
                        println!("social conversations: {}", path.display());
                        if store.conversations.is_empty() {
                            println!("no conversations");
                        } else {
                            println!("{:<36} {:<8} {:<6} {:<6} {}", "ID", "UNREAD", "MUTED", "MSGS", "LAST");
                            for (id, c) in &store.conversations {
                                let last = c
                                    .last_message
                                    .as_ref()
                                    .map(|m| m.text.as_str())
                                    .unwrap_or("-");
                                println!(
                                    "{:<36} {:<8} {:<6} {:<6} {}",
                                    id,
                                    c.unread,
                                    if c.muted { "yes" } else { "no" },
                                    c.messages.len(),
                                    last,
                                );
                            }
                        }
                    }
                    Ok(0)
                }
                "read" => {
                    if action_args.is_empty() {
                        return Err("usage: social-session conversations read <id>".to_string());
                    }
                    let id = &action_args[0];
                    let mut store = load_social_store(&path)?;
                    let cleared = store.mark_read(id);
                    store.save(&path).map_err(|e| e.to_string())?;
                    let conv = store.conversation(id);
                    if ctx.json {
                        let messages: Vec<Value> = conv
                            .map(|c| {
                                c.messages
                                    .iter()
                                    .map(|m| {
                                        json!({
                                            "id": m.id,
                                            "sender": m.sender,
                                            "senderName": m.sender_name,
                                            "at": m.at,
                                            "text": m.text,
                                            "edited": m.edited,
                                        })
                                    })
                                    .collect()
                            })
                            .unwrap_or_default();
                        println!(
                            "{}",
                            serde_json::to_string_pretty(&json!({
                                "store": path,
                                "conversation": id,
                                "cleared": cleared,
                                "unread": conv.map(|c| c.unread).unwrap_or(0),
                                "muted": conv.map(|c| c.muted).unwrap_or(false),
                                "messages": messages,
                            }))
                            .expect("json")
                        );
                    } else {
                        println!("conversation {id}:");
                        if let Some(c) = conv {
                            for m in &c.messages {
                                println!(
                                    "[{}] {}: {}",
                                    m.at,
                                    if m.sender_name.is_empty() { &m.sender } else { &m.sender_name },
                                    m.text
                                );
                            }
                            if c.messages.is_empty() {
                                println!("(no messages)");
                            }
                        } else {
                            println!("(unknown conversation)");
                        }
                        if cleared > 0 {
                            println!("marked read: cleared {cleared}");
                        }
                    }
                    Ok(0)
                }
                "send" => {
                    if action_args.len() < 2 {
                        return Err("usage: social-session conversations send <id> <text...>".to_string());
                    }
                    if !social_network_allowed(args) {
                        println!("social-session: network disabled; rerun with --live and a token file");
                        return Ok(1);
                    }
                    println!("social-session conversations send: live mode not implemented in this build");
                    Ok(1)
                }
                "mute" => {
                    if action_args.is_empty() {
                        return Err("usage: social-session conversations mute <id> [true|false]".to_string());
                    }
                    let id = &action_args[0];
                    let muted = action_args
                        .get(1)
                        .map(|v| matches!(v.to_ascii_lowercase().as_str(), "true" | "1" | "yes" | "on"))
                        .unwrap_or(true);
                    let mut store = load_social_store(&path)?;
                    if store.conversation(id).is_none() {
                        return Err(format!("no conversation {id} in the social store"));
                    }
                    store.set_muted(id, muted);
                    store.save(&path).map_err(|e| e.to_string())?;
                    if ctx.json {
                        println!(
                            "{}",
                            serde_json::to_string_pretty(&json!({"ok": true, "conversation": id, "muted": muted})).expect("json")
                        );
                    } else {
                        println!("conversation {id} muted={muted}");
                    }
                    Ok(0)
                }
                other => Err(format!("unknown conversations subcommand: {other}")),
            }
        }
        "note" => {
            if rest.len() < 2 {
                return Err("usage: social-session note <uuid> <text...>".to_string());
            }
            let uuid = &rest[0];
            let text = rest[1..].join(" ");
            let mut store = load_social_store(&path)?;
            if !store.set_note(uuid, &text) {
                return Err(format!("no friend {uuid} in the social store"));
            }
            store.save(&path).map_err(|e| e.to_string())?;
            if ctx.json {
                println!("{}", serde_json::to_string_pretty(&json!({"ok": true, "uuid": uuid, "note": text})).expect("json"));
            } else {
                println!("note set for {uuid}");
            }
            Ok(0)
        }
        "favourite" | "favorite" | "fav" | "pin" => {
            if rest.is_empty() {
                return Err("usage: social-session favourite <uuid> [true|false]".to_string());
            }
            let uuid = &rest[0];
            let fav = rest
                .get(1)
                .map(|v| matches!(v.to_ascii_lowercase().as_str(), "true" | "1" | "yes" | "on"))
                .unwrap_or(true);
            let mut store = load_social_store(&path)?;
            if !store.set_favourite(uuid, fav) {
                return Err(format!("no friend {uuid} in the social store"));
            }
            store.save(&path).map_err(|e| e.to_string())?;
            if ctx.json {
                println!("{}", serde_json::to_string_pretty(&json!({"ok": true, "uuid": uuid, "favourite": fav})).expect("json"));
            } else {
                println!("favourite set for {uuid}: {fav}");
            }
            Ok(0)
        }
        "mute" => {
            if rest.is_empty() {
                return Err("usage: social-session mute <conversation> [true|false]".to_string());
            }
            let id = &rest[0];
            let muted = rest
                .get(1)
                .map(|v| matches!(v.to_ascii_lowercase().as_str(), "true" | "1" | "yes" | "on"))
                .unwrap_or(true);
            let mut store = load_social_store(&path)?;
            if store.conversation(id).is_none() {
                return Err(format!("no conversation {id} in the social store"));
            }
            store.set_muted(id, muted);
            store.save(&path).map_err(|e| e.to_string())?;
            if ctx.json {
                println!("{}", serde_json::to_string_pretty(&json!({"ok": true, "conversation": id, "muted": muted})).expect("json"));
            } else {
                println!("conversation {id} muted={muted}");
            }
            Ok(0)
        }
        "privacy" => {
            let action = rest.first().cloned().unwrap_or_else(|| "show".to_string());
            match action.as_str() {
                "show" => {
                    let store = load_social_store(&path)?;
                    let p = &store.settings.privacy;
                    if ctx.json {
                        println!(
                            "{}",
                            serde_json::to_string_pretty(&json!({
                                "store": path,
                                "privacy": p,
                            }))
                            .expect("json")
                        );
                    } else {
                        println!("privacy: {}", path.display());
                        println!("  allowFriendRequests: {}", p.allow_friend_requests);
                        println!("  lastSeenVisibility: {}", p.last_seen_visibility);
                        println!("  countryFlagVisibility: {}", p.country_flag_visibility);
                        println!("  groupInvitePrivacy: {}", p.group_invite_privacy);
                        println!("  showStatus: {}", p.show_status);
                    }
                    Ok(0)
                }
                "set" => {
                    if !social_network_allowed(args) {
                        println!("social-session: network disabled; rerun with --live and a token file");
                        return Ok(1);
                    }
                    println!("social-session privacy set: live mode not implemented in this build");
                    Ok(1)
                }
                other => Err(format!("unknown privacy subcommand: {other}")),
            }
        }
        other => Err(format!("unknown social-session subcommand: {other}")),
    }
}

// ---------------------------------------------------------------------------
// lunar-api
// ---------------------------------------------------------------------------

fn cmd_lunar_api(ctx: &Ctx, args: &Args) -> Result<u8, String> {
    let sub = args.positionals.first().cloned().ok_or_else(|| "missing lunar-api subcommand (appearance, refresh)".to_string())?;
    let rest = if args.positionals.is_empty() { &[] as &[String] } else { &args.positionals[1..] };
    match sub.as_str() {
        "appearance" => {
            let uuid = rest.first().cloned().ok_or_else(|| "missing uuid".to_string())?;
            if args.offline {
                if ctx.json {
                    println!("{}", serde_json::to_string_pretty(&serde_json::json!({"offline": true, "uuid": uuid})).expect("json"));
                } else {
                    println!("offline mode: skipping network for {uuid}");
                }
                return Ok(0);
            }
            // online
            let client = lunar_api::LunarApi::new(lunar_api::UreqHttpTransport);
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
            match client.appearance(&uuid, now) {
                Ok(Some(user)) => {
                    if ctx.json {
                        println!("{}", serde_json::to_string_pretty(&user).unwrap_or_default());
                    } else {
                        println!("username  {}", user.username);
                        println!("uuid      {}", user.uuid);
                        println!("cosmetics {}", user.cosmetics.len());
                    }
                    Ok(0)
                }
                Ok(None) => {
                    if ctx.json { println!("{}", serde_json::json!({"user": null})); }
                    else { println!("no Lunar appearance for {uuid}"); }
                    Ok(0)
                }
                Err(e) => Err(e.to_string()),
            }
        }
        "refresh" => {
            // refresh cached? just alias appearance for each uuid
            if rest.is_empty() { return Err("missing uuid".to_string()); }
            let mut failures = 0u8;
            for uuid in rest {
                if args.offline {
                    if ctx.json { println!("{}", serde_json::json!({"offline": true, "uuid": uuid})); }
                    else { println!("offline mode: skipping network for {uuid}"); }
                    continue;
                }
                let client = lunar_api::LunarApi::new(lunar_api::UreqHttpTransport);
                let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
                match client.appearance(uuid, now) {
                    Ok(_) => { if !ctx.json { println!("refreshed {uuid}"); } }
                    Err(e) => { failures = 1; eprintln!("{uuid}: {e}"); }
                }
            }
            if ctx.json && !args.offline {
                println!("{}", serde_json::json!({"ok": failures == 0, "refreshed": rest.len()}));
            }
            Ok(failures)
        }
        other => Err(format!("unknown lunar-api subcommand: {other}")),
    }
}
