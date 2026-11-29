use crate::model::{Hive, RegLoc};
use winreg::enums::*;
use winreg::RegKey;

pub const UNINSTALL_KEY: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall";
pub const WOW_PREFIX: &str = r"SOFTWARE\WOW6432Node\";

pub fn root(hive: Hive) -> RegKey {
    match hive {
        Hive::Hklm => RegKey::predef(HKEY_LOCAL_MACHINE),
        Hive::Hkcu => RegKey::predef(HKEY_CURRENT_USER),
    }
}

pub fn view_flag(view: u32) -> u32 {
    if view == 32 {
        KEY_WOW64_32KEY
    } else {
        KEY_WOW64_64KEY
    }
}

pub fn open(loc: &RegLoc) -> std::io::Result<RegKey> {
    root(loc.hive).open_subkey_with_flags(&loc.path, KEY_READ | view_flag(loc.view))
}

pub fn open_path(hive: Hive, view: u32, path: &str) -> std::io::Result<RegKey> {
    root(hive).open_subkey_with_flags(path, KEY_READ | view_flag(view))
}

pub fn get_string(k: &RegKey, name: &str) -> Option<String> {
    k.get_value::<String, _>(name)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

pub fn get_u32(k: &RegKey, name: &str) -> Option<u32> {
    k.get_value::<u32, _>(name).ok()
}

pub fn subkeys(k: &RegKey) -> Vec<String> {
    k.enum_keys().flatten().collect()
}

/// Path usable with reg.exe, where the 32-bit view is an explicit WOW6432Node prefix.
pub fn export_path(loc: &RegLoc) -> String {
    let base = match (loc.hive, loc.view) {
        (Hive::Hklm, 32) => format!("{}{}", WOW_PREFIX, loc.path),
        _ => loc.path.clone(),
    };
    format!("{}\\{}", loc.hive.label(), base)
}

pub fn delete_tree(loc: &RegLoc) -> Result<(), String> {
    let path = match (loc.hive, loc.view) {
        (Hive::Hklm, 32) => format!("{}{}", WOW_PREFIX, loc.path),
        _ => loc.path.clone(),
    };
    let (parent_path, leaf) = match path.rfind('\\') {
        Some(i) => (&path[..i], &path[i + 1..]),
        None => return Err("Invalid registry path".into()),
    };
    let parent = root(loc.hive)
        .open_subkey_with_flags(parent_path, KEY_ALL_ACCESS | view_flag(loc.view))
        .map_err(|e| format!("Cannot open {}: {}", parent_path, e))?;
    parent
        .delete_subkey_all(leaf)
        .map_err(|e| format!("Cannot delete {}: {}", path, e))
}

pub fn export(loc: &RegLoc, file: &std::path::Path) -> Result<(), String> {
    let status = std::process::Command::new("reg.exe")
        .args([
            "export",
            &export_path(loc),
            &file.to_string_lossy(),
            "/y",
        ])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map_err(|e| format!("reg.exe failed to start: {}", e))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("Could not export {}", export_path(loc)))
    }
}

pub fn import(file: &std::path::Path) -> Result<(), String> {
    let status = std::process::Command::new("reg.exe")
        .args(["import", &file.to_string_lossy()])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map_err(|e| format!("reg.exe failed to start: {}", e))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("Could not import {}", file.display()))
    }
}

pub fn key_exists(hive: Hive, path: &str) -> bool {
    for view in [64, 32] {
        if open_path(hive, view, path).is_ok() {
            return true;
        }
    }
    false
}

pub fn value_names(k: &RegKey) -> Vec<String> {
    k.enum_values().flatten().map(|(n, _)| n).collect()
}
