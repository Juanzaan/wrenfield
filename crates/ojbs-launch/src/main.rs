//! `ojbs-launch` — Rust launcher for Minecraft 1.8.9.
//!
//! ```text
//! ojbs-launch plan   [flags]   resolve, download missing files, print the command
//! ojbs-launch launch [flags]   resolve and start the game, wait for exit
//! ojbs-launch install --dir <path>          lay out/reinstall the launcher tree
//! ojbs-launch update (--check <manifest.json> | --check-url <https url>) [--apply <source-dir>]
//! ojbs-launch deeplink <ojbs://...>         parse and print the launch intent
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
    /// `--lunar-menu` (true) / `--no-lunar-menu` (false); None = on when the jars exist.
    lunar_menu: Option<bool>,
    extra_jvm_args: Vec<String>,
    server: Option<String>,
    port: Option<u16>,
    dir: Option<PathBuf>,
    from: Option<PathBuf>,
    check: Option<PathBuf>,
    check_url: Option<String>,
    apply: Option<PathBuf>,
    json: bool,
    positional: Option<String>,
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
        lunar_menu: None,
        extra_jvm_args: Vec::new(),
        server: None,
        port: None,
        dir: None,
        from: None,
        check: None,
        check_url: None,
        apply: None,
        json: false,
        positional: None,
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
            "--lunar-menu" => cli.lunar_menu = Some(true),
            "--no-lunar-menu" => cli.lunar_menu = Some(false),
            "--jvm-arg" => cli.extra_jvm_args.push(value("--jvm-arg")?),
            "--server" => cli.server = Some(value("--server")?),
            "--port" => {
                let raw = value("--port")?;
                let port = positive_u32(&raw, "--port")?;
                if port > u16::MAX as u32 {
                    return Err(format!("--port must be 1-65535, got {port}"));
                }
                cli.port = Some(port as u16);
            }
            "--dir" => cli.dir = Some(PathBuf::from(value("--dir")?)),
            "--from" => cli.from = Some(PathBuf::from(value("--from")?)),
            "--check" => cli.check = Some(PathBuf::from(value("--check")?)),
            "--check-url" => cli.check_url = Some(value("--check-url")?),
            "--apply" => cli.apply = Some(PathBuf::from(value("--apply")?)),
            "--json" => cli.json = true,
            "-h" | "--help" | "help" => {
                cli.command = "help".to_string();
                break;
            }
            other if !other.starts_with('-') && cli.command == "deeplink" => {
                if cli.positional.is_some() {
                    return Err(format!("unexpected extra argument: {other}"));
                }
                cli.positional = Some(other.to_string());
            }
            other => return Err(format!("unknown argument: {other}")),
        }
    }
    Ok(cli)
}

fn lunar_account(query: Option<&str>, refresh_tokens: bool) -> Result<Account, String> {
    use ojbs_accounts::lunar::{accounts_path, default_lunar_dir};
    // Shared with the GUI worker (`accounts_flow`): identical lookup, refresh and warnings.
    let path = accounts_path(&default_lunar_dir());
    ojbs_launch::accounts_flow::lunar_account_at(&path, query, refresh_tokens, &mut |line| {
        eprintln!("[ojbs-launch] {line}");
    })
    .map_err(|e| e.to_string())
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
       ojbs-launch install --dir <path> [--from <payload-root>] [--json]\n\
       ojbs-launch update (--check <manifest.json> | --check-url <https url>) [--apply <source-dir>] [--dir <path>] [--json]\n\
       ojbs-launch deeplink <ojbs://...> [--dir <path>] [--json]\n\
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
       --server <host>         quickplay: join this server after the game starts\n\
       --port <n>              quickplay port (1-65535; requires --server)\n\
       --account <spec>        lunar | lunar:<name> | offline:<name>\n\
       --username <name>       explicit account name\n\
       --uuid <32hex>          explicit profile UUID\n\
       --access-token <tok>    explicit Minecraft access token\n\
       --user-type <type>      legacy (default) or mojang\n\
       --agent <dll>           native agent passed as -agentpath:\n\
       --agent-options <opts>  options appended to -agentpath:<dll>=<opts>\n\
       --no-java-download      do not auto-install Mojang jre-legacy when Java 8 is missing\n\
       --no-refresh            skip the Lunar access-token refresh check before launch\n\
       --lunar-menu            add the Lunar mod-menu jars to the classpath (Java 17+)\n\
       --no-lunar-menu         never add the Lunar mod-menu jars (use the ojbs menu)\n\
       --jvm-arg <arg>         extra JVM argument (repeatable)\n\
       --dir <path>            install root for install/update/deeplink (default %APPDATA%\\ojbs)\n\
       --from <dir>            payload root for install (default: the ojbs-launch exe folder)\n\
       --check <manifest.json> update manifest to compare against\n\
       --check-url <https url> fetch the update manifest over HTTPS instead of --check\n\
       --apply <source-dir>    copy verified update files from this staged directory\n\
       --json                  machine-readable JSON output for install/update/deeplink\n"
}

