//! GUI ↔ core integration helpers: deep-link argv scanning, update status rendering and the
//! per-user `ojbs://` URL-protocol registration.
//!
//! Pure pieces ([`find_deeplink_arg`], [`update_status`], [`protocol_command`]) are unit-tested;
//! [`register_url_protocol`] is the one function that touches the real registry and is meant to
//! be exercised by hand from Settings.

use std::path::Path;

use crate::updater::UpdatePlan;

/// Scheme registered for `ojbs://` links (shared with [`crate::deeplink`]).
pub const URL_SCHEME: &str = "ojbs";
/// Registry key holding the protocol handler.
pub const PROTOCOL_KEY: &str = r"Software\Classes\ojbs";
/// Human-readable protocol name stored in the key's default value.
pub const PROTOCOL_NAME: &str = "URL:ojbs";

/// Severity of an update status line (mapped onto the GUI tone by the caller).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateLevel {
    Ok,
    Info,
    Warn,
    Error,
}

/// First argument that looks like an `ojbs://` link (case-insensitive scheme).
///
/// The exe path is `args[0]`, so callers pass `std::env::args()` unchanged; flags and file
/// paths are skipped, the first link wins. Also reused for forwarded command lines
/// ([`super::single_instance::forwarded_link`]), so both paths resolve links identically.
pub fn find_deeplink_arg<I, S>(args: I) -> Option<String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    args.into_iter()
        .skip(1)
        .map(|arg| arg.as_ref().trim().to_string())
        .find(|arg| {
            // Byte slicing would panic on a non-ASCII argument whose 4th byte is inside a
            // character; `get` returns None at a non-boundary.
            arg.get(..URL_SCHEME.len())
                .is_some_and(|prefix| prefix.eq_ignore_ascii_case(URL_SCHEME))
                && arg
                    .get(URL_SCHEME.len()..)
                    .is_some_and(|rest| rest.len() > 3 && rest.starts_with("://"))
        })
}

/// Command line stored under `shell\open\command`: the quoted exe followed by `"%1"`.
pub fn protocol_command(exe: &Path) -> String {
    format!("\"{}\" \"%1\"", exe.display())
}

/// Render an update check as `(level, one-line status)`.
///
/// Covers the three outcomes the Settings page shows: blocked by `min_version`, already
/// current, or a plan with the number of files and bytes to copy.
pub fn update_status(installed: &str, manifest: &str, plan: &UpdatePlan) -> (UpdateLevel, String) {
    if plan.blocked_by_min {
        return (
            UpdateLevel::Error,
            format!("Update blocked: installed {installed} is below the manifest minimum; run the installer."),
        );
    }
    if plan.up_to_date {
        return (UpdateLevel::Ok, format!("Up to date ({installed})."));
    }
    if plan.downloads.is_empty() {
        return (
            UpdateLevel::Info,
            format!("{manifest}: nothing to download for {installed}."),
        );
    }
    (
        UpdateLevel::Info,
        format!(
            "{manifest}: {} file(s), {} bytes to update from {installed}.",
            plan.downloads.len(),
            plan.total_bytes()
        ),
    )
}

// ---------------------------------------------------------------------------
// HKCU\Software\Classes\ojbs registration (raw advapi32, no extra crate)
// ---------------------------------------------------------------------------

#[cfg(windows)]
mod registry {
    use std::ffi::c_void;
    use std::path::Path;

    use super::{protocol_command, PROTOCOL_KEY, PROTOCOL_NAME};

    type Hkey = isize;

    /// Predefined `HKEY_CURRENT_USER`, sign-extended the way the kernel expects it.
    const HKEY_CURRENT_USER: Hkey = 0x8000_0001u32 as i32 as Hkey;
    const KEY_WRITE: u32 = 0x20006;
    const REG_SZ: u32 = 1;
    const ERROR_SUCCESS: i32 = 0;

    #[link(name = "advapi32")]
    extern "system" {
        fn RegCreateKeyExW(
            hkey: Hkey,
            sub_key: *const u16,
            reserved: u32,
            class: *const u16,
            options: u32,
            desired: u32,
            security_attributes: *const c_void,
            opened: *mut Hkey,
            disposition: *mut u32,
        ) -> i32;
        fn RegSetValueExW(
            hkey: Hkey,
            value_name: *const u16,
            reserved: u32,
            value_type: u32,
            data: *const u8,
            data_len: u32,
        ) -> i32;
        fn RegCloseKey(hkey: Hkey) -> i32;
    }

