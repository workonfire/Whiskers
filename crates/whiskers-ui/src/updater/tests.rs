use std::collections::HashMap;
use std::io::Cursor;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use sha2::{Digest, Sha256};
use whiskers_core::Language;

use super::core::{
    HttpResponse, HttpTransport, UpdateCheckStatus, UpdateError, UpdateInfo,
    check_for_updates_with, download_installer_with,
};
use super::settings::{
    UpdateSettings, load_update_settings_from_path, save_update_settings_to_path,
};
use super::utils::{
    ReleaseAsset, cleanup_temp_updates, format_size, is_allowed_download_url, is_newer_version,
    normalize_version, normalize_win_path_str, parse_semver, parse_sha256sums,
    select_release_assets,
};

struct MockResponseSpec {
    status: u16,
    final_url: String,
    body: Vec<u8>,
}

struct MockTransport {
    routes: HashMap<String, MockResponseSpec>,
}

impl MockTransport {
    fn new() -> Self {
        Self {
            routes: HashMap::new(),
        }
    }

    fn insert(
        &mut self,
        url: &str,
        status: u16,
        final_url: &str,
        body: impl Into<Vec<u8>>,
    ) {
        self.routes.insert(
            url.to_string(),
            MockResponseSpec {
                status,
                final_url: final_url.to_string(),
                body: body.into(),
            },
        );
    }
}

impl HttpTransport for MockTransport {
    fn get(
        &self,
        url: &str,
        _accept: &str,
        _timeout: Duration,
        _streaming: bool,
    ) -> Result<HttpResponse, String> {
        let Some(spec) = self.routes.get(url) else {
            return Err(format!("unexpected URL: {url}"));
        };
        let len = spec.body.len() as u64;
        Ok(HttpResponse {
            status: spec.status,
            final_url: spec.final_url.clone(),
            content_length: Some(len),
            body: Box::new(Cursor::new(spec.body.clone())),
        })
    }
}

