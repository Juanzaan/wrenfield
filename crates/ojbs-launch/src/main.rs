//! `ojbs-launch` — Rust launcher for Minecraft 1.8.9.
//!
//! ```text
//! ojbs-launch plan   [flags]   resolve, download missing files, print the command
//! ojbs-launch launch [flags]   resolve and start the game, wait for exit
//! ```
//!
//! Account selection:
//!   --account lunar[:query]     active (or named) entry from Lunar's accounts.json
//!   --account offline:<name>    offline identity (singleplayer/LAN)
//!   --username/--uuid/--access-token   explicit values (take precedence)
//!   no account flags            active Lunar account, falling back to offline "Player"
//!
//! Lunar accounts whose access token is expired (or expires within 5 minutes) are refreshed
//! through the Microsoft/Minecraft refresh-token flow and written back to Lunar's
//! `accounts.json`; pass `--no-refresh` to skip that and launch with the stored token.
//!
//! Launch defaults come from Lunar's `settings/launcher.json`: `allocatedMemory` becomes the
//! `-Xmx` value and `gameDirectory` the working directory when `--xmx` / `--game-dir` are not
//! given. `--width`, `--height` and `--fullscreen` are forwarded to the game.

use std::path::PathBuf;
use std::process::ExitCode;

use ojbs_launch::launch::{build_plan, spawn, Account, LaunchRequest};

struct Cli {
    command: String,
    version_id: String,
    mc_root: PathBuf,
    game_dir: Option<PathBuf>,
    assets_dir: Option<PathBuf>,
    java: Option<PathBuf>,
    xmx: Option<String>,
    width: Option<u32>,
    height: Option<u32>,
    fullscreen: bool,
    account_spec: Option<String>,
    username: Option<String>,
    uuid: Option<String>,
    access_token: Option<String>,
    user_type: String,
    agent: Option<PathBuf>,
    agent_options: Option<String>,
    auto_download_java: bool,
    refresh_tokens: bool,
    extra_jvm_args: Vec<String>,
}

fn default_mc_root() -> Result<PathBuf, String> {
    match std::env::var("APPDATA") {
        Ok(appdata) if !appdata.is_empty() => Ok(PathBuf::from(appdata).join(".minecraft")),
        _ => Err("APPDATA is not set; pass --mc-root <dir>".to_string()),
    }
}

/// Parse a window dimension; zero is rejected so the game keeps its persisted size.
fn positive_u32(raw: &str, flag: &str) -> Result<u32, String> {
    let value = raw
        .trim()
        .parse::<u32>()
        .map_err(|_| format!("{flag} needs a positive integer, got '{raw}'"))?;
    if value == 0 {
        return Err(format!("{flag} needs a positive integer, got '0'"));
    }
    Ok(value)
}

fn parse_cli() -> Result<Cli, String> {
    let mut args = std::env::args().skip(1);
    let command = args.next().unwrap_or_else(|| "help".to_string());
    let mut cli = Cli {
        command: command.clone(),
        version_id: "1.8.9".to_string(),
        mc_root: default_mc_root().unwrap_or_else(|_| PathBuf::from(".minecraft")),
        game_dir: None,
        assets_dir: None,
        java: None,
        xmx: None,
        width: None,
        height: None,
        fullscreen: false,
        account_spec: None,
        username: None,
        uuid: None,
        access_token: None,
        user_type: "legacy".to_string(),
        agent: None,
        agent_options: None,
        auto_download_java: true,
        refresh_tokens: true,
        extra_jvm_args: Vec::new(),
    };

    while let Some(flag) = args.next() {
        let mut value = |name: &str| -> Result<String, String> {
            args.next()
                .ok_or_else(|| format!("{name} needs a value"))
        };
        match flag.as_str() {
            "--version" => cli.version_id = value("--version")?,
            "--mc-root" => cli.mc_root = PathBuf::from(value("--mc-root")?),
            "--game-dir" => cli.game_dir = Some(PathBuf::from(value("--game-dir")?)),
            "--assets-dir" => cli.assets_dir = Some(PathBuf::from(value("--assets-dir")?)),
            "--java" => cli.java = Some(PathBuf::from(value("--java")?)),
            "--xmx" => cli.xmx = Some(value("--xmx")?),
            "--width" => cli.width = Some(positive_u32(&value("--width")?, "--width")?),
            "--height" => cli.height = Some(positive_u32(&value("--height")?, "--height")?),
            "--fullscreen" => cli.fullscreen = true,
            "--account" => cli.account_spec = Some(value("--account")?),
            "--username" => cli.username = Some(value("--username")?),
            "--uuid" => cli.uuid = Some(value("--uuid")?),
            "--access-token" => cli.access_token = Some(value("--access-token")?),
            "--user-type" => cli.user_type = value("--user-type")?,
            "--agent" => cli.agent = Some(PathBuf::from(value("--agent")?)),
            "--agent-options" => cli.agent_options = Some(value("--agent-options")?),
            "--no-java-download" => cli.auto_download_java = false,
            "--no-refresh" => cli.refresh_tokens = false,
            "--jvm-arg" => cli.extra_jvm_args.push(value("--jvm-arg")?),
            "-h" | "--help" | "help" => {
                cli.command = "help".to_string();
                break;
            }
            other => return Err(format!("unknown argument: {other}")),
        }
    }
    Ok(cli)
}

