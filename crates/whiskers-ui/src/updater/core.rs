use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde::Deserialize;
use sha2::{Digest, Sha256};
use whiskers_core::{Language, TextKey, tr};

use super::utils::{
    ReleaseAsset, get_update_temp_dir, is_allowed_download_url, is_installed_windows_app,
    is_newer_version, normalize_version, parse_sha256sums, select_release_assets,
};

pub const RELEASES_LATEST_URL: &str =
    "https://api.github.com/repos/workonfire/Whiskers/releases/latest";
pub const RELEASES_PAGE_URL: &str = "https://github.com/workonfire/Whiskers/releases";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

const API_TIMEOUT: Duration = Duration::from_secs(8);
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(30);
const API_MAX_BYTES: u64 = 2 * 1024 * 1024;
const CHECKSUM_MAX_BYTES: u64 = 256 * 1024;
const DOWNLOAD_CHUNK_SIZE: usize = 256 * 1024;
const PROGRESS_MIN_INTERVAL: Duration = Duration::from_millis(60);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateInfo {
    pub version: String,
    pub tag_name: String,
    pub release_url: String,
    pub release_notes: String,
    pub installer_url: Option<String>,
    pub installer_name: Option<String>,
    pub installer_size: Option<u64>,
    pub checksum_url: Option<String>,
    pub sha256: Option<String>,
    pub can_auto_install: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateCheckStatus {
    UpdateAvailable(UpdateInfo),
    UpToDate,
    Error(UpdateError),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateCheckResult {
    pub status: UpdateCheckStatus,
    pub current_version: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateError {
    RateLimit,
    HttpStatus(u16),
    InvalidData,
    CheckFailed(String),
    NoInstaller,
    UntrustedUrl,
    UntrustedRedirect,
    Cancelled,
    ChecksumMismatch,
    InstallerMissing,
    LaunchFailed(String),
    Io(String),
}

impl UpdateError {
    pub fn localized(&self, lang: Language) -> String {
        match self {
            Self::RateLimit => tr(lang, TextKey::UpdateErrorRateLimit).to_string(),
            Self::HttpStatus(code) => {
                tr(lang, TextKey::UpdateErrorHttpStatus).replace("{code}", &code.to_string())
            }
            Self::InvalidData => tr(lang, TextKey::UpdateErrorInvalidData).to_string(),
            Self::CheckFailed(err) => {
                tr(lang, TextKey::UpdateCheckFailedDetail).replace("{error}", err)
            }
            Self::NoInstaller => tr(lang, TextKey::UpdateErrorNoInstaller).to_string(),
            Self::UntrustedUrl => tr(lang, TextKey::UpdateErrorUntrustedUrl).to_string(),
            Self::UntrustedRedirect => tr(lang, TextKey::UpdateErrorUntrustedRedirect).to_string(),
            Self::Cancelled => tr(lang, TextKey::UpdateDownloadCancelled).to_string(),
            Self::ChecksumMismatch => tr(lang, TextKey::UpdateErrorChecksumMismatch).to_string(),
            Self::InstallerMissing => tr(lang, TextKey::UpdateErrorInstallerMissing).to_string(),
            Self::LaunchFailed(err) => {
                tr(lang, TextKey::UpdateErrorLaunchFailed).replace("{error}", err)
            }
            Self::Io(err) => err.clone(),
        }
    }
}

pub(crate) struct HttpResponse {
    pub status: u16,
    pub final_url: String,
    pub content_length: Option<u64>,
    pub body: Box<dyn Read>,
}

pub(crate) trait HttpTransport {
    fn get(
        &self,
        url: &str,
        accept: &str,
        timeout: Duration,
        streaming: bool,
    ) -> Result<HttpResponse, String>;
}

pub(crate) struct DefaultHttpTransport;

impl HttpTransport for DefaultHttpTransport {
    #[cfg(windows)]
    fn get(
        &self,
        url: &str,
        accept: &str,
        timeout: Duration,
        streaming: bool,
    ) -> Result<HttpResponse, String> {
        use ureq::ResponseExt;
        use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

        let tls = TlsConfig::builder()
            .provider(TlsProvider::NativeTls)
            .root_certs(RootCerts::PlatformVerifier)
            .build();

        let mut cfg = ureq::config::Config::builder()
            .http_status_as_error(false)
            .tls_config(tls);

        cfg = if streaming {
            cfg.timeout_connect(Some(timeout))
                .timeout_recv_response(Some(timeout))
                .timeout_per_read(Some(timeout))
        } else {
            cfg.timeout_global(Some(timeout))
        };

        let agent = ureq::Agent::new_with_config(cfg.build());
        let user_agent = format!("Whiskers/{APP_VERSION}");
        let resp = agent
            .get(url)
            .header("Accept", accept)
            .header("User-Agent", &user_agent)
            .call()
            .map_err(|e| e.to_string())?;

        let status = resp.status().as_u16();
        let final_url = resp.get_uri().to_string();
        let content_length = resp.body().content_length();
        let reader = resp.into_body().into_reader();

        Ok(HttpResponse {
            status,
            final_url,
            content_length,
            body: Box::new(reader),
        })
    }

    #[cfg(not(windows))]
    fn get(
        &self,
        _url: &str,
        _accept: &str,
        _timeout: Duration,
        _streaming: bool,
    ) -> Result<HttpResponse, String> {
        Err("Windows updater is only supported on Windows.".to_string())
    }
}

#[derive(Debug, Deserialize)]
struct GitHubReleasePayload {
    #[serde(default)]
    tag_name: Option<String>,
    #[serde(default)]
    html_url: Option<String>,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    assets: Option<Vec<ReleaseAsset>>,
}

fn read_limited_string(reader: Box<dyn Read>, max_bytes: u64) -> Result<String, String> {
    let mut buf = Vec::new();
    reader
        .take(max_bytes)
        .read_to_end(&mut buf)
        .map_err(|e| e.to_string())?;
    Ok(String::from_utf8_lossy(&buf).into_owned())
}

fn fetch_checksum(
    transport: &dyn HttpTransport,
    checksum_url: &str,
    installer_name: &str,
    timeout: Duration,
    allow_any_host: bool,
) -> Option<String> {
    if !allow_any_host && !is_allowed_download_url(checksum_url) {
        return None;
    }
    match transport.get(checksum_url, "text/plain, */*", timeout, false) {
        Ok(resp) if (200..300).contains(&resp.status) => {
            if !allow_any_host && !resp.final_url.is_empty() && !is_allowed_download_url(&resp.final_url) {
                return None;
            }
            match read_limited_string(resp.body, CHECKSUM_MAX_BYTES) {
                Ok(text) => parse_sha256sums(&text, installer_name),
                Err(err) => {
                    tracing::warn!("Could not read SHA-256 checksum from {checksum_url}: {err}");
                    None
                }
            }
        }
        Ok(resp) => {
            tracing::warn!(
                "SHA-256 checksum request to {checksum_url} returned HTTP {}",
                resp.status
            );
            None
        }
        Err(err) => {
            tracing::warn!("Could not fetch SHA-256 checksum from {checksum_url}: {err}");
            None
        }
    }
}

pub fn check_for_updates(current_version: &str) -> UpdateCheckResult {
    let env_url = std::env::var("WHISKERS_UPDATE_API_URL")
        .ok()
        .filter(|s| !s.trim().is_empty());
    check_for_updates_with(
        &DefaultHttpTransport,
        current_version,
        env_url.as_deref(),
        API_TIMEOUT,
        None,
    )
}

pub(crate) fn check_for_updates_with(
    transport: &dyn HttpTransport,
    current_version: &str,
    api_url: Option<&str>,
    timeout: Duration,
    installed_override: Option<bool>,
) -> UpdateCheckResult {
    let target_url = api_url.unwrap_or(RELEASES_LATEST_URL);
    let allow_any_host = api_url.is_some();

    let resp = match transport.get(target_url, "application/vnd.github+json", timeout, false) {
        Ok(resp) => resp,
        Err(err) => {
            return UpdateCheckResult {
                status: UpdateCheckStatus::Error(UpdateError::CheckFailed(err)),
                current_version: current_version.to_string(),
            };
        }
    };

    if resp.status == 404 {
        return UpdateCheckResult {
            status: UpdateCheckStatus::UpToDate,
            current_version: current_version.to_string(),
        };
    }
    if resp.status == 403 || resp.status == 429 {
        return UpdateCheckResult {
            status: UpdateCheckStatus::Error(UpdateError::RateLimit),
            current_version: current_version.to_string(),
        };
    }
    if !(200..300).contains(&resp.status) {
        return UpdateCheckResult {
            status: UpdateCheckStatus::Error(UpdateError::HttpStatus(resp.status)),
            current_version: current_version.to_string(),
        };
    }

    let raw_json = match read_limited_string(resp.body, API_MAX_BYTES) {
        Ok(text) => text,
        Err(err) => {
            return UpdateCheckResult {
                status: UpdateCheckStatus::Error(UpdateError::CheckFailed(err)),
                current_version: current_version.to_string(),
            };
        }
    };

    let parsed_val = match serde_json::from_str::<serde_json::Value>(&raw_json) {
        Ok(v) if v.is_object() => v,
        _ => {
            return UpdateCheckResult {
                status: UpdateCheckStatus::Error(UpdateError::InvalidData),
                current_version: current_version.to_string(),
            };
        }
    };

    let payload: GitHubReleasePayload = match serde_json::from_value(parsed_val) {
        Ok(p) => p,
        Err(_) => {
            return UpdateCheckResult {
                status: UpdateCheckStatus::Error(UpdateError::InvalidData),
                current_version: current_version.to_string(),
            };
        }
    };

    let tag_name = payload.tag_name.unwrap_or_default().trim().to_string();
    let latest_version = normalize_version(&tag_name);
    if latest_version.is_empty() || !is_newer_version(&latest_version, current_version) {
        return UpdateCheckResult {
            status: UpdateCheckStatus::UpToDate,
            current_version: current_version.to_string(),
        };
    }

    let mut release_url = payload
        .html_url
        .unwrap_or_else(|| RELEASES_PAGE_URL.to_string())
        .trim()
        .to_string();
    if release_url.is_empty() || (!allow_any_host && !is_allowed_download_url(&release_url)) {
        release_url = RELEASES_PAGE_URL.to_string();
    }

    let release_notes = payload.body.unwrap_or_default().trim().to_string();
    let assets = payload.assets.unwrap_or_default();
    let (installer_asset, checksum_asset) = select_release_assets(&assets);

    let mut installer_url: Option<String> = None;
    let mut installer_name: Option<String> = None;
    let mut installer_size: Option<u64> = None;
    let mut checksum_url: Option<String> = None;
    let mut sha256: Option<String> = None;

    if let Some(asset) = installer_asset {
        let candidate_url = asset.browser_download_url.trim();
        if allow_any_host || is_allowed_download_url(candidate_url) {
            installer_url = Some(candidate_url.to_string());
            let safe_name = Path::new(asset.name.trim())
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| "Whiskers-setup.exe".to_string());
            installer_name = Some(safe_name);
            installer_size = asset.size.filter(|&s| s > 0);
        }
    }

    let installed = installed_override.unwrap_or_else(is_installed_windows_app);
    if let (Some(cs_asset), Some(inst_name)) = (checksum_asset, installer_name.as_deref()) {
        let candidate_checksum = cs_asset.browser_download_url.trim();
        if allow_any_host || is_allowed_download_url(candidate_checksum) {
            checksum_url = Some(candidate_checksum.to_string());
            if installed {
                sha256 = fetch_checksum(
                    transport,
                    candidate_checksum,
                    inst_name,
                    timeout,
                    allow_any_host,
                );
            }
        }
    }

    let can_auto_install = installer_url.is_some() && installed;
    let update_info = UpdateInfo {
        version: latest_version,
        tag_name,
        release_url,
        release_notes,
        installer_url,
        installer_name,
        installer_size,
        checksum_url,
        sha256,
        can_auto_install,
    };

    UpdateCheckResult {
        status: UpdateCheckStatus::UpdateAvailable(update_info),
        current_version: current_version.to_string(),
    }
}

pub fn download_installer(
    update: &UpdateInfo,
    on_progress: &mut dyn FnMut(u64, Option<u64>),
    cancel_flag: &AtomicBool,
) -> Result<PathBuf, UpdateError> {
    let allow_any_host = std::env::var("WHISKERS_UPDATE_API_URL")
        .ok()
        .is_some_and(|s| !s.trim().is_empty());
    download_installer_with(
        &DefaultHttpTransport,
        update,
        on_progress,
        cancel_flag,
        None,
        DOWNLOAD_TIMEOUT,
        allow_any_host,
    )
}

pub(crate) fn download_installer_with(
    transport: &dyn HttpTransport,
    update: &UpdateInfo,
    on_progress: &mut dyn FnMut(u64, Option<u64>),
    cancel_flag: &AtomicBool,
    dest_dir: Option<&Path>,
    timeout: Duration,
    allow_any_host: bool,
) -> Result<PathBuf, UpdateError> {
    let Some(installer_url) = update.installer_url.as_deref() else {
        return Err(UpdateError::NoInstaller);
    };
    if !allow_any_host && !is_allowed_download_url(installer_url) {
        return Err(UpdateError::UntrustedUrl);
    }
    if cancel_flag.load(Ordering::Relaxed) {
        return Err(UpdateError::Cancelled);
    }

    let target_dir = dest_dir
        .map(Path::to_path_buf)
        .unwrap_or_else(get_update_temp_dir);
    std::fs::create_dir_all(&target_dir).map_err(|e| UpdateError::Io(e.to_string()))?;

    let fallback_name = format!("Whiskers-{}-setup.exe", update.version);
    let safe_name = update
        .installer_name
        .as_deref()
        .and_then(|n| Path::new(n).file_name())
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|n| !n.is_empty())
        .unwrap_or(fallback_name);

    let final_path = target_dir.join(&safe_name);
    let part_path = target_dir.join(format!("{safe_name}.part"));

    let result = (|| -> Result<PathBuf, UpdateError> {
        let mut resp = transport
            .get(installer_url, "application/octet-stream", timeout, true)
            .map_err(UpdateError::Io)?;

        if !(200..300).contains(&resp.status) {
            return Err(UpdateError::HttpStatus(resp.status));
        }

        if !allow_any_host
            && !resp.final_url.is_empty()
            && !is_allowed_download_url(&resp.final_url)
        {
            return Err(UpdateError::UntrustedRedirect);
        }

        let total_size = resp
            .content_length
            .filter(|&n| n > 0)
            .or(update.installer_size);

        let mut out_file =
            File::create(&part_path).map_err(|e| UpdateError::Io(e.to_string()))?;
        let mut hasher = Sha256::new();
        let mut buf = vec![0u8; DOWNLOAD_CHUNK_SIZE];
        let mut downloaded: u64 = 0;
        let mut last_progress_time = Instant::now();
        let mut last_reported_bytes: u64 = 0;

        on_progress(0, total_size);

        loop {
            if cancel_flag.load(Ordering::Relaxed) {
                return Err(UpdateError::Cancelled);
            }
            let n = resp
                .body
                .read(&mut buf)
                .map_err(|e| UpdateError::Io(e.to_string()))?;
            if n == 0 {
                break;
            }
            let chunk = &buf[..n];
            out_file
                .write_all(chunk)
                .map_err(|e| UpdateError::Io(e.to_string()))?;
            hasher.update(chunk);
            downloaded += n as u64;

            let now = Instant::now();
            if now.duration_since(last_progress_time) >= PROGRESS_MIN_INTERVAL {
                on_progress(downloaded, total_size);
                last_progress_time = now;
                last_reported_bytes = downloaded;
            }
        }

        out_file
            .flush()
            .map_err(|e| UpdateError::Io(e.to_string()))?;
        drop(out_file);

        if downloaded != last_reported_bytes {
            on_progress(downloaded, total_size);
        }

        if let Some(expected_sha) = update.sha256.as_deref() {
            let actual_digest = hex_lower(&hasher.finalize());
            if actual_digest != expected_sha.to_ascii_lowercase() {
                return Err(UpdateError::ChecksumMismatch);
            }
        }

        std::fs::rename(&part_path, &final_path).map_err(|e| UpdateError::Io(e.to_string()))?;
        Ok(final_path.clone())
    })();

    if result.is_err() {
        let _ = std::fs::remove_file(&part_path);
    }
    result
}

fn hex_lower(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

pub fn launch_installer(installer_path: &Path) -> Result<(), UpdateError> {
    if !installer_path.is_file() {
        return Err(UpdateError::InstallerMissing);
    }

    let args = ["/noninteractive", "/launch", "/force"];
    if std::env::var("WHISKERS_DRY_RUN_INSTALLER").as_deref() == Ok("1") {
        tracing::info!(
            "[UPDATER DRY-RUN] Would launch installer: {} {:?}",
            installer_path.display(),
            args
        );
        return Ok(());
    }

    let mut cmd = Command::new(installer_path);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        cmd.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
    }

    cmd.spawn()
        .map(|_| ())
        .map_err(|e| UpdateError::LaunchFailed(e.to_string()))
}
