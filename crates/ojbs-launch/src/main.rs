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
//!
//! `options.txt` / `optionsof.txt` are seeded with Lunar's defaults on first run; only missing
//! keys are filled, so user choices are never overwritten. `--apply-lunar-defaults`,
//! `--reset-options`, `--no-options-write` and `--options-mode` control that step.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use ojbs_launch::launch::{
    build_plan, display_refresh_hz, ensure_lunar_defaults, merge_jvm_args, spawn, Account,
    LaunchRequest, LowLatencySettings, OptionsFlags, OptionsMode,
};

#[derive(Debug)]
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
    /// Low-latency overrides; unset fields keep the launcher.json value.
    low_latency: Option<bool>,
    fps_cap: Option<u32>,
    vsync: Option<bool>,
    pre_rendered_frames: Option<u32>,
    exclusive_fullscreen: Option<bool>,
    timer_resolution: Option<bool>,
    gc_preset: Option<bool>,
    raw_input: Option<bool>,
    print_latency_plan: bool,
    /// options.txt/optionsof.txt defaults; default is seed-on-first-run.
    options: OptionsFlags,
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

/// Parse a non-negative integer (`--fps-cap 0` means automatic).
fn non_negative_u32(raw: &str, flag: &str) -> Result<u32, String> {
    raw.trim()
        .parse::<u32>()
        .map_err(|_| format!("{flag} needs a non-negative integer, got '{raw}'"))
}

fn parse_cli() -> Result<Cli, String> {
    parse_args(std::env::args().skip(1))
}

