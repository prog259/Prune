use crate::model::{detect_installer, App, Hive, RegLoc, Source};
use crate::win::reg;
use crate::util::{expand_env, normalize};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

const APPX_PACKAGES: &str = r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages";

pub fn discover(notify: &mut dyn FnMut(&str)) -> Vec<App> {
    let mut apps: Vec<App> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    notify("Reading installed programs...");
    for (hive, view) in [
        (Hive::Hklm, 64u32),
        (Hive::Hklm, 32u32),
        (Hive::Hkcu, 64u32),
        (Hive::Hkcu, 32u32),
    ] {
        collect_registry(hive, view, &mut apps, &mut seen);
    }

    notify("Reading Store apps...");
    collect_store(&mut apps, &mut seen);

    notify("Reading package managers...");
    collect_scoop(&mut apps, &mut seen);
    collect_chocolatey(&mut apps, &mut seen);

    notify("Sorting...");
    apps.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    apps
}

fn collect_registry(hive: Hive, view: u32, apps: &mut Vec<App>, seen: &mut HashSet<String>) {
    let Ok(base) = reg::open_path(hive, view, reg::UNINSTALL_KEY) else {
        return;
    };
    for sub in reg::subkeys(&base) {
        let Ok(k) = base.open_subkey(&sub) else {
            continue;
        };
        if reg::get_u32(&k, "SystemComponent").unwrap_or(0) == 1 {
            continue;
        }
        if reg::get_string(&k, "ParentKeyName").is_some() {
            continue;
        }
        let Some(name) = reg::get_string(&k, "DisplayName") else {
            continue;
        };
        if is_windows_update(&name) {
            continue;
        }
        let key = normalize(&name);
        if key.is_empty() || !seen.insert(key.clone()) {
            continue;
        }
        let mut app = App::new(name.clone(), Source::Registry);
        app.id = format!("reg:{}{}:{}", hive.label(), view, sub);
        app.version = reg::get_string(&k, "DisplayVersion");
        app.publisher = reg::get_string(&k, "Publisher");
        app.install_date = reg::get_string(&k, "InstallDate");
        app.size_bytes = reg::get_u32(&k, "EstimatedSize").map(|kb| kb as u64 * 1024);
        app.uninstall_string = reg::get_string(&k, "UninstallString")
            .or_else(|| reg::get_string(&k, "ModifyPath"));
        app.quiet_uninstall = reg::get_string(&k, "QuietUninstallString");
        app.install_location = reg::get_string(&k, "InstallLocation").map(|p| {
            expand_env(p.trim().trim_matches('"'))
        });
        if app
            .install_location
            .as_ref()
            .map(|p| p.trim().is_empty())
            .unwrap_or(true)
        {
            if let Some(u) = &app.uninstall_string {
                if let Some(exe) = crate::model::uninstaller_exe(u) {
                    if let Some(parent) = Path::new(&exe).parent() {
                        app.install_location = Some(parent.to_string_lossy().into_owned());
                        app.location_derived = true;
                    }
                }
            }
        }
        app.install_location = app.install_location.filter(|p| {
            let p = Path::new(p);
            p.exists() && !crate::util::same_path(p, Path::new(&crate::util::system_root()))
        });
        app.installer = detect_installer(&app);
        app.reg = Some(RegLoc {
            hive,
            view,
            path: format!(r"{}\{}", reg::UNINSTALL_KEY, sub),
        });
        apps.push(app);
    }
}

fn is_windows_update(name: &str) -> bool {
    let n = name.trim();
    if n.starts_with("KB") && n[2..].chars().take(6).all(|c| c.is_ascii_digit()) {
        return true;
    }
    let lower = n.to_lowercase();
    lower.starts_with("security update for")
        || lower.starts_with("update for ")
        || lower.starts_with("hotfix for ")
        || lower.contains("windows insider")
}

