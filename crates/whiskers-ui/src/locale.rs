use std::process::Command;
use std::sync::{Mutex, OnceLock};

use gtk4::glib;
use whiskers_core::Language;

static ORIGINAL_LANGUAGE_ENV: OnceLock<Option<String>> = OnceLock::new();
static APPLIED_LANGUAGE: Mutex<Option<Language>> = Mutex::new(None);

/// Captures the operating system's original locale/language before any in-process
/// GTK/Libadwaita language overrides are applied.
pub(crate) fn init() {
    let _ = whiskers_core::system_language();
    let _ = ORIGINAL_LANGUAGE_ENV.get_or_init(|| std::env::var("LANGUAGE").ok());
}

/// Restores the original `LANGUAGE` environment variable on a child `Command`
/// (e.g. when launching `whiskers-pet`) so it does not inherit `whiskers-ui`'s
/// GTK/Libadwaita override.
pub(crate) fn restore_original_env(cmd: &mut Command) {
    init();
    match ORIGINAL_LANGUAGE_ENV.get().and_then(Option::as_deref) {
        Some(val) => {
            cmd.env("LANGUAGE", val);
        }
        None => {
            cmd.env_remove("LANGUAGE");
        }
    }
}

/// Returns the GNU gettext `LANGUAGE` priority list for `lang`, ending with `:C`
/// so untranslated lookups fall back to English rather than leaking an unrelated
/// system `LC_MESSAGES` locale.
pub(crate) fn gtk_language_env_value(lang: Language) -> &'static str {
    lang.gettext_language()
}

/// Synchronizes GTK4 / Libadwaita's gettext locale with Whiskers' active [`Language`],
/// so built-in dialogs such as `adw::AboutDialog` render in the selected language.
pub(crate) fn apply_gtk_language(lang: Language) {
    init();
    if let Ok(mut applied) = APPLIED_LANGUAGE.lock() {
        if *applied == Some(lang) {
            return;
        }
        *applied = Some(lang);
    }
    apply_gtk_language_now(lang);
}

/// Re-applies the active GTK/Libadwaita locale after `gtk_init()` / `adw::init()`
/// (which calls `setlocale(LC_ALL, "")` and could reset `LC_MESSAGES` to `"C"`
/// in minimal environments).
pub(crate) fn reapply_after_gtk_init(lang: Language) {
    init();
    if let Ok(mut applied) = APPLIED_LANGUAGE.lock() {
        *applied = Some(lang);
    }
    apply_gtk_language_now(lang);
}

fn apply_gtk_language_now(lang: Language) {
    let env_val = gtk_language_env_value(lang);
    // SAFETY: Called from the GTK main thread at startup and on user language switches;
    // background threads in `whiskers-ui` do not mutate process environment variables.
    unsafe {
        let _ = glib::setenv("LANGUAGE", env_val, true);
    }

    #[cfg(unix)]
    {
        ensure_non_c_lc_messages(lang);
        invalidate_gettext_cache();
    }

    #[cfg(windows)]
    {
        invalidate_windows_libintl_cache();
    }
}

#[cfg(unix)]
fn is_c_or_posix_locale_name(name: &str) -> bool {
    let lower = name.trim().to_ascii_lowercase();
    matches!(lower.as_str(), "" | "c" | "posix" | "c.utf-8" | "c.utf8")
}

#[cfg(unix)]
fn current_lc_messages() -> Option<String> {
    // SAFETY: Passing NULL to `setlocale` queries the current locale without modifying it.
    let ptr = unsafe { libc::setlocale(libc::LC_MESSAGES, std::ptr::null()) };
    if ptr.is_null() {
        return None;
    }
    // SAFETY: `setlocale` returns a valid NUL-terminated C string when non-null.
    let cstr = unsafe { std::ffi::CStr::from_ptr(ptr) };
    Some(cstr.to_string_lossy().into_owned())
}

/// GNU gettext ignores `LANGUAGE` whenever `LC_MESSAGES` is `"C"`, `"POSIX"`, or `"C.UTF-8"`.
/// If that is the case, switch `LC_MESSAGES` to an installed non-C UTF-8 locale so
/// `LANGUAGE` takes effect for `libadwaita` and `gtk40` catalogs.
#[cfg(unix)]
fn ensure_non_c_lc_messages(lang: Language) {
    if let Some(cur) = current_lc_messages()
        && !is_c_or_posix_locale_name(&cur)
    {
        return;
    }

    // First try initializing from the user's environment if `setlocale` has not run yet.
    // SAFETY: `c""` is a valid static NUL-terminated C string.
    unsafe {
        libc::setlocale(libc::LC_MESSAGES, c"".as_ptr());
    }
    if let Some(cur) = current_lc_messages()
        && !is_c_or_posix_locale_name(&cur)
    {
        return;
    }

    let mut candidates: Vec<std::ffi::CString> = Vec::new();
    for part in lang.gettext_language().split(':') {
        let trimmed = part.trim();
        if trimmed.contains('_') {
            if let Ok(c) = std::ffi::CString::new(format!("{trimmed}.UTF-8")) {
                candidates.push(c);
            }
            if let Ok(c) = std::ffi::CString::new(format!("{trimmed}.utf8")) {
                candidates.push(c);
            }
        }
    }
    for fallback in [
        "en_US.UTF-8",
        "en_US.utf8",
        "en_GB.UTF-8",
        "en_GB.utf8",
        "pl_PL.UTF-8",
        "pl_PL.utf8",
    ] {
        if let Ok(c) = std::ffi::CString::new(fallback) {
            candidates.push(c);
        }
    }

    for candidate in &candidates {
        // SAFETY: `candidate` is a valid NUL-terminated C string.
        let res = unsafe { libc::setlocale(libc::LC_MESSAGES, candidate.as_ptr()) };
        if !res.is_null() {
            break;
        }
    }
}

