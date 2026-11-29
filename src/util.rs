use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use windows_sys::core::GUID;
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::UI::Shell::{
    FOLDERID_CommonStartMenu, FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads,
    FOLDERID_LocalAppData, FOLDERID_ProgramData, FOLDERID_ProgramFiles, FOLDERID_ProgramFilesX86,
    FOLDERID_Public, FOLDERID_RoamingAppData, FOLDERID_StartMenu, FOLDERID_Profile,
    SHGetKnownFolderPath,
};

pub const APP_DIR_NAME: &str = "Prune";

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn from_wide(ptr: *const u16) -> String {
    if ptr.is_null() {
        return String::new();
    }
    unsafe {
        let mut len = 0usize;
        while *ptr.add(len) != 0 {
            len += 1;
        }
        OsString::from_wide(std::slice::from_raw_parts(ptr, len))
            .to_string_lossy()
            .into_owned()
    }
}

pub fn known_folder(fid: &GUID) -> Option<PathBuf> {
    unsafe {
        let mut p: *mut u16 = std::ptr::null_mut();
        let hr = SHGetKnownFolderPath(fid, 0, std::ptr::null_mut(), &mut p);
        let path = if hr >= 0 && !p.is_null() {
            let s = from_wide(p);
            CoTaskMemFree(p as *const _);
            Some(PathBuf::from(s))
        } else {
            None
        };
        path
    }
}

macro_rules! dir_fn {
    ($name:ident, $fid:ident) => {
        pub fn $name() -> Option<PathBuf> {
            static CELL: OnceLock<Option<PathBuf>> = OnceLock::new();
            CELL.get_or_init(|| known_folder(&$fid)).clone()
        }
    };
}

dir_fn!(roaming_appdata, FOLDERID_RoamingAppData);
dir_fn!(local_appdata, FOLDERID_LocalAppData);
dir_fn!(program_data, FOLDERID_ProgramData);
dir_fn!(program_files, FOLDERID_ProgramFiles);
dir_fn!(program_files_x86, FOLDERID_ProgramFilesX86);
dir_fn!(user_profile, FOLDERID_Profile);
dir_fn!(documents, FOLDERID_Documents);
dir_fn!(desktop, FOLDERID_Desktop);
dir_fn!(downloads, FOLDERID_Downloads);
dir_fn!(start_menu, FOLDERID_StartMenu);
dir_fn!(common_start_menu, FOLDERID_CommonStartMenu);
dir_fn!(public_dir, FOLDERID_Public);

pub fn system_root() -> PathBuf {
    std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("C:\\Windows"))
}

pub fn expand_env(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let bytes: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == '%' {
            if let Some(end) = bytes[i + 1..].iter().position(|c| *c == '%') {
                let name: String = bytes[i + 1..i + 1 + end].iter().collect();
                if !name.is_empty() {
                    if let Some(v) = std::env::var_os(&name) {
                        out.push_str(&v.to_string_lossy());
                        i += end + 2;
                        continue;
                    }
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    out
}

pub fn normalize(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

pub fn human_size(bytes: u64) -> String {
    const K: f64 = 1024.0;
    let b = bytes as f64;
    if bytes == 0 {
        "0 B".into()
    } else if b < K {
        format!("{} B", bytes)
    } else if b < K * K {
        format!("{:.0} KB", b / K)
    } else if b < K * K * K {
        format!("{:.1} MB", b / (K * K))
    } else {
        format!("{:.2} GB", b / (K * K * K))
    }
}

pub fn timestamp() -> String {
    let t = local_now();
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        t.0, t.1, t.2, t.3, t.4, t.5
    )
}

pub fn stamp_for_path() -> String {
    let t = local_now();
    format!(
        "{:04}{:02}{:02}-{:02}{:02}{:02}-{:03}",
        t.0, t.1, t.2, t.3, t.4, t.5, t.6
    )
}

/// Local wall-clock time: UTC from std, converted by Windows so daylight
/// saving is handled correctly.
fn local_now() -> (u16, u16, u16, u16, u16, u16, u16) {
    use windows_sys::Win32::Foundation::SYSTEMTIME;
    use windows_sys::Win32::System::Time::SystemTimeToTzSpecificLocalTime;

    let d = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    let secs = d.as_secs() as i64;
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let (y, mo, da) = civil_from_days(days);
    let utc = SYSTEMTIME {
        wYear: y as u16,
        wMonth: mo as u16,
        wDayOfWeek: 0,
        wDay: da as u16,
        wHour: (rem / 3600) as u16,
        wMinute: ((rem % 3600) / 60) as u16,
        wSecond: (rem % 60) as u16,
        wMilliseconds: d.subsec_millis() as u16,
    };
    let mut local: SYSTEMTIME = unsafe { std::mem::zeroed() };
    let ok = unsafe { SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc, &mut local) };
    if ok == 0 {
        return (
            utc.wYear, utc.wMonth, utc.wDay, utc.wHour, utc.wMinute, utc.wSecond,
            utc.wMilliseconds,
        );
    }
    (
        local.wYear,
        local.wMonth,
        local.wDay,
        local.wHour,
        local.wMinute,
        local.wSecond,
        local.wMilliseconds,
    )
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

pub fn data_dir() -> PathBuf {
    local_appdata()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(APP_DIR_NAME)
}

pub fn quarantine_dir() -> PathBuf {
    data_dir().join("quarantine")
}

pub fn journal_dir() -> PathBuf {
    data_dir().join("journal")
}

pub fn ensure_dir(p: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(p)
}

pub fn file_name_of(p: &Path) -> String {
    p.file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Case-insensitive path comparison on Windows.
pub fn same_path(a: &Path, b: &Path) -> bool {
    a.to_string_lossy()
        .trim_end_matches('\\')
        .eq_ignore_ascii_case(b.to_string_lossy().trim_end_matches('\\'))
}

pub fn is_under(child: &Path, parent: &Path) -> bool {
    let c = child.to_string_lossy().to_lowercase();
    let p = parent
        .to_string_lossy()
        .trim_end_matches('\\')
        .to_lowercase();
    c.starts_with(&(p + "\\"))
}

/// Bounded recursive size, so a huge folder never stalls the UI for long.
pub fn dir_size(path: &Path, max_entries: usize) -> u64 {
    fn walk(p: &Path, total: &mut u64, seen: &mut usize, max: usize) {
        if *seen > max {
            return;
        }
        let rd = match std::fs::read_dir(p) {
            Ok(r) => r,
            Err(_) => return,
        };
        for e in rd.flatten() {
            *seen += 1;
            if *seen > max {
                return;
            }
            let md = match e.metadata() {
                Ok(m) => m,
                Err(_) => continue,
            };
            if md.is_dir() {
                walk(&e.path(), total, seen, max);
            } else {
                *total += md.len();
            }
        }
    }
    let mut total = 0;
    let mut seen = 0;
    walk(path, &mut total, &mut seen, max_entries);
    total
}

pub fn wide_str(s: &str) -> Vec<u16> {
    wide(s)
}

pub fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else if max <= 1 {
        String::new()
    } else {
        let mut out: String = s.chars().take(max - 1).collect();
        out.push('…');
        out
    }
}