fn unique_temp_dir(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "whiskers_updater_test_{label}_{}_{nanos}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn sha256_hex(data: &[u8]) -> String {
    let digest = Sha256::digest(data);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn semver_parsing_and_ordering() {
    assert_eq!(normalize_version("  v1.2.3 "), "1.2.3");
    assert_eq!(normalize_version("V0.2.0-rc.1"), "0.2.0-rc.1");

    assert!(is_newer_version("1.2.0", "1.1.9"));
    assert!(is_newer_version("v1.2.0", "1.2.0-rc.1"));
    assert!(is_newer_version("1.2.0-rc.1", "1.2.0-beta.2"));
    assert!(is_newer_version("1.2.0-beta.10", "1.2.0-beta.2"));
    assert!(is_newer_version("1.2.0-alpha.a", "1.2.0-alpha.1"));
    assert!(!is_newer_version("1.2.0", "1.2.0"));
    assert!(!is_newer_version("1.2.0+build.5", "1.2.0"));
    assert!(!is_newer_version("0.1.0", "0.2.0"));
    assert!(parse_semver("not-a-version").is_none());
    assert!(parse_semver("1.2.3.4").is_none());
}

#[test]
fn allowed_download_urls() {
    assert!(is_allowed_download_url(
        "https://github.com/workonfire/Whiskers/releases/download/v0.2.0/Whiskers-0.2.0-windows-x86_64-setup.exe"
    ));
    assert!(is_allowed_download_url(
        "https://api.github.com/repos/workonfire/Whiskers/releases/latest"
    ));
    assert!(is_allowed_download_url(
        "https://objects.githubusercontent.com/github-production-release-asset/foo"
    ));
    assert!(is_allowed_download_url(
        "https://release-assets.githubusercontent.com/bar"
    ));
    assert!(is_allowed_download_url(
        "https://cdn.githubusercontent.com/baz"
    ));

    assert!(!is_allowed_download_url("http://github.com/workonfire/Whiskers"));
    assert!(!is_allowed_download_url("https://evil.example.com/setup.exe"));
    assert!(!is_allowed_download_url("https://evilgithubusercontent.com/setup.exe"));
    assert!(!is_allowed_download_url("https://github.com@evil.example.com/setup.exe"));
    assert!(!is_allowed_download_url("not a url"));
}

#[test]
fn win_path_normalization_strips_verbatim_prefix() {
    assert_eq!(
        normalize_win_path_str(r"\\?\C:\Users\Alice\AppData\Local\Whiskers\"),
        r"c:\users\alice\appdata\local\whiskers"
    );
    assert_eq!(
        normalize_win_path_str("C:/Users/Alice/AppData/Local/Whiskers"),
        r"c:\users\alice\appdata\local\whiskers"
    );
}

#[test]
fn release_asset_selection_prefers_setup_and_sha256sums() {
    let assets = vec![
        ReleaseAsset {
            name: "Whiskers-0.2.0-windows-x86_64-portable.zip".into(),
            browser_download_url: "https://github.com/workonfire/Whiskers/releases/download/v0.2.0/portable.zip".into(),
            size: Some(1000),
        },
        ReleaseAsset {
            name: "Whiskers-0.2.0-installer.exe".into(),
            browser_download_url: "https://github.com/workonfire/Whiskers/releases/download/v0.2.0/installer.exe".into(),
            size: Some(2000),
        },
        ReleaseAsset {
            name: "Whiskers-0.2.0-windows-x86_64-setup.exe".into(),
            browser_download_url: "https://github.com/workonfire/Whiskers/releases/download/v0.2.0/setup.exe".into(),
            size: Some(3000),
        },
        ReleaseAsset {
            name: "SHA256SUMS.txt".into(),
            browser_download_url: "https://github.com/workonfire/Whiskers/releases/download/v0.2.0/SHA256SUMS.txt".into(),
            size: Some(128),
        },
    ];

    let (inst, sum) = select_release_assets(&assets);
    assert_eq!(
        inst.unwrap().name,
        "Whiskers-0.2.0-windows-x86_64-setup.exe"
    );
    assert_eq!(sum.unwrap().name, "SHA256SUMS.txt");
}

#[test]
fn sha256sums_parsing() {
    let hash_a = "a".repeat(64);
    let hash_b = "B".repeat(64);
    let multi = format!(
        "# release checksums\n{hash_a}  Whiskers-0.2.0-portable.zip\n{hash_b} *dir/Whiskers-0.2.0-setup.exe\n"
    );
    assert_eq!(
        parse_sha256sums(&multi, "Whiskers-0.2.0-setup.exe").as_deref(),
        Some("b".repeat(64).as_str())
    );
    assert_eq!(
        parse_sha256sums(&format!("{hash_a}\n"), "anything.exe").as_deref(),
        Some(hash_a.as_str())
    );
    assert!(parse_sha256sums("not-a-hash  setup.exe\n", "setup.exe").is_none());
}

#[test]
fn size_formatting() {
    assert_eq!(format_size(512), "512 B");
    assert_eq!(format_size(1536), "1.5 KB");
    assert_eq!(format_size(5 * 1024 * 1024), "5.0 MB");
}

#[test]
fn update_settings_roundtrip_and_sanitization() {
    let dir = unique_temp_dir("settings");
    let path = dir.join("updater.json");

    // Missing file yields defaults.
    assert_eq!(
        load_update_settings_from_path(&path),
        UpdateSettings {
            auto_check_updates: true,
            skipped_version: None,
        }
    );

    let custom = UpdateSettings {
        auto_check_updates: false,
        skipped_version: Some("  0.2.0  ".into()),
    };
    save_update_settings_to_path(&path, &custom).unwrap();
    assert_eq!(
        load_update_settings_from_path(&path),
        UpdateSettings {
            auto_check_updates: false,
            skipped_version: Some("0.2.0".into()),
        }
    );

    let cleared = UpdateSettings {
        auto_check_updates: true,
        skipped_version: Some("   ".into()),
    };
    save_update_settings_to_path(&path, &cleared).unwrap();
    assert_eq!(
        load_update_settings_from_path(&path),
        UpdateSettings {
            auto_check_updates: true,
            skipped_version: None,
        }
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn cleanup_temp_updates_removes_files_only() {
    let dir = unique_temp_dir("cleanup");
    let file = dir.join("old-setup.exe");
    let subdir = dir.join("nested");
    std::fs::write(&file, b"payload").unwrap();
    std::fs::create_dir_all(&subdir).unwrap();

    cleanup_temp_updates(Some(&dir));
    assert!(!file.exists());
    assert!(subdir.is_dir());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn check_for_updates_handles_statuses_and_checksums() {
    let api_url = "https://api.github.com/repos/workonfire/Whiskers/releases/latest";
    let setup_url = "https://github.com/workonfire/Whiskers/releases/download/v0.2.0/Whiskers-0.2.0-windows-x86_64-setup.exe";
    let sum_url = "https://github.com/workonfire/Whiskers/releases/download/v0.2.0/SHA256SUMS.txt";
    let digest = "0123456789abcdef".repeat(4);

    // 404 -> UpToDate
    let mut t404 = MockTransport::new();
    t404.insert(api_url, 404, api_url, b"{}");
    let res = check_for_updates_with(&t404, "0.1.0", None, Duration::from_secs(5), Some(true));
    assert_eq!(res.status, UpdateCheckStatus::UpToDate);

    // 429 -> RateLimit
    let mut t429 = MockTransport::new();
    t429.insert(api_url, 429, api_url, b"{}");
    let res = check_for_updates_with(&t429, "0.1.0", None, Duration::from_secs(5), Some(true));
    assert_eq!(res.status, UpdateCheckStatus::Error(UpdateError::RateLimit));

    // Update available (installed vs portable)
    let release_json = format!(
        r#"{{
            "tag_name": "v0.2.0",
            "html_url": "https://github.com/workonfire/Whiskers/releases/tag/v0.2.0",
            "body": "Bug fixes and improvements",
            "assets": [
                {{
                    "name": "Whiskers-0.2.0-windows-x86_64-setup.exe",
                    "browser_download_url": "{setup_url}",
                    "size": 12345
                }},
                {{
                    "name": "SHA256SUMS.txt",
                    "browser_download_url": "{sum_url}",
                    "size": 99
                }}
            ]
        }}"#
    );
    let mut t_ok = MockTransport::new();
    t_ok.insert(api_url, 200, api_url, release_json.as_bytes());
    t_ok.insert(
        sum_url,
        200,
        sum_url,
        format!("{digest}  Whiskers-0.2.0-windows-x86_64-setup.exe\n").as_bytes(),
    );

    let installed_res =
        check_for_updates_with(&t_ok, "0.1.0", None, Duration::from_secs(5), Some(true));
    match installed_res.status {
        UpdateCheckStatus::UpdateAvailable(info) => {
            assert_eq!(info.version, "0.2.0");
            assert!(info.can_auto_install);
            assert_eq!(info.sha256.as_deref(), Some(digest.as_str()));
            assert_eq!(info.release_notes, "Bug fixes and improvements");
        }
        other => panic!("expected UpdateAvailable, got {other:?}"),
    }

    let portable_res =
        check_for_updates_with(&t_ok, "0.1.0", None, Duration::from_secs(5), Some(false));
    match portable_res.status {
        UpdateCheckStatus::UpdateAvailable(info) => {
            assert!(!info.can_auto_install);
            assert!(info.sha256.is_none());
        }
        other => panic!("expected UpdateAvailable, got {other:?}"),
    }

    // Same version -> UpToDate
    let same_res =
        check_for_updates_with(&t_ok, "0.2.0", None, Duration::from_secs(5), Some(true));
    assert_eq!(same_res.status, UpdateCheckStatus::UpToDate);
}

#[test]
fn download_installer_verifies_checksum_redirects_and_cancellation() {
    let dir = unique_temp_dir("download");
    let payload = b"fake-windows-installer-bytes".to_vec();
    let good_sha = sha256_hex(&payload);
    let setup_url =
        "https://github.com/workonfire/Whiskers/releases/download/v0.2.0/Whiskers-0.2.0-setup.exe";
    let final_url = "https://objects.githubusercontent.com/assets/Whiskers-0.2.0-setup.exe";

    let mut transport = MockTransport::new();
    transport.insert(setup_url, 200, final_url, payload.clone());

    let mut info = UpdateInfo {
        version: "0.2.0".into(),
        tag_name: "v0.2.0".into(),
        release_url: "https://github.com/workonfire/Whiskers/releases/tag/v0.2.0".into(),
        release_notes: String::new(),
        installer_url: Some(setup_url.into()),
        installer_name: Some("Whiskers-0.2.0-setup.exe".into()),
        installer_size: Some(payload.len() as u64),
        checksum_url: None,
        sha256: Some(good_sha),
        can_auto_install: true,
    };

    // Success + progress callback
    let cancel = AtomicBool::new(false);
    let mut progress_points = Vec::new();
    let out_path = download_installer_with(
        &transport,
        &info,
        &mut |done, total| progress_points.push((done, total)),
        &cancel,
        Some(&dir),
        Duration::from_secs(5),
        false,
    )
    .expect("download should succeed");
    assert_eq!(std::fs::read(&out_path).unwrap(), payload);
    assert_eq!(progress_points.first(), Some(&(0, Some(payload.len() as u64))));
    assert_eq!(
        progress_points.last(),
        Some(&(payload.len() as u64, Some(payload.len() as u64)))
    );

    // Checksum mismatch removes .part file
    info.sha256 = Some("f".repeat(64));
    let err = download_installer_with(
        &transport,
        &info,
        &mut |_, _| {},
        &cancel,
        Some(&dir),
        Duration::from_secs(5),
        false,
    )
    .unwrap_err();
    assert_eq!(err, UpdateError::ChecksumMismatch);
    assert!(!dir.join("Whiskers-0.2.0-setup.exe.part").exists());

    // Untrusted redirect rejected
    let mut bad_redirect = MockTransport::new();
    bad_redirect.insert(setup_url, 200, "https://evil.example.com/setup.exe", payload);
    info.sha256 = None;
    let err = download_installer_with(
        &bad_redirect,
        &info,
        &mut |_, _| {},
        &cancel,
        Some(&dir),
        Duration::from_secs(5),
        false,
    )
    .unwrap_err();
    assert_eq!(err, UpdateError::UntrustedRedirect);

    // Cancellation
    cancel.store(true, Ordering::Relaxed);
    let err = download_installer_with(
        &transport,
        &info,
        &mut |_, _| {},
        &cancel,
        Some(&dir),
        Duration::from_secs(5),
        false,
    )
    .unwrap_err();
    assert_eq!(err, UpdateError::Cancelled);

    // Localized error check (EN + PL)
    let pl = Language::from_code("pl").unwrap();
    assert!(UpdateError::RateLimit.localized(Language::EN).contains("rate limit"));
    assert!(UpdateError::RateLimit.localized(pl).contains("limit zapytań"));

    let _ = std::fs::remove_dir_all(&dir);
}
