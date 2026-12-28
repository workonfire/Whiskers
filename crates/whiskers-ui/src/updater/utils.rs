use std::cmp::Ordering;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use url::Url;

pub const ALLOWED_GITHUB_HOSTS: &[&str] = &[
    "github.com",
    "api.github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
];

pub const UPDATE_TEMP_DIRNAME: &str = "Whiskers-update";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PrereleaseToken {
    Numeric(u64),
    Alpha(String),
}

impl Ord for PrereleaseToken {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self, other) {
            (Self::Numeric(a), Self::Numeric(b)) => a.cmp(b),
            (Self::Numeric(_), Self::Alpha(_)) => Ordering::Less,
            (Self::Alpha(_), Self::Numeric(_)) => Ordering::Greater,
            (Self::Alpha(a), Self::Alpha(b)) => a.cmp(b),
        }
    }
}

impl PartialOrd for PrereleaseToken {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Comparable semantic version where final releases sort higher than prereleases
/// of the same core version (e.g. `1.2.0-beta.2 < 1.2.0-rc.1 < 1.2.0`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SemVer {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
    pub is_stable: bool,
    pub prerelease: Vec<PrereleaseToken>,
}

impl Ord for SemVer {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.major, self.minor, self.patch, self.is_stable)
            .cmp(&(other.major, other.minor, other.patch, other.is_stable))
            .then_with(|| self.prerelease.cmp(&other.prerelease))
    }
}

impl PartialOrd for SemVer {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

pub fn parse_semver(raw: &str) -> Option<SemVer> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let without_v = trimmed
        .strip_prefix('v')
        .or_else(|| trimmed.strip_prefix('V'))
        .unwrap_or(trimmed);

    let (before_build, build) = match without_v.split_once('+') {
        Some((left, right)) => (left, Some(right)),
        None => (without_v, None),
    };
    if let Some(meta) = build
        && (meta.is_empty()
            || !meta
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-'))
    {
        return None;
    }

    let (core, prerelease_str) = match before_build.split_once('-') {
        Some((left, right)) => (left, Some(right)),
        None => (before_build, None),
    };

    let mut nums = core.split('.');
    let major_str = nums.next()?;
    let minor_str = nums.next();
    let patch_str = nums.next();
    if nums.next().is_some() {
        return None;
    }

    let parse_digits = |s: &str| -> Option<u64> {
        if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        s.parse::<u64>().ok()
    };

    let major = parse_digits(major_str)?;
    let minor = match minor_str {
        Some(s) => parse_digits(s)?,
        None => 0,
    };
    let patch = match patch_str {
        Some(s) => parse_digits(s)?,
        None => 0,
    };

    match prerelease_str {
        None => Some(SemVer {
            major,
            minor,
            patch,
            is_stable: true,
            prerelease: Vec::new(),
        }),
        Some(pre) => {
            if pre.is_empty()
                || !pre
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
            {
                return None;
            }
            let mut tokens = Vec::new();
            for token in pre.split('.') {
                if token.is_empty() {
                    return None;
                }
                if token.bytes().all(|b| b.is_ascii_digit()) {
                    tokens.push(PrereleaseToken::Numeric(token.parse::<u64>().ok()?));
                } else {
                    tokens.push(PrereleaseToken::Alpha(token.to_ascii_lowercase()));
                }
            }
            Some(SemVer {
                major,
                minor,
                patch,
                is_stable: false,
                prerelease: tokens,
            })
        }
    }
}

pub fn normalize_version(raw: &str) -> String {
    raw.trim()
        .trim_start_matches(['v', 'V'])
        .to_string()
}

pub fn is_newer_version(candidate: &str, current: &str) -> bool {
    match (parse_semver(candidate), parse_semver(current)) {
        (Some(cand), Some(curr)) => cand > curr,
        _ => false,
    }
}

pub fn is_allowed_download_url(raw_url: &str) -> bool {
    let Ok(parsed) = Url::parse(raw_url.trim()) else {
        return false;
    };
    if parsed.scheme() != "https" {
        return false;
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return false;
    }
    let Some(host) = parsed.host_str() else {
        return false;
    };
    let lower = host.to_ascii_lowercase();
    if ALLOWED_GITHUB_HOSTS.contains(&lower.as_str()) {
        return true;
    }
    lower.ends_with(".githubusercontent.com") && lower.len() > ".githubusercontent.com".len()
}

pub fn is_windows_updater_supported() -> bool {
    cfg!(windows)
}

#[cfg(any(windows, test))]
pub(crate) fn normalize_win_path_str(raw: &str) -> String {
    let mut s = raw.trim().replace('/', "\\");
    if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
        s = format!(r"\\{rest}");
    } else if let Some(rest) = s.strip_prefix(r"\\?\") {
        s = rest.to_string();
    }
    while s.len() > 3 && s.ends_with('\\') {
        s.pop();
    }
    s.to_ascii_lowercase()
}