fn parse_args(mut args: impl Iterator<Item = String>) -> Result<Cli, String> {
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
        low_latency: None,
        fps_cap: None,
        vsync: None,
        pre_rendered_frames: None,
        exclusive_fullscreen: None,
        timer_resolution: None,
        gc_preset: None,
        raw_input: None,
        print_latency_plan: false,
        options: OptionsFlags::default(),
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
            "--low-latency" | "--latency" => cli.low_latency = Some(true),
            "--no-low-latency" => cli.low_latency = Some(false),
            "--fps-cap" => {
                cli.fps_cap = Some(non_negative_u32(&value("--fps-cap")?, "--fps-cap")?)
            }
            "--vsync" => cli.vsync = Some(true),
            "--no-vsync" => cli.vsync = Some(false),
            "--prerendered-frames" | "--pre-rendered-frames" => {
                cli.pre_rendered_frames = Some(non_negative_u32(
                    &value("--prerendered-frames")?,
                    "--prerendered-frames",
                )?)
            }
            "--exclusive-fullscreen" => cli.exclusive_fullscreen = Some(true),
            "--no-exclusive-fullscreen" => cli.exclusive_fullscreen = Some(false),
            "--timer-resolution" => cli.timer_resolution = Some(true),
            "--no-timer-resolution" => cli.timer_resolution = Some(false),
            "--gc-preset" => cli.gc_preset = Some(true),
            "--no-gc-preset" => cli.gc_preset = Some(false),
            "--raw-input" => cli.raw_input = Some(true),
            "--no-raw-input" => cli.raw_input = Some(false),
            "--print-latency-plan" => cli.print_latency_plan = true,
            "--apply-lunar-defaults" | "--reset-options" | "--no-options-write" => {
                cli.options.apply_flag(&flag);
            }
            "--options-mode" => {
                let raw = value("--options-mode")?;
                let mode = OptionsMode::parse(&raw).ok_or_else(|| {
                    format!("--options-mode must be seed, fill, reset or off, got '{raw}'")
                })?;
                cli.options.mode = mode;
                cli.options.explicit = true;
            }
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
    // The flag may be the first token, where the parser would otherwise read it as the
    // command; `run` handles it before dispatching on the command.
    if cli.command == "--print-latency-plan" {
        cli.print_latency_plan = true;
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

/// Persisted low-latency profile from our own `launcher.json` (GUI config), if any.
/// Reading only: the CLI never creates or rewrites the GUI config file.
fn persisted_low_latency() -> LowLatencySettings {
    #[cfg(windows)]
    {
        use ojbs_launch::gui::config::{ConfigPaths, GuiConfig};
        let paths = ConfigPaths::discover();
        let cfg = GuiConfig::load(&paths.own, &paths.lunar_settings);
        return LowLatencySettings::from(&cfg.low_latency);
    }
    #[cfg(not(windows))]
    LowLatencySettings::default()
}

/// CLI flags over the persisted profile: an unset flag keeps the stored value.
fn resolve_low_latency(cli: &Cli) -> LowLatencySettings {
    let mut settings = persisted_low_latency();
    if let Some(on) = cli.low_latency {
        settings.enabled = on;
    }
    if let Some(cap) = cli.fps_cap {
        settings.fps_cap = cap;
    }
    if let Some(on) = cli.vsync {
        settings.vsync = on;
    }
    if let Some(frames) = cli.pre_rendered_frames {
        settings.pre_rendered_frames = frames;
    }
    if let Some(on) = cli.exclusive_fullscreen {
        settings.exclusive_fullscreen = on;
    }
    if let Some(on) = cli.timer_resolution {
        settings.timer_resolution = on;
    }
    if let Some(on) = cli.gc_preset {
        settings.gc_preset = on;
    }
    if let Some(on) = cli.raw_input {
        settings.raw_input = on;
    }
    settings
}

fn available_cores() -> u32 {
    std::thread::available_parallelism()
        .map(|n| n.get() as u32)
        .unwrap_or(1)
}

/// `--print-latency-plan`: the resolved profile without launching anything.
fn print_latency_plan(settings: &LowLatencySettings) {
    let refresh = display_refresh_hz();
    println!("refresh     {refresh} Hz");
    println!("mode        {}", if settings.enabled { "on" } else { "off" });
    println!(
        "fps-cap     {}{}",
        settings.resolved_fps_cap(refresh),
        if settings.fps_cap > 0 {
            " (explicit)"
        } else {
            " (auto: refresh - headroom)"
        }
    );
    println!("vsync       {}", ojbs_launch::launch::on_off(settings.vsync));
    println!("prerender   {}", settings.pre_rendered_frames.max(1));
    println!(
        "exclusive   {}",
        ojbs_launch::launch::on_off(settings.exclusive_fullscreen)
    );
    println!(
        "timer-res   {}",
        ojbs_launch::launch::on_off(settings.timer_resolution)
    );
    println!("gc-preset   {}", ojbs_launch::launch::on_off(settings.gc_preset));
    println!("raw-input   {}", ojbs_launch::launch::on_off(settings.raw_input));
    println!("cores       {}", available_cores());
    let args = settings.jvm_args(refresh, available_cores());
    if args.is_empty() {
        println!("jvm-args    (none, low-latency mode is off)");
    } else {
        for arg in args {
            println!("jvm-arg     {arg}");
        }
    }
    println!(
        "game-side   helper must still apply timer resolution, swap interval, raw input and exclusive fullscreen to the game window"
    );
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
       --low-latency, --latency  enable low-latency mode (default: launcher.json setting, off)\n\
       --no-low-latency        disable low-latency mode for this launch\n\
       --fps-cap <n>           frame cap, 0 = auto (refresh - 3; default auto)\n\
       --prerendered-frames <n> driver pre-render guidance (default 1)\n\
       --vsync / --no-vsync    vertical sync (default off)\n\
       --exclusive-fullscreen / --no-exclusive-fullscreen\n\
                               exclusive fullscreen instead of borderless (default off)\n\
       --timer-resolution / --no-timer-resolution\n\
                               1 ms timer resolution in the game process (default on)\n\
       --gc-preset / --no-gc-preset\n\
                               tuned G1 flags for 1.8.9 (default on)\n\
       --raw-input / --no-raw-input\n\
                               raw mouse input for the game window (default on)\n\
       --print-latency-plan    print the resolved low-latency settings and exit\n\
       --apply-lunar-defaults  fill missing options.txt/optionsof.txt keys with Lunar defaults\n\
       --reset-options         rewrite known options keys to defaults (previous file kept as .ojbs-bak)\n\
       --no-options-write      never write options.txt/optionsof.txt\n\
       --options-mode <mode>   seed (default: first run only) | fill | reset | off\n\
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

/// Apply the options flags to the instance directory and print the plan lines.
fn apply_options_step(
    game_dir: &Path,
    flags: OptionsFlags,
    log: &mut dyn FnMut(&str),
) -> Result<(), String> {
    ensure_lunar_defaults(game_dir, flags.mode, log)
        .map(|_| ())
        .map_err(|error| format!("options: {error}"))
}

fn run() -> Result<(), String> {
    let mut cli = parse_cli()?;
    // `ojbs-launch ojbs://play?server=...` is shorthand for `deeplink <url>`.
    if cli.command.starts_with("ojbs://") && cli.positional.is_none() {
        cli.positional = Some(cli.command.clone());
        cli.command = "deeplink".to_string();
    }
    // `ojbs-launch plan|launch --print-latency-plan` (or the flag alone): resolve and stop
    // before any account, file or display work beyond reading the refresh rate.
    if cli.print_latency_plan || cli.command == "--print-latency-plan" {
        let settings = resolve_low_latency(&cli);
        print_latency_plan(&settings);
        return Ok(());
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
    let latency = resolve_low_latency(&cli);
    let refresh = display_refresh_hz();
    // User args are already in the list, so merge skips any low-latency flag they set.
    merge_jvm_args(&mut extra_jvm_args, latency.jvm_args(refresh, available_cores()));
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
    // Options defaults first: the plan lines belong to `plan` output and the
    // files must exist before the game (or a spawn) reads them.
    apply_options_step(&request.game_dir, cli.options, &mut log)?;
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
    println!("latency     {}", latency.summary(refresh));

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

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(argv: &[&str]) -> Result<Cli, String> {
        parse_args(argv.iter().map(|s| s.to_string()))
    }

    #[test]
    fn latency_flags_default_to_unset() {
        let cli = parse(&["plan"]).unwrap();
        assert_eq!(cli.low_latency, None, "default comes from launcher.json");
        assert_eq!(cli.fps_cap, None);
        assert_eq!(cli.vsync, None);
        assert_eq!(cli.pre_rendered_frames, None);
        assert_eq!(cli.exclusive_fullscreen, None);
        assert_eq!(cli.timer_resolution, None);
        assert_eq!(cli.gc_preset, None);
        assert_eq!(cli.raw_input, None);
        assert!(!cli.print_latency_plan);
    }

    #[test]
    fn low_latency_flag_and_alias_turn_the_mode_on() {
        assert_eq!(parse(&["launch", "--low-latency"]).unwrap().low_latency, Some(true));
        assert_eq!(parse(&["launch", "--latency"]).unwrap().low_latency, Some(true));
        assert_eq!(
            parse(&["launch", "--low-latency", "--no-low-latency"])
                .unwrap()
                .low_latency,
            Some(false),
            "the last flag wins"
        );
        assert_eq!(
            parse(&["launch", "--no-low-latency", "--latency"])
                .unwrap()
                .low_latency,
            Some(true)
        );
    }

    #[test]
    fn latency_sub_options_parse() {
        let cli = parse(&[
            "plan",
            "--low-latency",
            "--fps-cap",
            "0",
            "--prerendered-frames",
            "2",
            "--vsync",
            "--exclusive-fullscreen",
            "--no-timer-resolution",
            "--no-gc-preset",
            "--no-raw-input",
        ])
        .unwrap();
        assert_eq!(cli.low_latency, Some(true));
        assert_eq!(cli.fps_cap, Some(0), "0 means automatic");
        assert_eq!(cli.pre_rendered_frames, Some(2));
        assert_eq!(cli.vsync, Some(true));
        assert_eq!(cli.exclusive_fullscreen, Some(true));
        assert_eq!(cli.timer_resolution, Some(false));
        assert_eq!(cli.gc_preset, Some(false));
        assert_eq!(cli.raw_input, Some(false));

        let cli = parse(&[
            "plan",
            "--no-vsync",
            "--no-exclusive-fullscreen",
            "--timer-resolution",
            "--gc-preset",
            "--raw-input",
            "--pre-rendered-frames",
            "3",
        ])
        .unwrap();
        assert_eq!(cli.vsync, Some(false));
        assert_eq!(cli.exclusive_fullscreen, Some(false));
        assert_eq!(cli.timer_resolution, Some(true));
        assert_eq!(cli.gc_preset, Some(true));
        assert_eq!(cli.raw_input, Some(true));
        assert_eq!(cli.pre_rendered_frames, Some(3), "long spelling is an alias");
    }

    #[test]
    fn print_latency_plan_flag_is_accepted_alone_or_after_a_command() {
        assert!(parse(&["--print-latency-plan"]).unwrap().print_latency_plan);
        assert!(parse(&["plan", "--print-latency-plan"]).unwrap().print_latency_plan);
        assert!(parse(&["launch", "--print-latency-plan"]).unwrap().print_latency_plan);
    }

    #[test]
    fn latency_values_are_validated() {
        assert!(parse(&["plan", "--fps-cap"]).unwrap_err().contains("needs a value"));
        assert!(parse(&["plan", "--fps-cap", "-1"])
            .unwrap_err()
            .contains("non-negative integer"));
        assert!(parse(&["plan", "--fps-cap", "fast"])
            .unwrap_err()
            .contains("non-negative integer"));
        assert_eq!(parse(&["plan", "--fps-cap", "144"]).unwrap().fps_cap, Some(144));
    }

    #[test]
    fn resolve_applies_cli_over_the_persisted_profile() {
        let cli = parse(&[
            "launch",
            "--low-latency",
            "--fps-cap",
            "120",
            "--vsync",
        ])
        .unwrap();
        let settings = resolve_low_latency(&cli);
        assert!(settings.enabled);
        assert_eq!(settings.fps_cap, 120);
        assert!(settings.vsync);
        // Untouched fields keep their defaults/persisted values.
        assert_eq!(settings.pre_rendered_frames, 1);
        assert!(settings.timer_resolution);
        assert!(settings.gc_preset);
        assert!(settings.raw_input);
    }

    #[test]
    fn merge_keeps_user_jvm_args_first() {
        let mut args = vec!["-Dojbs.fpsCap=240".to_string()];
        let settings = LowLatencySettings {
            enabled: true,
            ..Default::default()
        };
        merge_jvm_args(&mut args, settings.jvm_args(144, 8));
        assert_eq!(args.iter().filter(|a| a.starts_with("-Dojbs.fpsCap=")).count(), 1);
        assert_eq!(args[0], "-Dojbs.fpsCap=240", "the user value wins");
    }

    fn temp_options_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ojbs-cli-options-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Run the options step and return the lines it logged.
    fn run_options_step(dir: &Path, flags: OptionsFlags) -> Vec<String> {
        let mut lines = Vec::new();
        {
            let mut log = |line: &str| lines.push(line.to_string());
            apply_options_step(dir, flags, &mut log).unwrap();
        }
        lines
    }

    #[test]
    fn options_flags_default_to_seed_and_last_wins() {
        let cli = parse(&["plan"]).unwrap();
        assert_eq!(cli.options.mode, OptionsMode::Seed);
        assert!(!cli.options.explicit);
        let cli = parse(&["plan", "--reset-options", "--no-options-write"]).unwrap();
        assert_eq!(cli.options.mode, OptionsMode::Off);
        assert!(cli.options.explicit);
        let cli = parse(&["launch", "--no-options-write", "--apply-lunar-defaults"]).unwrap();
        assert_eq!(cli.options.mode, OptionsMode::Fill, "the last flag wins");
    }

    #[test]
    fn options_mode_flag_parses_and_validates() {
        let cli = parse(&["plan", "--options-mode", "reset"]).unwrap();
        assert_eq!(cli.options.mode, OptionsMode::Reset);
        assert!(cli.options.explicit);
        let error = parse(&["plan", "--options-mode", "turbo"]).unwrap_err();
        assert!(error.contains("seed, fill, reset or off"), "{error}");
        assert!(parse(&["plan", "--options-mode"])
            .unwrap_err()
            .contains("needs a value"));
    }

    #[test]
    fn options_step_prints_the_plan_and_seeds_once() {
        let dir = temp_options_dir("seed");
        let lines = run_options_step(&dir, OptionsFlags::default());
        assert!(
            lines
                .iter()
                .any(|line| line.contains("options.txt") && line.contains("create")),
            "{lines:?}"
        );
        assert!(
            lines
                .iter()
                .any(|line| line.contains("optionsof.txt") && line.contains("ofRenderRegions=true")),
            "{lines:?}"
        );
        assert!(dir.join("options.txt").is_file());
        assert!(dir.join("optionsof.txt").is_file());

        let lines = run_options_step(&dir, OptionsFlags::default());
        assert!(lines.is_empty(), "second seed prints nothing: {lines:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn no_options_write_leaves_the_directory_alone() {
        let dir = temp_options_dir("off");
        let flags = OptionsFlags::parse(vec!["--no-options-write".to_string()]);
        let lines = run_options_step(&dir, flags);
        assert_eq!(lines, vec!["options     off".to_string()]);
        assert!(
            std::fs::read_dir(&dir).unwrap().next().is_none(),
            "nothing written"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn reset_options_flag_rewrites_a_user_value() {
        let dir = temp_options_dir("reset");
        std::fs::write(dir.join("options.txt"), "renderDistance:16\n").unwrap();
        let cli = parse(&["plan", "--reset-options"]).unwrap();
        let lines = run_options_step(&dir, cli.options);
        let text = std::fs::read_to_string(dir.join("options.txt")).unwrap();
        assert!(text.contains("renderDistance:8"), "{text}");
        assert!(dir.join("options.txt.ojbs-bak").is_file());
        assert!(lines.iter().any(|line| line.contains("reset")), "{lines:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
