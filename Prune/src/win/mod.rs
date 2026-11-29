pub mod reg;

use crate::util::{from_wide, wide_str};
use std::path::{Path, PathBuf};
use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Threading::{
    GetExitCodeProcess, OpenProcess, QueryFullProcessImageNameW, TerminateProcess,
    WaitForSingleObject, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE,
};
use windows_sys::Win32::UI::Shell::{
    IsUserAnAdmin, ShellExecuteExW, SHELLEXECUTEINFOW, SEE_MASK_NOCLOSEPROCESS,
};

const INFINITE: u32 = 0xFFFF_FFFF;

pub fn is_elevated() -> bool {
    unsafe { IsUserAnAdmin() != 0 }
}

/// Turns "@{package?ms-resource://...}" into a readable name, or returns the input.
pub fn resolve_indirect(value: &str) -> String {
    if !value.starts_with('@') {
        return value.to_string();
    }
    let src = wide_str(value);
    let mut buf = [0u16; 512];
    unsafe {
        let hr = windows_sys::Win32::UI::Shell::SHLoadIndirectString(
            src.as_ptr(),
            buf.as_mut_ptr(),
            buf.len() as u32,
            std::ptr::null_mut(),
        );
        if hr >= 0 {
            from_wide(buf.as_ptr())
        } else {
            value.to_string()
        }
    }
}

#[derive(Debug, Clone)]
pub struct ProcInfo {
    pub pid: u32,
    pub name: String,
    pub path: String,
}

pub fn processes() -> Vec<ProcInfo> {
    let mut out = Vec::new();
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return out;
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        if Process32FirstW(snap, &mut entry) != 0 {
            loop {
                let name = from_wide(entry.szExeFile.as_ptr());
                let path = process_path(entry.th32ProcessID);
                out.push(ProcInfo {
                    pid: entry.th32ProcessID,
                    name,
                    path,
                });
                if Process32NextW(snap, &mut entry) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snap);
    }
    out
}

fn process_path(pid: u32) -> String {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return String::new();
        }
        let mut buf = [0u16; 1024];
        let mut size = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut size);
        CloseHandle(h);
        if ok != 0 {
            from_wide(buf.as_ptr())
        } else {
            String::new()
        }
    }
}

pub fn processes_under(dir: &Path) -> Vec<ProcInfo> {
    processes()
        .into_iter()
        .filter(|p| !p.path.is_empty() && crate::util::is_under(Path::new(&p.path), dir))
        .collect()
}

pub fn kill(pid: u32) -> Result<(), String> {
    unsafe {
        let h = OpenProcess(PROCESS_TERMINATE, 0, pid);
        if h.is_null() {
            return Err(format!("Access denied stopping process {}", pid));
        }
        let ok = TerminateProcess(h, 1);
        CloseHandle(h);
        if ok != 0 {
            Ok(())
        } else {
            Err(format!("Could not stop process {}", pid))
        }
    }
}

/// Runs the given executable elevated through the UAC consent prompt and waits for it.
pub fn run_elevated(exe: &Path, args: &str) -> Result<u32, String> {
    let file = wide_str(&exe.to_string_lossy());
    let params = wide_str(args);
    let verb = wide_str("runas");
    unsafe {
        let mut info: SHELLEXECUTEINFOW = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
        info.fMask = SEE_MASK_NOCLOSEPROCESS;
        info.lpVerb = verb.as_ptr();
        info.lpFile = file.as_ptr();
        info.lpParameters = params.as_ptr();
        info.nShow = 1;
        if ShellExecuteExW(&mut info) == 0 {
            return Err("Elevation was cancelled or failed".into());
        }
        if info.hProcess.is_null() {
            return Ok(0);
        }
        WaitForSingleObject(info.hProcess, INFINITE);
        let mut code: u32 = 0;
        GetExitCodeProcess(info.hProcess, &mut code);
        CloseHandle(info.hProcess);
        Ok(code)
    }
}

pub fn open_in_explorer(path: &Path) -> Result<(), String> {
    let target = if path.is_file() {
        format!("/select,\"{}\"", path.display())
    } else {
        format!("\"{}\"", path.display())
    };
    std::process::Command::new("explorer.exe")
        .arg(target)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Could not open Explorer: {}", e))
}

#[derive(Debug, Clone)]
pub struct ServiceInfo {
    pub name: String,
    pub display: String,
    pub image: String,
}

pub fn services() -> Vec<ServiceInfo> {
    let mut out = Vec::new();
    let Ok(key) = reg::open_path(
        crate::model::Hive::Hklm,
        64,
        r"SYSTEM\CurrentControlSet\Services",
    ) else {
        return out;
    };
    for name in reg::subkeys(&key) {
        let Ok(svc) = key.open_subkey(&name) else {
            continue;
        };
        let typ = reg::get_u32(&svc, "Type").unwrap_or(0);
        if typ & 0x30 == 0 {
            continue; // drivers and kernel objects, never services
        }
        let display = reg::get_string(&svc, "DisplayName").unwrap_or_else(|| name.clone());
        let image = reg::get_string(&svc, "ImagePath").unwrap_or_default();
        out.push(ServiceInfo {
            name,
            display,
            image,
        });
    }
    out
}

pub fn stop_service(name: &str) -> Result<(), String> {
    let out = std::process::Command::new("sc.exe")
        .args(["stop", name])
        .output()
        .map_err(|e| format!("sc.exe failed: {}", e))?;
    let text = String::from_utf8_lossy(&out.stdout).to_lowercase();
    if out.status.success() || text.contains("not started") {
        Ok(())
    } else {
        Err(format!("Could not stop service {}", name))
    }
}

pub fn delete_service(name: &str) -> Result<(), String> {
    let out = std::process::Command::new("sc.exe")
        .args(["delete", name])
        .output()
        .map_err(|e| format!("sc.exe failed: {}", e))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!("Could not delete service {}", name))
    }
}

pub fn shortcut_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(p) = crate::util::start_menu() {
        dirs.push(p);
    }
    if let Some(p) = crate::util::common_start_menu() {
        dirs.push(p);
    }
    if let Some(p) = crate::util::desktop() {
        dirs.push(p);
    }
    if let Some(p) = crate::util::public_dir() {
        dirs.push(p.join("Desktop"));
    }
    dirs
}

/// Shortcuts whose file name matches the application name (normalised).
pub fn shortcuts_matching(name: &str) -> Vec<PathBuf> {
    let needle = crate::util::normalize(name);
    if needle.len() < 4 {
        return Vec::new();
    }
    let mut out = Vec::new();
    for dir in shortcut_dirs() {
        walk_lnk(&dir, &needle, &mut out, 0);
    }
    out
}

fn walk_lnk(dir: &Path, needle: &str, out: &mut Vec<PathBuf>, depth: u32) {
    if depth > 6 || out.len() > 200 {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        let path = e.path();
        let Ok(md) = e.metadata() else { continue };
        if md.is_dir() {
            walk_lnk(&path, needle, out, depth + 1);
        } else if path
            .extension()
            .map(|x| x.eq_ignore_ascii_case("lnk"))
            .unwrap_or(false)
        {
            let stem = crate::util::file_name_of(&path);
            let stem = stem.trim_end_matches(".lnk");
            if crate::util::normalize(stem).contains(needle) {
                out.push(path);
            }
        }
    }
}

pub fn is_reparse_point(path: &Path) -> bool {
    std::fs::symlink_metadata(path)
        .map(|m| m.file_type().is_symlink())
        .unwrap_or(false)
}