#[cfg(windows)]
fn normalize_win_path(path: &Path) -> String {
    let resolved = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    normalize_win_path_str(&resolved.to_string_lossy())
}

#[cfg(windows)]
fn registry_has_matching_install_location(normalized_exe_dir: &str) -> bool {
    use windows::Win32::Foundation::{ERROR_NO_MORE_ITEMS, ERROR_SUCCESS};
    use windows::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_READ, REG_EXPAND_SZ, REG_SZ, REG_VALUE_TYPE, RegCloseKey,
        RegEnumKeyExW, RegOpenKeyExW, RegQueryValueExW,
    };
    use windows::core::{PCWSTR, PWSTR};

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    let root_path = to_wide(r"Software\Microsoft\Windows\CurrentVersion\Uninstall");
    let value_name = to_wide("InstallLocation");
    let mut root_key = HKEY::default();

    // SAFETY: Valid null-terminated UTF-16 string and valid out pointer.
    let open_status = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(root_path.as_ptr()),
            0,
            KEY_READ,
            &mut root_key,
        )
    };
    if open_status != ERROR_SUCCESS {
        return false;
    }

    let mut found = false;
    let mut index = 0u32;
    let mut name_buf = vec![0u16; 260];

    loop {
        let mut name_len = name_buf.len() as u32;
        // SAFETY: `root_key` is an open HKEY and `name_buf` is valid for `name_len` u16 elements.
        let status = unsafe {
            RegEnumKeyExW(
                root_key,
                index,
                PWSTR(name_buf.as_mut_ptr()),
                &mut name_len,
                None,
                PWSTR::null(),
                None,
                None,
            )
        };
        if status == ERROR_NO_MORE_ITEMS {
            break;
        }
        index = index.saturating_add(1);
        if status != ERROR_SUCCESS {
            continue;
        }

        let mut subkey = HKEY::default();
        // SAFETY: `name_buf[..name_len]` is NUL-terminated by `RegEnumKeyExW`.
        let sub_status = unsafe {
            RegOpenKeyExW(
                root_key,
                PCWSTR(name_buf.as_ptr()),
                0,
                KEY_READ,
                &mut subkey,
            )
        };
        if sub_status != ERROR_SUCCESS {
            continue;
        }

        let mut val_type = REG_VALUE_TYPE::default();
        let mut byte_len = 0u32;
        // SAFETY: Querying size of `InstallLocation` on an open `subkey`.
        let size_status = unsafe {
            RegQueryValueExW(
                subkey,
                PCWSTR(value_name.as_ptr()),
                None,
                Some(&mut val_type),
                None,
                Some(&mut byte_len),
            )
        };
        if size_status == ERROR_SUCCESS
            && (val_type == REG_SZ || val_type == REG_EXPAND_SZ)
            && byte_len >= 2
        {
            let mut raw_bytes = vec![0u8; byte_len as usize];
            let mut actual_len = byte_len;
            // SAFETY: `raw_bytes` has `actual_len` writable bytes.
            let read_status = unsafe {
                RegQueryValueExW(
                    subkey,
                    PCWSTR(value_name.as_ptr()),
                    None,
                    Some(&mut val_type),
                    Some(raw_bytes.as_mut_ptr()),
                    Some(&mut actual_len),
                )
            };
            if read_status == ERROR_SUCCESS {
                let wide: Vec<u16> = raw_bytes[..(actual_len as usize)]
                    .chunks_exact(2)
                    .map(|c| u16::from_le_bytes([c[0], c[1]]))
                    .take_while(|&ch| ch != 0)
                    .collect();
                let install_loc = String::from_utf16_lossy(&wide);
                if !install_loc.trim().is_empty()
                    && normalize_win_path(Path::new(install_loc.trim())) == normalized_exe_dir
                {
                    found = true;
                }
            }
        }

        // SAFETY: Closing an open registry key handle.
        unsafe {
            let _ = RegCloseKey(subkey);
        }
        if found {
            break;
        }
    }

    // SAFETY: Closing `root_key`.
    unsafe {
        let _ = RegCloseKey(root_key);
    }
    found
}