    fn wide_z(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn win32_error(context: &str, code: i32) -> String {
        let detail = std::io::Error::from_raw_os_error(code);
        format!("{context}: {detail} (code {code})")
    }

    fn set_string(key: Hkey, name: Option<&str>, value: &str) -> Result<(), String> {
        let name_w = name.map(wide_z);
        let data: Vec<u16> = value.encode_utf16().chain(std::iter::once(0)).collect();
        let code = unsafe {
            RegSetValueExW(
                key,
                name_w.as_ref().map_or(std::ptr::null(), |w| w.as_ptr()),
                0,
                REG_SZ,
                data.as_ptr() as *const u8,
                (data.len() * std::mem::size_of::<u16>()) as u32,
            )
        };
        if code != ERROR_SUCCESS {
            return Err(win32_error("RegSetValueExW", code));
        }
        Ok(())
    }

    fn create_key(path: &str) -> Result<Hkey, String> {
        let path_w = wide_z(path);
        let mut opened: Hkey = 0;
        let mut disposition: u32 = 0;
        let code = unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                path_w.as_ptr(),
                0,
                std::ptr::null(),
                0,
                KEY_WRITE,
                std::ptr::null(),
                &mut opened,
                &mut disposition,
            )
        };
        if code != ERROR_SUCCESS {
            return Err(win32_error(&format!("RegCreateKeyExW({path})"), code));
        }
        Ok(opened)
    }

    /// Write `HKCU\Software\Classes\ojbs`:
    /// default = `URL:ojbs`, `URL Protocol` = empty, `shell\open\command` = `"exe" "%1"`.
    pub fn register(exe: &Path) -> Result<(), String> {
        if !exe.is_file() {
            return Err(format!("protocol target does not exist: {}", exe.display()));
        }
        let root = create_key(super::PROTOCOL_KEY)?;
        let result: Result<(), String> = (|| {
            set_string(root, None, PROTOCOL_NAME)?;
            set_string(root, Some("URL Protocol"), "")?;
            Ok(())
        })();
        let _ = unsafe { RegCloseKey(root) };
        result?;

        let command_key = format!(r"{PROTOCOL_KEY}\shell\open\command");
        let command = create_key(&command_key)?;
        let result = set_string(command, None, &protocol_command(exe));
        let _ = unsafe { RegCloseKey(command) };
        result
    }
}

/// Register `ojbs://` for the current user. Writes only under `HKCU\Software\Classes`.
#[cfg(windows)]
pub fn register_url_protocol(exe: &Path) -> Result<(), String> {
    registry::register(exe)
}

#[cfg(not(windows))]
pub fn register_url_protocol(_exe: &Path) -> Result<(), String> {
    Err("registry registration is Windows-only".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::updater::UpdateFile;

    #[test]
    fn deeplink_arg_scan_skips_exe_and_flags_and_is_case_insensitive() {
        let args = [
            r"C:\ojbs\bin\ojbs-launch-gui.exe",
            "--hidden",
            "OJBS://play?server=mc.example.net:25566",
            "ojbs://launch?profile=Main",
        ];
        assert_eq!(
            find_deeplink_arg(args),
            Some("OJBS://play?server=mc.example.net:25566".to_string())
        );
        assert_eq!(find_deeplink_arg([r"C:\x.exe", "--flag"]), None);
        assert_eq!(find_deeplink_arg::<_, &str>([]), None);
        // Only the exe position is skipped, not every leading item.
        assert_eq!(
            find_deeplink_arg(["ojbs://play?server=a.example"]),
            None
        );
        assert_eq!(
            find_deeplink_arg(["exe", "ojbs://"]),
            None,
            "bare scheme is not a link"
        );
        assert_eq!(
            find_deeplink_arg(["exe", "  ojbs://launch?profile=Main  "]),
            Some("ojbs://launch?profile=Main".to_string())
        );
    }

    #[test]
    fn deeplink_arg_scan_ignores_non_ascii_args_without_panicking() {
        // "日本語" is 9 bytes: byte 4 is inside the second character, so `arg[..4]` panicked.
        assert_eq!(find_deeplink_arg(["exe", "日本語"]), None);
        assert_eq!(find_deeplink_arg(["exe", "日本語ojbs://x"]), None);
        assert_eq!(find_deeplink_arg(["exe", "éééé"]), None);
        // ASCII boundaries still work, and the scheme needs a non-empty target.
        assert_eq!(find_deeplink_arg(["exe", "ojbs://"]), None);
        assert_eq!(
            find_deeplink_arg(["exe", "ojbs://x"]),
            Some("ojbs://x".to_string())
        );
    }

    #[test]
    fn protocol_command_quotes_exe_and_placeholder() {
        assert_eq!(
            protocol_command(Path::new(r"C:\Program Files\ojbs\bin\ojbs-launch-gui.exe")),
            r#""C:\Program Files\ojbs\bin\ojbs-launch-gui.exe" "%1""#
        );
        assert_eq!(protocol_command(Path::new("a.exe")), r#""a.exe" "%1""#);
        assert_eq!(PROTOCOL_KEY, r"Software\Classes\ojbs");
    }

    #[test]
    fn update_status_renders_each_plan_outcome() {
        let file = UpdateFile {
            path: "bin/ojbs-launch.exe".to_string(),
            sha256: "aa".to_string(),
            size: 100,
        };
        let up_to_date = UpdatePlan {
            up_to_date: true,
            blocked_by_min: false,
            downloads: Vec::new(),
        };
        let (level, text) = update_status("0.1.0", "0.1.0", &up_to_date);
        assert_eq!(level, UpdateLevel::Ok);
        assert_eq!(text, "Up to date (0.1.0).");

        let blocked = UpdatePlan {
            up_to_date: false,
            blocked_by_min: true,
            downloads: Vec::new(),
        };
        let (level, text) = update_status("0.0.1", "0.2.0", &blocked);
        assert_eq!(level, UpdateLevel::Error);
        assert!(text.contains("blocked") && text.contains("0.0.1"));

        let planned = UpdatePlan {
            up_to_date: false,
            blocked_by_min: false,
            downloads: vec![file.clone(), UpdateFile { size: 45, ..file }],
        };
        let (level, text) = update_status("0.1.0", "0.2.0", &planned);
        assert_eq!(level, UpdateLevel::Info);
        assert!(text.starts_with("0.2.0: 2 file(s), 145 bytes"), "{text}");

        let empty = UpdatePlan {
            up_to_date: false,
            blocked_by_min: false,
            downloads: Vec::new(),
        };
        let (level, text) = update_status("0.1.0", "0.2.0", &empty);
        assert_eq!(level, UpdateLevel::Info);
        assert!(text.contains("nothing to download"));
    }
}
