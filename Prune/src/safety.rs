use crate::model::App;
use crate::util;
use std::path::{Path, PathBuf};

const USER_DATA_EXTS: &[&str] = &[
    "doc", "docx", "xls", "xlsx", "ppt", "pptx", "pdf", "txt", "rtf", "odt", "ods", "csv",
    "jpg", "jpeg", "png", "gif", "bmp", "heic", "mp4", "mov", "avi", "mkv", "mp3", "wav", "flac",
    "zip", "7z", "rar", "psd", "ai", "svg", "epub", "mobi",
];

pub fn protected_dirs() -> Vec<(PathBuf, &'static str)> {
    let mut v: Vec<(PathBuf, &'static str)> = Vec::new();
    let sys = util::system_root();
    v.push((sys.clone(), "the Windows folder"));
    v.push((sys.join("System32"), "Windows system files"));
    v.push((sys.join("SysWOW64"), "Windows system files"));
    v.push((sys.join("WinSxS"), "Windows component store"));
    v.push((sys.join("Installer"), "Windows installer cache"));
    v.push((PathBuf::from(r"C:\Program Files\Common Files"), "shared program files"));
    v.push((PathBuf::from(r"C:\Program Files\WindowsApps"), "Windows app storage"));
    if let Some(p) = util::program_files() {
        v.push((p, "the Program Files root"));
    }
    if let Some(p) = util::program_files_x86() {
        v.push((p, "the Program Files (x86) root"));
    }
    if let Some(p) = util::program_data() {
        v.push((p, "the ProgramData root"));
    }
    if let Some(p) = util::user_profile() {
        v.push((p, "your user profile root"));
    }
    if let Some(p) = util::local_appdata() {
        v.push((p, "the AppData\\Local root"));
    }
    if let Some(p) = util::roaming_appdata() {
        v.push((p, "the AppData\\Roaming root"));
    }
    for d in [
        util::documents(),
        util::desktop(),
        util::downloads(),
        util::public_dir(),
    ]
    .into_iter()
    .flatten()
    {
        v.push((d, "a personal folder"));
    }
    v
}

/// Returns why the path must not be deleted, if it is sensitive.
pub fn blocked(path: &Path, apps: &[App]) -> Option<String> {
    let raw = path.to_string_lossy();
    let trimmed = raw.trim_end_matches('\\');
    if trimmed.len() <= 2 || trimmed.ends_with(':') {
        return Some("a drive root".into());
    }
    if trimmed.contains("..") {
        return Some("an unnormalised path".into());
    }
    for (dir, why) in protected_dirs() {
        if util::same_path(Path::new(trimmed), &dir) {
            return Some(why.into());
        }
    }
    for app in apps {
        if let Some(loc) = &app.install_location {
            let p = Path::new(loc);
            if util::same_path(Path::new(trimmed), p) {
                return Some(format!("the install folder of {}", app.name));
            }
        }
    }
    None
}

/// Count of files that look like the user's own documents inside a folder.
pub fn user_data_in(dir: &Path) -> (usize, Option<String>) {
    let mut count = 0;
    let mut sample = None;
    fn walk(p: &Path, count: &mut usize, sample: &mut Option<String>, depth: u32) {
        if depth > 4 || *count > 40 {
            return;
        }
        let Ok(rd) = std::fs::read_dir(p) else { return };
        for e in rd.flatten() {
            let path = e.path();
            if path.is_dir() {
                walk(&path, count, sample, depth + 1);
            } else {
                let ext = path
                    .extension()
                    .map(|x| x.to_string_lossy().to_lowercase())
                    .unwrap_or_default();
                if USER_DATA_EXTS.contains(&ext.as_str()) {
                    *count += 1;
                    if sample.is_none() {
                        *sample = Some(util::file_name_of(&path));
                    }
                }
            }
        }
    }
    walk(dir, &mut count, &mut sample, 0);
    (count, sample)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_drive_roots_and_windows() {
        assert!(blocked(Path::new(r"C:\"), &[]).is_some());
        assert!(blocked(Path::new(r"C:"), &[]).is_some());
        assert!(blocked(&util::system_root(), &[]).is_some());
        assert!(blocked(&util::system_root().join("System32"), &[]).is_some());
    }

    #[test]
    fn allows_an_ordinary_program_folder() {
        let p = util::local_appdata()
            .unwrap_or_else(|| PathBuf::from(r"C:\Users\Example\AppData\Local"))
            .join("SomeVendor")
            .join("SomeApp");
        assert!(blocked(&p, &[]).is_none());
    }

    #[test]
    fn protects_other_programs_install_folders_but_not_their_neighbours() {
        let mut a = crate::model::App::new("Other".into(), crate::model::Source::Registry);
        a.install_location = Some(r"C:\Program Files\Other".into());
        let apps = vec![a];
        assert!(blocked(Path::new(r"C:\Program Files\Other"), &apps).is_some());
        assert!(blocked(Path::new(r"C:\Program Files\OtherData"), &apps).is_none());
    }
}