fn collect_store(apps: &mut Vec<App>, seen: &mut HashSet<String>) {
    let Ok(base) = reg::open_path(Hive::Hkcu, 64, APPX_PACKAGES) else {
        return;
    };
    let mut families: HashSet<String> = HashSet::new();
    for sub in reg::subkeys(&base) {
        let Ok(k) = base.open_subkey(&sub) else {
            continue;
        };
        let full = reg::get_string(&k, "PackageFullName").unwrap_or_else(|| sub.clone());
        if is_framework(&full) {
            continue;
        }
        let family = full.split('_').next().unwrap_or(&full).to_lowercase();
        if !families.insert(family) {
            continue;
        }
        let raw_name = reg::get_string(&k, "DisplayName").unwrap_or_default();
        let name = crate::win::resolve_indirect(&raw_name);
        // Unresolved resource strings belong to system components, not to
        // anything a person installed and can remove.
        if name.trim().is_empty()
            || name.starts_with('@')
            || name.starts_with("ms-resource")
        {
            continue;
        }
        let key = normalize(&name);
        if key.is_empty() || !seen.insert(key.clone()) {
            continue;
        }
        let mut app = App::new(name, Source::Store);
        app.id = format!("store:{}", full);
        app.package_full_name = Some(full);
        app.publisher = reg::get_string(&k, "Publisher").and_then(|p| {
            p.split("CN=").nth(1).map(|s| s.to_string()).or(Some(p))
        });
        app.install_location = reg::get_string(&k, "PackageRootFolder");
        app.uninstall_string = Some(store_uninstall_command(app.package_full_name.as_deref().unwrap_or_default()));
        apps.push(app);
    }
}

fn store_uninstall_command(full: &str) -> String {
    format!(
        "powershell.exe -NoProfile -NonInteractive -Command \"Remove-AppxPackage -Package '{}' -ErrorAction Stop\"",
        full
    )
}

fn is_framework(full: &str) -> bool {
    let f = full.to_lowercase();
    f.starts_with("microsoft.vclibs")
        || f.starts_with("microsoft.net.native")
        || f.starts_with("microsoft.ui.xaml")
        || f.starts_with("microsoft.windowsappruntime")
        || f.starts_with("microsoft.services.store.engagement")
        || f.contains("_neutral_")
}

fn collect_scoop(apps: &mut Vec<App>, seen: &mut HashSet<String>) {
    let Some(home) = crate::util::user_profile() else {
        return;
    };
    let dir = home.join("scoop").join("apps");
    let Ok(rd) = std::fs::read_dir(&dir) else {
        return;
    };
    for e in rd.flatten() {
        if !e.path().is_dir() {
            continue;
        }
        let name = e.file_name().to_string_lossy().into_owned();
        let key = normalize(&name);
        if key.is_empty() || !seen.insert(key.clone()) {
            continue;
        }
        let mut app = App::new(name.clone(), Source::Scoop);
        app.id = format!("scoop:{}", key);
        app.install_location = Some(e.path().to_string_lossy().into_owned());
        app.uninstall_string = Some(format!("scoop uninstall {}", name));
        app.installer = crate::model::InstallerKind::Unknown;
        apps.push(app);
    }
}

fn collect_chocolatey(apps: &mut Vec<App>, seen: &mut HashSet<String>) {
    let Some(pd) = crate::util::program_data() else {
        return;
    };
    let dir: PathBuf = pd.join("chocolatey").join("lib");
    let Ok(rd) = std::fs::read_dir(&dir) else {
        return;
    };
    for e in rd.flatten() {
        if !e.path().is_dir() {
            continue;
        }
        let name = e.file_name().to_string_lossy().into_owned();
        let key = normalize(&name);
        if key.is_empty() || !seen.insert(key.clone()) {
            continue;
        }
        let mut app = App::new(name.clone(), Source::Chocolatey);
        app.id = format!("choco:{}", key);
        app.install_location = Some(e.path().to_string_lossy().into_owned());
        app.uninstall_string = Some(format!("choco uninstall {} -y", name));
        apps.push(app);
    }
}