fn lunar_account(query: Option<&str>, refresh_tokens: bool) -> Result<Account, String> {
    use ojbs_accounts::lunar::{accounts_path, default_lunar_dir, LunarStore};
    use ojbs_launch::refresh::{self, RefreshAction, REFRESH_MARGIN_SECS};
    let path = accounts_path(&default_lunar_dir());
    let mut store = LunarStore::load(path).map_err(|e| format!("Lunar accounts: {e}"))?;
    let account = match query {
        Some(q) if !q.trim().is_empty() => store.resolve(q).map_err(|e| e.to_string())?,
        _ => {
            let active = store
                .active_local_id()
                .ok_or_else(|| "Lunar accounts.json has no active account".to_string())?;
            store
                .accounts()
                .into_iter()
                .find(|a| a.local_id.eq_ignore_ascii_case(&active))
                .ok_or_else(|| format!("active Lunar account {active} not found"))?
        }
    };
    if !refresh_tokens {
        return Ok(Account::from_lunar(&account));
    }
    let now = ojbs_accounts::jwt::now_unix();
    let action = refresh::evaluate(
        &account,
        now,
        REFRESH_MARGIN_SECS,
        &mut |refresh_token| {
            ojbs_accounts::auth::profile_from_refresh_token(refresh_token)
                .map_err(|e| e.to_string())
        },
    );
    match action {
        RefreshAction::Unchanged => Ok(Account::from_lunar(&account)),
        RefreshAction::Refreshed(profile) => match refresh::apply_profile(&mut store, &account, &profile) {
            Ok(updated) => {
                if let Err(e) = store.save() {
                    eprintln!("[ojbs-launch] warning: refreshed token not saved to accounts.json: {e}");
                }
                eprintln!("[ojbs-launch] refreshed access token for {}", updated.display_name());
                Ok(Account::from_lunar(&updated))
            }
            Err(e) => {
                eprintln!(
                    "[ojbs-launch] warning: refreshed token not written to accounts.json ({e}); using it for this launch"
                );
                Ok(Account::from_profile(&profile))
            }
        },
        RefreshAction::FailedStillValid(msg) => {
            eprintln!("[ojbs-launch] warning: token refresh failed ({msg}); using the current token until it expires");
            Ok(Account::from_lunar(&account))
        }
        RefreshAction::FailedExpired(msg) => Err(format!(
            "Lunar account token expired and refresh failed: {msg}"
        )),
    }
}

fn resolve_account(cli: &Cli) -> Result<Account, String> {
    // Explicit credentials win over any account spec.
    if cli.username.is_some() || cli.uuid.is_some() || cli.access_token.is_some() {
        let username = cli
            .username
            .clone()
            .ok_or_else(|| "--username is required with explicit credentials".to_string())?;
        let uuid = cli
            .uuid
            .clone()
            .unwrap_or_else(|| "00000000000000000000000000000000".to_string());
        let access_token = cli.access_token.clone().unwrap_or_else(|| "0".to_string());
        return Ok(Account {
            username,
            uuid,
            access_token,
            user_type: cli.user_type.clone(),
            user_properties: "{}".to_string(),
        });
    }

    let spec = cli.account_spec.as_deref();
    match spec {
        Some(s) if s == "lunar" => lunar_account(None, cli.refresh_tokens),
        Some(s) if s.starts_with("lunar:") => {
            lunar_account(Some(&s["lunar:".len()..]), cli.refresh_tokens)
        }
        Some(s) if s.starts_with("offline:") => {
            let name = &s["offline:".len()..];
            if name.is_empty() || name.len() > 16 {
                return Err("offline username must be 1-16 characters".to_string());
            }
            Ok(Account::offline(name))
        }
        Some(other) => Err(format!(
            "unknown --account spec '{other}' (use lunar, lunar:<name>, offline:<name>)"
        )),
        None => match lunar_account(None, cli.refresh_tokens) {
            Ok(account) => Ok(account),
            Err(_) => Ok(Account::offline("Player")),
        },
    }
}

