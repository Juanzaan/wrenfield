//! Mojang version manifest model (1.8.9 shape, tolerant of newer fields).

use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::Result;

#[derive(Debug, Clone, Deserialize)]
pub struct VersionJson {
    pub id: String,
    #[serde(rename = "mainClass")]
    pub main_class: String,
    /// 1.8.9 uses a flat argument string. Newer manifests use `arguments`; unsupported here.
    #[serde(rename = "minecraftArguments", default)]
    pub minecraft_arguments: Option<String>,
    #[serde(rename = "assetIndex", default)]
    pub asset_index: Option<AssetIndexRef>,
    #[serde(default)]
    pub assets: Option<String>,
    #[serde(default)]
    pub downloads: Downloads,
    #[serde(default)]
    pub libraries: Vec<Library>,
    #[serde(default)]
    pub logging: Option<Logging>,
    #[serde(rename = "javaVersion", default)]
    pub java_version: Option<JavaVersion>,
}

impl VersionJson {
    pub fn parse(text: &str) -> Result<Self> {
        serde_json::from_str(text).map_err(|e| crate::Error::Json {
            what: "version manifest",
            detail: e.to_string(),
        })
    }

    pub fn load(path: &Path) -> Result<Self> {
        let text = std::fs::read_to_string(path)?;
        Self::parse(&text)
    }
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct Downloads {
    #[serde(default)]
    pub client: Option<Artifact>,
    #[serde(default)]
    pub server: Option<Artifact>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct Artifact {
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(default)]
    pub size: Option<u64>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct Library {
    pub name: String,
    #[serde(default)]
    pub rules: Vec<Rule>,
    #[serde(default)]
    pub downloads: LibraryDownloads,
    /// os name -> classifier template (e.g. `natives-windows-${arch}`).
    #[serde(default)]
    pub natives: BTreeMap<String, String>,
    #[serde(default)]
    pub extract: Option<Extract>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct LibraryDownloads {
    #[serde(default)]
    pub artifact: Option<Artifact>,
    #[serde(default)]
    pub classifiers: BTreeMap<String, Artifact>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct Extract {
    #[serde(default)]
    pub exclude: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Rule {
    pub action: String,
    #[serde(default)]
    pub os: Option<OsRule>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct OsRule {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub arch: Option<String>,
    #[serde(default)]
    pub version: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AssetIndexRef {
    pub id: String,
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(default)]
    pub size: Option<u64>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub total_size: Option<u64>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct Logging {
    #[serde(default)]
    pub client: Option<LoggingClient>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct LoggingClient {
    #[serde(default)]
    pub argument: Option<String>,
    #[serde(default)]
    pub file: Option<LoggingFile>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct LoggingFile {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(default)]
    pub size: Option<u64>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct JavaVersion {
    #[serde(default)]
    pub component: Option<String>,
    #[serde(rename = "majorVersion", default)]
    pub major_version: Option<u32>,
}

/// Current OS name in Mojang manifest vocabulary.
pub const fn os_name() -> &'static str {
    if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "macos") {
        "osx"
    } else {
        "linux"
    }
}

/// `64` / `32`, used for `${arch}` substitution in native classifiers.
pub const fn arch_bits() -> &'static str {
    if cfg!(target_pointer_width = "64") {
        "64"
    } else {
        "32"
    }
}

/// Architecture value found in manifest OS rules.
pub const fn arch_rule_value() -> &'static str {
    if cfg!(target_pointer_width = "64") {
        "x86_64"
    } else {
        "x86"
    }
}

fn rule_matches(rule: &Rule) -> bool {
    let Some(os) = &rule.os else {
        return true;
    };
    if let Some(name) = &os.name {
        if name != os_name() {
            return false;
        }
    }
    if let Some(arch) = &os.arch {
        let current = arch_rule_value();
        let ok = arch.eq_ignore_ascii_case(current)
            || (current == "x86_64" && arch.eq_ignore_ascii_case("x64"));
        if !ok {
            return false;
        }
    }
    if os.version.is_some() {
        // Regex OS-version rules do not appear in 1.8.9; fail closed if one shows up.
        return false;
    }
    true
}

/// Evaluate a library rule list: last matching rule wins; empty list allows.
pub fn rules_allow(rules: &[Rule]) -> bool {
    if rules.is_empty() {
        return true;
    }
    let mut allowed = false;
    for rule in rules {
        if rule_matches(rule) {
            allowed = rule.action == "allow";
        }
    }
    allowed
}

/// A library resolved for this machine, with on-disk targets.
#[derive(Debug, Clone)]
pub struct ResolvedLibrary {
    pub name: String,
    /// Classes artifact, placed on the classpath.
    pub artifact: Option<ResolvedArtifact>,
    /// Native classifier jar, unpacked into the natives directory.
    pub natives_jar: Option<ResolvedArtifact>,
    pub excludes: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct ResolvedArtifact {
    pub relative: String,
    pub path: PathBuf,
    pub url: String,
    pub sha1: Option<String>,
    pub size: Option<u64>,
}

/// Resolve libraries applicable to this OS/arch.
/// Downloading is the caller's job so resolution is pure and testable.
pub fn resolve_libraries(
    version: &VersionJson,
    libraries_dir: &Path,
    os: &str,
    arch_bits: &str,
) -> Vec<ResolvedLibrary> {
    let mut out = Vec::new();
    for lib in &version.libraries {
        if !rules_allow_for(&lib.rules, os) {
            continue;
        }
        let artifact = lib
            .downloads
            .artifact
            .as_ref()
            .and_then(|a| resolved(libraries_dir, a, &maven_path(&lib.name)));
        let natives_jar = lib
            .natives
            .get(os)
            .map(|tpl| tpl.replace("${arch}", arch_bits))
            .and_then(|classifier| {
                lib.downloads
                    .classifiers
                    .get(&classifier)
                    .and_then(|a| resolved(libraries_dir, a, &classifier_path(&lib.name, &classifier)))
            });
        if artifact.is_some() || natives_jar.is_some() {
            out.push(ResolvedLibrary {
                name: lib.name.clone(),
                artifact,
                natives_jar,
                excludes: lib
                    .extract
                    .as_ref()
                    .map(|e| e.exclude.clone())
                    .unwrap_or_default(),
            });
        }
    }
    out
}

fn resolved(libraries_dir: &Path, artifact: &Artifact, fallback_relative: &str) -> Option<ResolvedArtifact> {
    let url = artifact.url.clone()?;
    let relative = artifact
        .path
        .clone()
        .unwrap_or_else(|| fallback_relative.to_string());
    Some(ResolvedArtifact {
        path: libraries_dir.join(&relative),
        relative,
        url,
        sha1: artifact.sha1.clone(),
        size: artifact.size,
    })
}

/// Rule evaluation parameterised by target OS (the free `rules_allow` checks this machine).
pub fn rules_allow_for(rules: &[Rule], target_os: &str) -> bool {
    if rules.is_empty() {
        return true;
    }
    let mut allowed = false;
    for rule in rules {
        let matches = match &rule.os {
            None => true,
            Some(os) => {
                if let Some(name) = &os.name {
                    name == target_os
                } else {
                    true
                }
            }
        };
        if matches {
            allowed = rule.action == "allow";
        }
    }
    allowed
}

/// `group:artifact:version[:classifier]` -> Maven repository relative path.
pub fn maven_path(coordinate: &str) -> String {
    let parts: Vec<&str> = coordinate.split(':').collect();
    if parts.len() < 3 {
        return coordinate.replace(':', "/");
    }
    let (group, artifact, version) = (parts[0], parts[1], parts[2]);
    let classifier = parts.get(3).filter(|c| !c.is_empty());
    let file = match classifier {
        Some(c) => format!("{artifact}-{version}-{c}.jar"),
        None => format!("{artifact}-{version}.jar"),
    };
    format!("{}/{artifact}/{version}/{file}", group.replace('.', "/"))
}

fn classifier_path(coordinate: &str, classifier: &str) -> String {
    let parts: Vec<&str> = coordinate.split(':').collect();
    if parts.len() < 3 {
        return coordinate.replace(':', "/");
    }
    let (group, artifact, version) = (parts[0], parts[1], parts[2]);
    format!(
        "{}/{artifact}/{version}/{artifact}-{version}-{classifier}.jar",
        group.replace('.', "/")
    )
}

/// Split a flat argument template on whitespace (1.8.9 values contain no spaces).
pub fn template_tokens(template: &str) -> Vec<String> {
    template.split_whitespace().map(|s| s.to_string()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maven_coordinates() {
        assert_eq!(
            maven_path("org.lwjgl.lwjgl:lwjgl:2.9.4-nightly-20150209"),
            "org/lwjgl/lwjgl/lwjgl/2.9.4-nightly-20150209/lwjgl-2.9.4-nightly-20150209.jar"
        );
        assert_eq!(
            classifier_path("net.java.jinput:jinput-platform:2.0.5", "natives-windows"),
            "net/java/jinput/jinput-platform/2.0.5/jinput-platform-2.0.5-natives-windows.jar"
        );
    }

    #[test]
    fn rule_last_match_wins() {
        let rules: Vec<Rule> = serde_json::from_str(
            r#"[{"action":"allow"},{"action":"disallow","os":{"name":"osx"}}]"#,
        )
        .unwrap();
        assert!(rules_allow_for(&rules, "windows"));
        assert!(!rules_allow_for(&rules, "osx"));
        let only_windows: Vec<Rule> =
            serde_json::from_str(r#"[{"action":"allow","os":{"name":"windows"}}]"#).unwrap();
        assert!(rules_allow_for(&only_windows, "windows"));
        assert!(!rules_allow_for(&only_windows, "linux"));
    }

    #[test]
    fn resolves_artifacts_and_natives() {
        let v = VersionJson::parse(
            r#"{
              "id":"1.8.9",
              "mainClass":"net.minecraft.client.main.Main",
              "minecraftArguments":"--username ${auth_player_name}",
              "libraries":[
                {"name":"com.example:lib:1.0","downloads":{"artifact":{"path":"com/example/lib/1.0/lib-1.0.jar","url":"https://example.invalid/lib.jar","sha1":"aa","size":12}}},
                {"name":"org.lwjgl.lwjgl:lwjgl-platform:2.9.4","downloads":{"classifiers":{"natives-windows-64":{"path":"org/lwjgl/lwjgl/lwjgl-platform/2.9.4/lwjgl-platform-2.9.4-natives-windows-64.jar","url":"https://example.invalid/nat.jar"}}},"natives":{"windows":"natives-windows-${arch}"},"extract":{"exclude":["META-INF/"]},"rules":[{"action":"allow"},{"action":"disallow","os":{"name":"osx"}}]},
                {"name":"osx.only:lib:1.0","downloads":{"artifact":{"path":"osx.jar","url":"https://example.invalid/osx.jar"}},"rules":[{"action":"allow","os":{"name":"osx"}}]}
              ]
            }"#,
        )
        .unwrap();
        let dir = Path::new("C:/mc/libraries");
        let resolved = resolve_libraries(&v, dir, "windows", "64");
        assert_eq!(resolved.len(), 2);
        let lib = resolved[0].artifact.as_ref().unwrap();
        assert_eq!(lib.path, dir.join("com/example/lib/1.0/lib-1.0.jar"));
        assert!(resolved[0].natives_jar.is_none());
        let nat = resolved[1].natives_jar.as_ref().unwrap();
        assert_eq!(nat.url, "https://example.invalid/nat.jar");
        assert_eq!(resolved[1].excludes, vec!["META-INF/".to_string()]);
        // OSX target picks the osx-only library and the platform classifier is absent.
        let on_osx = resolve_libraries(&v, dir, "osx", "64");
        assert_eq!(on_osx.len(), 2);
        assert!(on_osx[1].natives_jar.is_none());
        assert_eq!(on_osx[1].name, "osx.only:lib:1.0");
    }
}