fn install_root(cli: &Cli) -> PathBuf {
    cli.dir.clone().unwrap_or_else(ojbs_launch::packaging::default_root)
}

fn print_json(value: &serde_json::Value) -> Result<(), String> {
    let text = serde_json::to_string_pretty(value).map_err(|e| format!("json: {e}"))?;
    println!("{text}");
    Ok(())
}

fn cmd_install(cli: &Cli) -> Result<(), String> {
    use ojbs_launch::packaging;

    let root = install_root(cli);
    let layout = packaging::InstallLayout::new(&root);
    let present: Vec<String> = layout
        .files()
        .into_iter()
        .filter(|relative| root.join(relative).is_file())
        .map(|relative| relative.to_string_lossy().replace('\\', "/"))
        .collect();
    let present_refs: Vec<&str> = present.iter().map(String::as_str).collect();
    let actions = packaging::plan_install(&root, &present_refs);
    let payload = cli.from.clone().or_else(|| {
        std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(std::path::Path::to_path_buf))
    });
    let report = packaging::apply_install(&actions, payload.as_deref())
        .map_err(|e| format!("install: {e}"))?;
    let missing = packaging::verify_install(&root);

    if cli.json {
        return print_json(&serde_json::json!({
            "installDir": root.display().to_string(),
            "version": packaging::product_version(),
            "payloadRoot": payload.as_ref().map(|p| p.display().to_string()),
            "actions": actions.len(),
            "createdDirs": report.created_dirs,
            "copied": report.copied.iter().map(|p| p.display().to_string()).collect::<Vec<_>>(),
            "written": report.written.iter().map(|p| p.display().to_string()).collect::<Vec<_>>(),
            "skipped": report.skipped.iter().map(|p| p.display().to_string()).collect::<Vec<_>>(),
            "markerWritten": report.marker_written,
            "missing": missing,
        }));
    }

    println!("install     {}", root.display());
    println!("version     {}", packaging::product_version());
    if let Some(payload) = &payload {
        println!("payload     {}", payload.display());
    }
    println!("actions     {}", actions.len());
    println!("result      {}", report.summary());
    println!(
        "marker      {}",
        if report.marker_written { "written" } else { "not written" }
    );
    if !missing.is_empty() {
        println!("missing     {} file(s)", missing.len());
        for entry in &missing {
            println!("  {entry}");
        }
    }
    Ok(())
}

fn cmd_update(cli: &Cli) -> Result<(), String> {
    use ojbs_launch::packaging::{self, InstallationMarker};
    use ojbs_launch::updater;

    if cli.check.is_some() && cli.check_url.is_some() {
        return Err("--check and --check-url are mutually exclusive".to_string());
    }
    let (manifest, manifest_label) = match (&cli.check, &cli.check_url) {
        (Some(path), None) => (
            updater::UpdateManifest::load(path).map_err(|e| format!("manifest: {e}"))?,
            path.display().to_string(),
        ),
        (None, Some(url)) => (
            updater::fetch_manifest(url, updater::DEFAULT_MANIFEST_TIMEOUT)
                .map_err(|e| format!("manifest: {e}"))?,
            url.clone(),
        ),
        _ => {
            return Err(
                "update needs --check <manifest.json> or --check-url <https url>".to_string(),
            )
        }
    };
    let root = install_root(cli);
    let marker_path = root.join(packaging::MARKER_FILE);
    let marker = InstallationMarker::load(&marker_path)
        .map_err(|e| format!("marker: {e}"))?
        .unwrap_or_else(InstallationMarker::empty);
    let plan = updater::plan_update(&marker, &manifest, &root);

    let mut applied = None;
    if let Some(source) = &cli.apply {
        if plan.blocked_by_min {
            return Err(format!(
                "installed {} is below min_version {}; run the installer",
                marker.version, manifest.min_version
            ));
        }
        if !plan.up_to_date {
            let report = updater::apply_update(&plan, source, &root)
                .map_err(|e| format!("update: {e}"))?;
            let layout = if marker.layout.is_empty() {
                packaging::InstallLayout::new(&root).manifest()
            } else {
                marker.layout.clone()
            };
            InstallationMarker::now(&manifest.version, layout)
                .save(&marker_path)
                .map_err(|e| format!("marker: {e}"))?;
            applied = Some(report);
        }
    }

    if cli.json {
        return print_json(&serde_json::json!({
            "manifest": manifest_label,
            "installDir": root.display().to_string(),
            "installedVersion": marker.version,
            "version": manifest.version,
            "minVersion": manifest.min_version,
            "upToDate": plan.up_to_date,
            "blockedByMin": plan.blocked_by_min,
            "downloads": plan.downloads.iter().map(|file| serde_json::json!({
                "path": file.path,
                "sha256": file.sha256,
                "size": file.size,
            })).collect::<Vec<_>>(),
            "applied": applied.map(|report| serde_json::json!({
                "files": report.applied,
                "bytes": report.bytes,
            })),
        }));
    }

    println!("manifest    {manifest_label}");
    println!("installed   {}", marker.version);
    println!("version     {}", manifest.version);
    println!("min-version {}", manifest.min_version);
    println!("up-to-date  {}", if plan.up_to_date { "yes" } else { "no" });
    println!(
        "blocked     {}",
        if plan.blocked_by_min { "yes (below min_version)" } else { "no" }
    );
    println!(
        "downloads   {} file(s), {} bytes",
        plan.downloads.len(),
        plan.total_bytes()
    );
    for file in &plan.downloads {
        println!("  {:<40} {:>10} B  {}", file.path, file.size, file.sha256);
    }
    if let Some(report) = applied {
        println!(
            "applied     {} file(s), {} bytes",
            report.applied.len(),
            report.bytes
        );
    }
    Ok(())
}

