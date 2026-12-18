//! Assemble and spawn the Minecraft 1.8.9 JVM command.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

use crate::version::{self, VersionJson};
use crate::{assets, download, jre, natives, Error, Result};

/// Credentials and identity passed to the game on the command line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub username: String,
    /// 32 hex chars, no dashes.
    pub uuid: String,
    pub access_token: String,
    pub user_type: String,
    pub user_properties: String,
}

impl Account {
    pub fn offline(username: &str) -> Self {
        Self {
            username: username.to_string(),
            uuid: "00000000000000000000000000000000".to_string(),
            access_token: "0".to_string(),
            user_type: "legacy".to_string(),
            user_properties: "{}".to_string(),
        }
    }

    /// Build from a Lunar `accounts.json` entry (same token the official client uses).
    pub fn from_lunar(account: &ojbs_accounts::lunar::LunarAccount) -> Self {
        Self {
            username: account.profile_name.clone(),
            uuid: ojbs_accounts::lunar::normalize_uuid(&account.profile_id),
            access_token: account.access_token.clone(),
            user_type: "legacy".to_string(),
            user_properties: "{}".to_string(),
        }
    }

    /// Build from a refreshed Microsoft/Minecraft profile (fallback when a Lunar store entry
    /// cannot be updated in place).
    pub fn from_profile(profile: &ojbs_accounts::auth::MinecraftProfile) -> Self {
        Self {
            username: profile.name.clone(),
            uuid: ojbs_accounts::lunar::normalize_uuid(&profile.uuid),
            access_token: profile.access_token.clone(),
            user_type: "legacy".to_string(),
            user_properties: "{}".to_string(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct LaunchRequest {
    /// Version id also used as directory and jar name (1.8.9).
    pub version_id: String,
    /// `.minecraft` root: libraries/, versions/, assets/, runtime/.
    pub mc_root: PathBuf,
    /// Working directory and `--gameDir`.
    pub game_dir: PathBuf,
    /// Override asset root (defaults to `<mc_root>/assets`). Read-only when complete.
    pub assets_dir: Option<PathBuf>,
    /// Explicit Java executable; otherwise discovered by `jre::find_java`.
    pub java: Option<PathBuf>,
    pub account: Account,
    pub xmx: String,
    pub extra_jvm_args: Vec<String>,
    /// Native JVMTI/JNI agent DLL, passed as `-agentpath:<path>`.
    pub agent_path: Option<PathBuf>,
    /// Options appended after `=` in `-agentpath:<path>=<options>`.
    pub agent_options: Option<String>,
    /// Download Mojang's `jre-legacy` runtime when no Java is found (default true).
    pub auto_download_java: bool,
    /// Initial window width/height; 1.8.9 `Main` accepts `--width`/`--height`.
    pub width: Option<u32>,
    pub height: Option<u32>,
    /// Start the game fullscreen (`--fullscreen`).
    pub fullscreen: bool,
}

#[derive(Debug, Clone)]
pub struct LaunchPlan {
    pub java: PathBuf,
    pub args: Vec<String>,
    pub cwd: PathBuf,
    pub main_class: String,
    pub client_jar: PathBuf,
    pub natives_dir: PathBuf,
    pub classpath: Vec<PathBuf>,
    pub natives_files: usize,
    pub libraries_resolved: usize,
    pub libraries_downloaded: usize,
    pub assets_report: assets::AssetReport,
    pub assets_dir: PathBuf,
}

/// Substitute `${name}` placeholders in one argument token.
pub fn substitute_placeholders(token: &str, vars: &[(&str, &str)]) -> String {
    let mut out = token.to_string();
    for (key, value) in vars {
        out = out.replace(&format!("${{{key}}}"), value);
    }
    out
}

/// Expand the flat `minecraftArguments` template with launch values.
pub fn game_arguments(
    version: &VersionJson,
    account: &Account,
    game_dir: &Path,
    assets_dir: &Path,
    assets_index_id: &str,
) -> Result<Vec<String>> {
    let template = version.minecraft_arguments.as_deref().ok_or_else(|| {
        Error::Missing(format!(
            "version {} has no minecraftArguments (only 1.8.9-era manifests are supported)",
            version.id
        ))
    })?;
    let game_dir_s = game_dir.to_string_lossy();
    let assets_dir_s = assets_dir.to_string_lossy();
    let vars: Vec<(&str, &str)> = vec![
        ("auth_player_name", account.username.as_str()),
        ("auth_uuid", account.uuid.as_str()),
        ("auth_access_token", account.access_token.as_str()),
        ("auth_session", account.access_token.as_str()),
        ("user_properties", account.user_properties.as_str()),
        ("user_type", account.user_type.as_str()),
        ("version_name", version.id.as_str()),
        ("version_type", "release"),
        ("game_directory", game_dir_s.as_ref()),
        ("assets_root", assets_dir_s.as_ref()),
        ("assets_index_name", assets_index_id),
    ];
    let mut args = Vec::new();
    for token in version::template_tokens(template) {
        let value = substitute_placeholders(&token, &vars);
        if value.contains("${") {
            return Err(Error::Missing(format!(
                "unresolved placeholder in launch argument: {value}"
            )));
        }
        args.push(value);
    }
    Ok(args)
}

/// `--width` / `--height` / `--fullscreen` appended to the manifest's game arguments.
/// Zero sizes are ignored; 1.8.9 `Main` falls back to the persisted options when absent.
pub fn display_args(width: Option<u32>, height: Option<u32>, fullscreen: bool) -> Vec<String> {
    let mut args = Vec::new();
    if let Some(w) = width.filter(|w| *w > 0) {
        args.push("--width".to_string());
        args.push(w.to_string());
    }
    if let Some(h) = height.filter(|h| *h > 0) {
        args.push("--height".to_string());
        args.push(h.to_string());
    }
    if fullscreen {
        args.push("--fullscreen".to_string());
    }
    args
}

/// Resolve everything, ensure files are present, and produce the exact command to run.
/// `log` receives progress lines (asset counts, extraction totals).
pub fn build_plan(req: &LaunchRequest, log: &mut dyn FnMut(&str)) -> Result<LaunchPlan> {
    let version_dir = req.mc_root.join("versions").join(&req.version_id);
    let version_json = version_dir.join(format!("{}.json", req.version_id));
    if !version_json.is_file() {
        return Err(Error::Missing(format!(
            "version manifest not found: {}",
            version_json.display()
        )));
    }
    let version = VersionJson::load(&version_json)?;

    // Client jar.
    let client_jar = version_dir.join(format!("{}.jar", version.id));
    if let Some(client) = &version.downloads.client {
        if let Some(url) = &client.url {
            download::ensure_file(
                &client_jar,
                url,
                client.sha1.as_deref(),
                client.size,
                true,
            )?;
        }
    }
    if !client_jar.is_file() {
        return Err(Error::Missing(format!(
            "client jar not found and could not be downloaded: {}",
            client_jar.display()
        )));
    }

    // Libraries: artifacts onto the classpath, native classifiers extracted.
    let libraries_dir = req.mc_root.join("libraries");
    let resolved = version::resolve_libraries(
        &version,
        &libraries_dir,
        version::os_name(),
        version::arch_bits(),
    );
    // The client jar leads the classpath; libraries follow.
    let mut classpath: Vec<PathBuf> = vec![client_jar.clone()];
    let mut seen: HashSet<PathBuf> = HashSet::new();
    seen.insert(client_jar.clone());
    let mut natives_jars: Vec<(PathBuf, Vec<String>)> = Vec::new();
    let mut libraries_downloaded = 0usize;

    for lib in &resolved {
        if let Some(artifact) = &lib.artifact {
            if download::ensure_file(
                &artifact.path,
                &artifact.url,
                artifact.sha1.as_deref(),
                artifact.size,
                true,
            )? {
                libraries_downloaded += 1;
            }
            if seen.insert(artifact.path.clone()) {
                classpath.push(artifact.path.clone());
            }
        }
        if let Some(native) = &lib.natives_jar {
            if download::ensure_file(
                &native.path,
                &native.url,
                native.sha1.as_deref(),
                native.size,
                true,
            )? {
                libraries_downloaded += 1;
            }
            natives_jars.push((native.path.clone(), lib.excludes.clone()));
        }
    }
    if classpath.is_empty() {
        return Err(Error::Missing(format!(
            "no libraries resolved from {}",
            version_json.display()
        )));
    }

    let natives_dir = version_dir.join("natives");
    let mut natives_files = 0usize;
    for (jar, excludes) in &natives_jars {
        natives_files += natives::extract_jar(jar, &natives_dir, excludes)?;
    }
    log(&format!(
        "libraries: {} resolved, {} classpath jars, {} downloaded",
        resolved.len(),
        classpath.len(),
        libraries_downloaded
    ));
    log(&format!(
        "natives: {} jars -> {} files in {}",
        natives_jars.len(),
        natives_files,
        natives_dir.display()
    ));

    // Log4j configuration referenced by the manifest.
    let mut jvm_args: Vec<String> = vec![format!("-Xmx{}", req.xmx)];
    if let Some(client) = version.logging.as_ref().and_then(|l| l.client.as_ref()) {
        if let (Some(arg), Some(file)) = (&client.argument, &client.file) {
            if let (Some(url), Some(id)) = (&file.url, &file.id) {
                let path = req
                    .mc_root
                    .join("assets")
                    .join("log_configs")
                    .join(id);
                download::ensure_file(&path, url, file.sha1.as_deref(), file.size, true)?;
                jvm_args.push(arg.replace("${path}", &path.to_string_lossy()));
            }
        }
    }

    // Assets.
    let assets_dir = req
        .assets_dir
        .clone()
        .unwrap_or_else(|| req.mc_root.join("assets"));
    let index_ref = match (&version.asset_index, &version.assets) {
        (Some(r), _) => r.clone(),
        (None, Some(id)) => version::AssetIndexRef {
            id: id.clone(),
            sha1: None,
            size: None,
            url: None,
            total_size: None,
        },
        (None, None) => {
            return Err(Error::Missing(
                "version manifest has no asset index".to_string(),
            ))
        }
    };
    let index = assets::ensure_index(&assets_dir, &index_ref)?;
    log(&format!(
        "assets: index {} ({} objects) at {}",
        index_ref.id,
        index.objects.len(),
        assets_dir.display()
    ));
    let mut progress = |done: usize, total: usize, downloaded: usize| {
        if done == total || done % 250 == 0 {
            log(&format!(
                "assets: {done}/{total} checked, {downloaded} downloaded"
            ));
        }
    };
    let assets_report = assets::ensure_objects(&assets_dir, &index, &mut progress)?;

    // Java runtime. 1.8.9 is pinned to Java 8 (`jre-legacy`): an explicit --java always wins,
    // then a bundled Java 8 under <mc-root>/runtime, then a system Java 8. Anything else
    // installs jre-legacy unless downloads are disabled, so a modern JDK never silently
    // launches 1.8.9.
    let java = if let Some(explicit) = req.java.as_deref() {
        let java = jre::find_java(Some(explicit), &req.mc_root)?;
        if !jre::is_java8(&java) {
            log(&format!(
                "java: warning: {} is not Java 8; 1.8.9 is pinned to Java 8 (--java wins)",
                java.display()
            ));
        }
        java
    } else if let Some(bundled) = jre::find_bundled_java(&req.mc_root) {
        log(&format!("java: using bundled Java 8 at {}", bundled.display()));
        bundled
    } else {
        let discovered = jre::find_java(None, &req.mc_root).ok();
        match discovered {
            Some(found) if jre::is_java8(&found) => {
                log(&format!("java: using system Java 8 at {}", found.display()));
                found
            }
            Some(found) if req.auto_download_java => {
                log(&format!(
                    "java: {} is not Java 8; installing Mojang jre-legacy for 1.8.9",
                    found.display()
                ));
                install_jre_legacy(&req.mc_root, log)?
            }
            Some(found) => {
                log(&format!(
                    "java: warning: {} is not Java 8; 1.8.9 expects Java 8 (pass --java to choose a runtime)",
                    found.display()
                ));
                found
            }
            None if req.auto_download_java => {
                log("java: no local runtime found; installing Mojang jre-legacy (Java 8)");
                install_jre_legacy(&req.mc_root, log)?
            }
            None => {
                return Err(Error::Missing(format!(
                    "no Java 8 runtime found. Pass --java <path>, allow the jre-legacy download, or let the official launcher populate {}/runtime",
                    req.mc_root.display()
                )))
            }
        }
    };

    // JVM flags.
    jvm_args.push(format!("-Djava.library.path={}", natives_dir.display()));
    jvm_args.push("-Dminecraft.launcher.brand=ojbs-launch".to_string());
    jvm_args.push(format!(
        "-Dminecraft.launcher.version={}",
        env!("CARGO_PKG_VERSION")
    ));
    if let Some(agent) = &req.agent_path {
        if !agent.is_file() {
            return Err(Error::Missing(format!(
                "agent DLL not found: {}",
                agent.display()
            )));
        }
        jvm_args.push(format!("-agentpath:{}", agent.display()));
        if let Some(options) = &req.agent_options {
            if !options.is_empty() {
                let last = jvm_args.last_mut().expect("agent arg just pushed");
                last.push('=');
                last.push_str(options);
            }
        }
    }
    jvm_args.extend(req.extra_jvm_args.iter().cloned());

    // Classpath.
    let classpath_string = std::env::join_paths(classpath.iter())
        .map_err(|e| Error::Missing(format!("invalid classpath entry: {e}")))?
        .to_string_lossy()
        .into_owned();

    // Game arguments.
    std::fs::create_dir_all(&req.game_dir)?;
    let game_args = game_arguments(
        &version,
        &req.account,
        &req.game_dir,
        &assets_dir,
        &index_ref.id,
    )?;
    let mut game_args = game_args;
    game_args.extend(display_args(req.width, req.height, req.fullscreen));

    let mut args = jvm_args;
    args.push("-cp".to_string());
    args.push(classpath_string);
    args.push(version.main_class.clone());
    args.extend(game_args);

    Ok(LaunchPlan {
        java,
        args,
        cwd: req.game_dir.clone(),
        main_class: version.main_class,
        client_jar,
        natives_dir,
        classpath,
        natives_files,
        libraries_resolved: resolved.len(),
        libraries_downloaded,
        assets_report,
        assets_dir,
    })
}

/// Spawn the plan as a child process with inherited stdio.
pub fn spawn(plan: &LaunchPlan) -> Result<Child> {
    Command::new(&plan.java)
        .args(&plan.args)
        .current_dir(&plan.cwd)
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .spawn()
        .map_err(Error::Io)
}

/// Install Mojang's `jre-legacy` under `<mc-root>/runtime` and return its `java` path.
fn install_jre_legacy(mc_root: &Path, log: &mut dyn FnMut(&str)) -> Result<PathBuf> {
    let report = crate::runtime::ensure_jre_legacy(mc_root, log)?;
    log(&format!(
        "java: installed {} {} at {} ({} files, {} downloaded)",
        report.component,
        report.version,
        report.java.display(),
        report.files_checked,
        report.files_downloaded
    ));
    Ok(report.java)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholder_substitution() {
        let version = VersionJson::parse(
            r#"{"id":"1.8.9","mainClass":"net.minecraft.client.main.Main",
                "minecraftArguments":"--username ${auth_player_name} --version ${version_name} --gameDir ${game_directory} --assetsDir ${assets_root} --assetIndex ${assets_index_name} --uuid ${auth_uuid} --accessToken ${auth_access_token} --userProperties ${user_properties} --userType ${user_type}"}"#,
        )
        .unwrap();
        let account = Account {
            username: "Steve".into(),
            uuid: "0123456789abcdef0123456789abcdef".into(),
            access_token: "tok123".into(),
            user_type: "legacy".into(),
            user_properties: "{}".into(),
        };
        let args = game_arguments(
            &version,
            &account,
            Path::new("C:/game"),
            Path::new("C:/assets"),
            "1.8",
        )
        .unwrap();
        assert_eq!(
            args,
            vec![
                "--username",
                "Steve",
                "--version",
                "1.8.9",
                "--gameDir",
                "C:/game",
                "--assetsDir",
                "C:/assets",
                "--assetIndex",
                "1.8",
                "--uuid",
                "0123456789abcdef0123456789abcdef",
                "--accessToken",
                "tok123",
                "--userProperties",
                "{}",
                "--userType",
                "legacy",
            ]
        );
    }

    #[test]
    fn display_args_cover_size_and_fullscreen() {
        assert_eq!(display_args(None, None, false), Vec::<String>::new());
        assert_eq!(
            display_args(Some(1280), Some(720), false),
            vec!["--width", "1280", "--height", "720"]
        );
        assert_eq!(
            display_args(Some(1920), None, true),
            vec!["--width", "1920", "--fullscreen"]
        );
        assert_eq!(
            display_args(Some(0), Some(0), true),
            vec!["--fullscreen"],
            "zero sizes are dropped"
        );
    }

    #[test]
    fn unresolved_placeholder_is_an_error() {
        let version = VersionJson::parse(
            r#"{"id":"1.8.9","mainClass":"M","minecraftArguments":"--x ${nope}"}"#,
        )
        .unwrap();
        let err = game_arguments(
            &version,
            &Account::offline("Dev"),
            Path::new("C:/game"),
            Path::new("C:/assets"),
            "1.8",
        )
        .unwrap_err();
        assert!(matches!(err, Error::Missing(_)));
    }
}