fn usage() -> &'static str {
    "ojbs-launch — Rust launcher for Minecraft 1.8.9\n\
     \n\
     USAGE:\n\
       ojbs-launch plan   [flags]\n\
       ojbs-launch launch [flags]\n\
     \n\
     FLAGS:\n\
       --version <id>          version id (default 1.8.9)\n\
       --mc-root <dir>         .minecraft root (default %APPDATA%\\.minecraft)\n\
       --game-dir <dir>        working directory / --gameDir (default: Lunar launcher.json\n\
                               gameDirectory, else mc-root)\n\
       --assets-dir <dir>      asset root (default <mc-root>\\assets)\n\
       --java <exe>            Java executable (default: bundled Java 8, system Java 8, or\n\
                               a Mojang jre-legacy install)\n\
       --xmx <size>            max heap (default: Lunar launcher.json allocatedMemory, else 2G)\n\
       --width <px>            initial window width (default: game options)\n\
       --height <px>           initial window height (default: game options)\n\
       --fullscreen            start the game fullscreen\n\
       --account <spec>        lunar | lunar:<name> | offline:<name>\n\
       --username <name>       explicit account name\n\
       --uuid <32hex>          explicit profile UUID\n\
       --access-token <tok>    explicit Minecraft access token\n\
       --user-type <type>      legacy (default) or mojang\n\
       --agent <dll>           native agent passed as -agentpath:\n\
       --agent-options <opts>  options appended to -agentpath:<dll>=<opts>\n\
       --no-java-download      do not auto-install Mojang jre-legacy when Java 8 is missing\n\
       --no-refresh            skip the Lunar access-token refresh check before launch\n\
       --jvm-arg <arg>         extra JVM argument (repeatable)\n"
}

fn run() -> Result<(), String> {
    let cli = parse_cli()?;
    if cli.command == "help" || cli.command == "-h" || cli.command == "--help" {
        print!("{}", usage());
        return Ok(());
    }
    if cli.command != "plan" && cli.command != "launch" {
        return Err(format!(
            "unknown command '{}'\n\n{}",
            cli.command,
            usage()
        ));
    }

    let account = resolve_account(&cli)?;
    let lunar = ojbs_launch::profile::load(ojbs_launch::profile::launcher_settings_path(
        &ojbs_launch::profile::default_lunar_dir(),
    ));
    let xmx = cli
        .xmx
        .clone()
        .or_else(|| lunar.xmx())
        .unwrap_or_else(|| "2G".to_string());
    let default_root = default_mc_root().ok();
    let game_dir = cli
        .game_dir
        .clone()
        .or_else(|| {
            // Adopt Lunar's game directory only while --mc-root is still the default.
            if default_root.as_deref() == Some(cli.mc_root.as_path()) {
                lunar.game_directory.clone()
            } else {
                None
            }
        })
        .unwrap_or_else(|| cli.mc_root.clone());
    let request = LaunchRequest {
        version_id: cli.version_id.clone(),
        mc_root: cli.mc_root.clone(),
        game_dir,
        assets_dir: cli.assets_dir.clone(),
        java: cli.java.clone(),
        account,
        xmx: xmx.clone(),
        extra_jvm_args: cli.extra_jvm_args.clone(),
        agent_path: cli.agent.clone(),
        agent_options: cli.agent_options.clone(),
        auto_download_java: cli.auto_download_java,
        width: cli.width,
        height: cli.height,
        fullscreen: cli.fullscreen,
    };

    let mut log = |line: &str| println!("{line}");
    let plan = build_plan(&request, &mut log).map_err(|e| e.to_string())?;

    println!("java        {}", plan.java.display());
    println!("client      {}", plan.client_jar.display());
    println!("classpath   {} jars ({} resolved libraries, {} downloaded)", plan.classpath.len(), plan.libraries_resolved, plan.libraries_downloaded);
    println!("natives     {} files in {}", plan.natives_files, plan.natives_dir.display());
    println!(
        "assets      {} objects, {} downloaded ({} bytes) at {}",
        plan.assets_report.total,
        plan.assets_report.downloaded,
        plan.assets_report.bytes_downloaded,
        plan.assets_dir.display()
    );
    println!("main        {}", plan.main_class);
    println!("cwd         {}", plan.cwd.display());
    if cli.xmx.is_none() {
        match lunar.allocated_memory_mb {
            Some(mb) => println!("heap        {xmx} (Lunar launcher.json allocatedMemory = {mb} MB)"),
            None => println!("heap        {xmx} (default)"),
        }
    }
    if let Some(w) = cli.width {
        println!(
            "window      {w}x{} {}",
            cli.height.map(|h| h.to_string()).unwrap_or_else(|| "auto".to_string()),
            if cli.fullscreen { "(fullscreen)" } else { "" }
        );
    } else if cli.fullscreen {
        println!("window      fullscreen");
    }

    if cli.command == "plan" {
        println!("command     {} {}", plan.java.display(), plan.args.join(" "));
        return Ok(());
    }

    let mut child = spawn(&plan).map_err(|e| format!("spawn: {e}"))?;
    println!("started     pid {}", child.id());
    let status = child.wait().map_err(|e| format!("wait: {e}"))?;
    println!("exit        {status}");
    if !status.success() {
        return Err(format!("game exited with {status}"));
    }
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("ojbs-launch: {message}");
            ExitCode::FAILURE
        }
    }
}