fn cmd_deeplink(cli: &Cli) -> Result<(), String> {
    use ojbs_launch::deeplink::{self, DeepLink};
    use ojbs_launch::packaging::LauncherPaths;

    let raw = cli.positional.as_deref().ok_or_else(|| {
        "deeplink needs a URL, e.g. ojbs://play?server=mc.example.net:25565".to_string()
    })?;
    let link = deeplink::parse(raw).map_err(|e| e.to_string())?;
    let paths = LauncherPaths::at(install_root(cli));
    let intent = deeplink::dispatch(&link, &paths).map_err(|e| e.to_string())?;

    if cli.json {
        let mut value = serde_json::json!({
            "action": link.action(),
            "program": intent.program.display().to_string(),
            "args": intent.args.clone(),
            "commandLine": intent.command_line(),
        });
        match &link {
            DeepLink::Play { server } => {
                value["server"] = serde_json::json!(server.host);
                value["port"] = serde_json::json!(server.port);
            }
            DeepLink::Launch { profile } => {
                value["profile"] = serde_json::json!(profile);
            }
        }
        return print_json(&value);
    }

    println!("action      {}", link.action());
    match &link {
        DeepLink::Play { server } => println!("server      {}", server.label()),
        DeepLink::Launch { profile } => println!("profile     {profile}"),
    }
    println!("program     {}", intent.program.display());
    println!("argv        {}", intent.command_line());
    Ok(())
}

fn run() -> Result<(), String> {
    let mut cli = parse_cli()?;
    // `ojbs-launch ojbs://play?server=...` is shorthand for `deeplink <url>`.
    if cli.command.starts_with("ojbs://") && cli.positional.is_none() {
        cli.positional = Some(cli.command.clone());
        cli.command = "deeplink".to_string();
    }
    match cli.command.as_str() {
        "help" | "-h" | "--help" => {
            print!("{}", usage());
            return Ok(());
        }
        "install" => return cmd_install(&cli),
        "update" => return cmd_update(&cli),
        "deeplink" => return cmd_deeplink(&cli),
        "plan" | "launch" => {}
        other => {
            return Err(format!("unknown command '{other}'\n\n{}", usage()));
        }
    }
    if cli.port.is_some() && cli.server.is_none() {
        return Err("--port requires --server".to_string());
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
    // The Lunar menu switch travels as a JVM property so LaunchRequest stays unchanged for
    // the GUI worker; build_plan reads it back to include or skip the Lunar jars.
    let mut extra_jvm_args = cli.extra_jvm_args.clone();
    if let Some(on) = cli.lunar_menu {
        extra_jvm_args.push(format!(
            "-D{}={}",
            ojbs_launch::launch::LUNAR_MENU_PROPERTY,
            if on { "on" } else { "off" }
        ));
    }
    let request = LaunchRequest {
        version_id: cli.version_id.clone(),
        mc_root: cli.mc_root.clone(),
        game_dir,
        assets_dir: cli.assets_dir.clone(),
        java: cli.java.clone(),
        account,
        xmx: xmx.clone(),
        extra_jvm_args,
        agent_path: cli.agent.clone(),
        agent_options: cli.agent_options.clone(),
        auto_download_java: cli.auto_download_java,
        width: cli.width,
        height: cli.height,
        fullscreen: cli.fullscreen,
    };

    let mut log = |line: &str| println!("{line}");
    let mut plan = build_plan(&request, &mut log).map_err(|e| e.to_string())?;
    // Quickplay args go after the manifest args, same shape the GUI's Servers tab uses.
    if let Some(server) = &cli.server {
        plan.args.push("--server".to_string());
        plan.args.push(server.clone());
        if let Some(port) = cli.port {
            plan.args.push("--port".to_string());
            plan.args.push(port.to_string());
        }
    }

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