pub fn is_installed_windows_app() -> bool {
    #[cfg(not(windows))]
    {
        false
    }
    #[cfg(windows)]
    {
        if std::env::var("WHISKERS_FORCE_INSTALLED_MODE").as_deref() == Ok("1") {
            return true;
        }

        let Ok(exe) = std::env::current_exe() else {
            return false;
        };
        let resolved_exe = std::fs::canonicalize(&exe).unwrap_or(exe);
        let Some(exe_dir) = resolved_exe.parent() else {
            return false;
        };

        if exe_dir.join("uninstaller.exe").is_file() {
            return true;
        }

        let normalized_exe_dir = normalize_win_path(exe_dir);
        if registry_has_matching_install_location(&normalized_exe_dir) {
            return true;
        }

        if let Some(local_app_data) = std::env::var_os("LOCALAPPDATA") {
            let default_install = PathBuf::from(local_app_data).join("Whiskers");
            if normalize_win_path(&default_install) == normalized_exe_dir {
                return true;
            }
        }

        false
    }
}

pub fn get_update_temp_dir() -> PathBuf {
    std::env::temp_dir().join(UPDATE_TEMP_DIRNAME)
}

pub fn cleanup_temp_updates(temp_dir: Option<&Path>) {
    let owned;
    let target_dir = match temp_dir {
        Some(dir) => dir,
        None => {
            owned = get_update_temp_dir();
            &owned
        }
    };
    let Ok(entries) = std::fs::read_dir(target_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if let Ok(meta) = std::fs::symlink_metadata(&path)
            && (meta.is_file() || meta.file_type().is_symlink())
        {
            let _ = std::fs::remove_file(&path);
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct ReleaseAsset {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub browser_download_url: String,
    #[serde(default)]
    pub size: Option<u64>,
}

pub fn select_release_assets(
    assets: &[ReleaseAsset],
) -> (Option<&ReleaseAsset>, Option<&ReleaseAsset>) {
    let mut installer_asset: Option<&ReleaseAsset> = None;
    let mut fallback_exe: Option<&ReleaseAsset> = None;

    for asset in assets {
        let name = asset.name.trim();
        let url = asset.browser_download_url.trim();
        if name.is_empty() || url.is_empty() {
            continue;
        }
        let lower = name.to_ascii_lowercase();
        if lower.ends_with(".exe") {
            if lower.contains("setup") {
                installer_asset = Some(asset);
            } else if fallback_exe.is_none() && lower.contains("installer") {
                fallback_exe = Some(asset);
            }
        }
    }

    if installer_asset.is_none() {
        installer_asset = fallback_exe;
    }

    let installer_lower = installer_asset
        .map(|a| a.name.trim().to_ascii_lowercase())
        .unwrap_or_default();

    let mut checksum_asset: Option<&ReleaseAsset> = None;
    let mut fallback_checksum: Option<&ReleaseAsset> = None;

    for asset in assets {
        let name = asset.name.trim();
        let url = asset.browser_download_url.trim();
        if name.is_empty() || url.is_empty() {
            continue;
        }
        let lower = name.to_ascii_lowercase();
        if lower == "sha256sums.txt" || lower == "sha256sums" {
            checksum_asset = Some(asset);
            break;
        }
        if !installer_lower.is_empty() && lower == format!("{installer_lower}.sha256") {
            checksum_asset = Some(asset);
            break;
        }
        if fallback_checksum.is_none()
            && (lower.ends_with(".sha256") || lower.contains("sha256"))
        {
            fallback_checksum = Some(asset);
        }
    }

    if checksum_asset.is_none() {
        checksum_asset = fallback_checksum;
    }

    (installer_asset, checksum_asset)
}

fn is_sha256_hex(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

pub fn parse_sha256sums(content: &str, target_filename: &str) -> Option<String> {
    let target_lower = Path::new(target_filename)
        .file_name()
        .map(|n| n.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_else(|| target_filename.to_ascii_lowercase());

    let mut single_digest: Option<String> = None;
    let mut non_empty_lines = 0usize;

    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        non_empty_lines += 1;

        let mut split = line.splitn(2, char::is_whitespace);
        let digest = split.next().unwrap_or("").trim();
        if !is_sha256_hex(digest) {
            continue;
        }
        let rest = split.next().map(str::trim).unwrap_or("");
        if rest.is_empty() {
            single_digest = Some(digest.to_ascii_lowercase());
            continue;
        }
        let filename = rest.trim_start_matches('*');
        let file_base = Path::new(filename)
            .file_name()
            .map(|n| n.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_else(|| filename.to_ascii_lowercase());
        if file_base == target_lower {
            return Some(digest.to_ascii_lowercase());
        }
    }

    if non_empty_lines == 1 {
        return single_digest;
    }
    None
}

pub fn format_size(num_bytes: u64) -> String {
    let mut value = num_bytes as f64;
    for unit in ["B", "KB", "MB", "GB"] {
        if value < 1024.0 || unit == "GB" {
            if unit == "B" {
                return format!("{} {unit}", value as u64);
            }
            return format!("{value:.1} {unit}");
        }
        value /= 1024.0;
    }
    format!("{value:.1} GB")
}