#[cfg(unix)]
fn invalidate_gettext_cache() {
    unsafe extern "C" {
        fn textdomain(domainname: *const libc::c_char) -> *mut libc::c_char;
        fn bind_textdomain_codeset(
            domainname: *const libc::c_char,
            codeset: *const libc::c_char,
        ) -> *mut libc::c_char;
    }

    // SAFETY: All pointers are static valid NUL-terminated C strings.
    // Ensuring UTF-8 codeset for GTK4 and Libadwaita prevents ASCII transliteration
    // (e.g. "Szczeg??y") if `LC_CTYPE` is still `"C"`.
    // Querying `textdomain(NULL)` and passing an owned copy back into `textdomain()`
    // bumps GNU gettext's `_nl_msg_cat_cntr` counter so subsequent `dgettext` lookups
    // pick up the new `LANGUAGE` value immediately.
    unsafe {
        let _ = bind_textdomain_codeset(c"libadwaita".as_ptr(), c"UTF-8".as_ptr());
        let _ = bind_textdomain_codeset(c"gtk40".as_ptr(), c"UTF-8".as_ptr());
        let current = textdomain(std::ptr::null());
        if !current.is_null() {
            let owned = std::ffi::CStr::from_ptr(current).to_owned();
            let _ = textdomain(owned.as_ptr());
        }
    }
}

/// On Windows, GTK4/Libadwaita uses GNU `libintl` loaded from `libintl-8.dll` (MSYS2)
/// or `intl-8.dll` / `intl.dll` (gvsbuild). Calling its `libintl_textdomain` / `textdomain`
/// dynamically bumps `_nl_msg_cat_cntr` without requiring a hard link-time DLL dependency.
#[cfg(windows)]
fn invalidate_windows_libintl_cache() {
    use std::ffi::{CStr, c_char, c_void};

    unsafe extern "system" {
        fn GetModuleHandleA(lp_module_name: *const c_char) -> *mut c_void;
        fn GetProcAddress(h_module: *mut c_void, lp_proc_name: *const c_char) -> *const c_void;
    }

    type TextdomainFn = unsafe extern "C" fn(*const c_char) -> *mut c_char;

    let dlls = [c"libintl-8.dll", c"intl-8.dll", c"intl.dll"];
    let symbols = [c"libintl_textdomain", c"textdomain"];

    for dll in dlls {
        // SAFETY: `dll` is a static NUL-terminated ASCII string; returns null if not loaded.
        let module = unsafe { GetModuleHandleA(dll.as_ptr()) };
        if module.is_null() {
            continue;
        }
        for sym in symbols {
            // SAFETY: `module` is a valid loaded HMODULE and `sym` is a static NUL-terminated name.
            let proc_addr = unsafe { GetProcAddress(module, sym.as_ptr()) };
            if !proc_addr.is_null() {
                // SAFETY: `libintl_textdomain` / `textdomain` has standard C signature `char* (*)(const char*)`.
                let func: TextdomainFn = unsafe { std::mem::transmute(proc_addr) };
                unsafe {
                    let current = func(std::ptr::null());
                    if !current.is_null() {
                        let owned = CStr::from_ptr(current).to_owned();
                        let _ = func(owned.as_ptr());
                    }
                }
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gtk_language_env_values_include_c_stop_fallback() {
        let pl = Language::from_code("pl").unwrap();
        assert_eq!(gtk_language_env_value(pl), "pl_PL:pl:C");
        assert_eq!(gtk_language_env_value(Language::EN), "en_US:en:C");
    }

    #[cfg(unix)]
    #[test]
    fn detects_c_and_posix_locale_names() {
        assert!(is_c_or_posix_locale_name(""));
        assert!(is_c_or_posix_locale_name("C"));
        assert!(is_c_or_posix_locale_name("POSIX"));
        assert!(is_c_or_posix_locale_name("C.UTF-8"));
        assert!(is_c_or_posix_locale_name("C.utf8"));
        assert!(!is_c_or_posix_locale_name("en_US.UTF-8"));
        assert!(!is_c_or_posix_locale_name("pl_PL.UTF-8"));
    }

    #[cfg(unix)]
    #[test]
    fn gettext_switches_libadwaita_catalog_between_pl_and_en() {
        unsafe extern "C" {
            fn dgettext(
                domainname: *const libc::c_char,
                msgid: *const libc::c_char,
            ) -> *const libc::c_char;
        }

        let pl = Language::from_code("pl").unwrap();
        let has_pl_mo =
            std::path::Path::new("/usr/share/locale/pl/LC_MESSAGES/libadwaita.mo").exists();

        apply_gtk_language(pl);
        let pl_details = unsafe {
            let ptr = dgettext(c"libadwaita".as_ptr(), c"Details".as_ptr());
            std::ffi::CStr::from_ptr(ptr).to_string_lossy().into_owned()
        };
        if has_pl_mo {
            assert_eq!(pl_details, "Szczegóły");
        }

        apply_gtk_language(Language::EN);
        let en_details = unsafe {
            let ptr = dgettext(c"libadwaita".as_ptr(), c"Details".as_ptr());
            std::ffi::CStr::from_ptr(ptr).to_string_lossy().into_owned()
        };
        assert_eq!(en_details, "Details");
    }
}
