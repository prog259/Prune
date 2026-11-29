use crate::model::RegLoc;
use crate::scan::{Confidence, ItemKind, Leftover};
use crate::util;
use crate::win::{self, reg};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Action {
    ForceRemove,
    Clean,
    RemoveEntry,
}

impl Action {
    pub fn label(self) -> &'static str {
        match self {
            Action::ForceRemove => "Forced removal",
            Action::Clean => "Cleanup",
            Action::RemoveEntry => "Removed registry entry",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Plan {
    pub id: String,
    pub app_name: String,
    pub app_id: String,
    pub action: Action,
    pub permanent: bool,
    pub items: Vec<Leftover>,
    pub entry: Option<RegLoc>,
    #[serde(default)]
    pub kill_root: Option<String>,
    #[serde(default)]
    pub keep: Vec<String>,
}

impl Plan {
    pub fn new(app: &crate::model::App, action: Action, permanent: bool) -> Self {
        Plan {
            id: format!("{}-{}", util::stamp_for_path(), std::process::id()),
            app_name: app.name.clone(),
            app_id: app.id.clone(),
            action,
            permanent,
            items: Vec::new(),
            entry: None,
            kill_root: app.install_location.clone(),
            keep: Vec::new(),
        }
    }

    pub fn selected(&self) -> Vec<Leftover> {
        self.items
            .iter()
            .filter(|i| i.selected && i.confidence != Confidence::Weak)
            .cloned()
            .collect()
    }

    pub fn total_size(&self) -> u64 {
        self.selected().iter().map(|i| i.size).sum()
    }

    /// True when any selected target needs administrator rights. Anything
    /// outside the user's own profile is treated as machine-wide.
    pub fn needs_elevation(&self) -> bool {
        if self.entry.as_ref().map(|e| e.hive == crate::model::Hive::Hklm).unwrap_or(false) {
            return true;
        }
        let profile = util::user_profile();
        for item in self.selected() {
            if item.kind == ItemKind::Service {
                return true;
            }
            if let Some(loc) = &item.reg {
                if loc.hive == crate::model::Hive::Hklm {
                    return true;
                }
            }
            if matches!(item.kind, ItemKind::Folder | ItemKind::File | ItemKind::Shortcut) {
                let p = std::path::Path::new(&item.path);
                match &profile {
                    Some(home) if util::is_under(p, home) => {}
                    _ => return true,
                }
            }
        }
        false
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JournalItem {
    pub kind: ItemKind,
    pub original: String,
    pub stored: Option<String>,
    pub reg_file: Option<String>,
    pub size: u64,
    pub ok: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Journal {
    pub id: String,
    pub timestamp: String,
    pub app_name: String,
    pub app_id: String,
    pub action: Action,
    pub permanent: bool,
    pub items: Vec<JournalItem>,
    pub errors: Vec<String>,
    #[serde(default)]
    pub restored: bool,
}

impl Journal {
    pub fn removed(&self) -> usize {
        self.items.iter().filter(|i| i.ok).count()
    }

    pub fn failed(&self) -> usize {
        self.items.iter().filter(|i| !i.ok).count()
    }

    pub fn restorable(&self) -> usize {
        self.items
            .iter()
            .filter(|i| i.ok && (i.stored.is_some() || i.reg_file.is_some()))
            .count()
    }

    pub fn size(&self) -> u64 {
        self.items.iter().filter(|i| i.ok).map(|i| i.size).sum()
    }
}

pub fn apply(plan: &Plan) -> Journal {
    let base = util::quarantine_dir().join(&plan.id);
    let mut journal = Journal {
        id: plan.id.clone(),
        timestamp: util::timestamp(),
        app_name: plan.app_name.clone(),
        app_id: plan.app_id.clone(),
        action: plan.action,
        permanent: plan.permanent,
        items: Vec::new(),
        errors: Vec::new(),
        restored: false,
    };
    let _ = std::fs::create_dir_all(&base);

    if plan.action == Action::ForceRemove {
        if let Some(root) = &plan.kill_root {
            for p in win::processes_under(Path::new(root)) {
                if p.pid != std::process::id() {
                    let _ = win::kill(p.pid);
                }
            }
        }
    }

    for (idx, item) in plan.selected().iter().enumerate() {
        let mut ji = JournalItem {
            kind: item.kind,
            original: item.path.clone(),
            stored: None,
            reg_file: None,
            size: item.size,
            ok: false,
            error: None,
        };
        let p = PathBuf::from(&item.path);
        let guard = if matches!(item.kind, ItemKind::Folder | ItemKind::File | ItemKind::Shortcut) {
            crate::safety::blocked(&p, &[]).or_else(|| {
                plan.keep
                    .iter()
                    .find(|k| util::same_path(&p, Path::new(k)))
                    .map(|k| format!("the install folder of another program ({})", k))
            })
        } else {
            None
        };
        if let Some(why) = guard {
            ji.error = Some(format!("Skipped: this is {}", why));
            journal
                .errors
                .push(format!("{}: skipped, this is {}", item.path, why));
            journal.items.push(ji);
            continue;
        }
        let result = match item.kind {
            ItemKind::Folder => remove_folder(item, &base, idx, plan.permanent, &mut ji),
            ItemKind::File | ItemKind::Shortcut => remove_file(item, &base, idx, plan.permanent, &mut ji),
            ItemKind::RegKey => remove_reg(item, &base, idx, &mut ji),
            ItemKind::Service => remove_service(item),
        };
        match result {
            Ok(()) => ji.ok = true,
            Err(e) => {
                ji.error = Some(e.clone());
                journal.errors.push(format!("{}: {}", item.path, e));
            }
        }
        journal.items.push(ji);
    }

    if let Some(entry) = &plan.entry {
        let file = base.join("uninstall-entry.reg");
        let _ = reg::export(entry, &file);
        let ok = reg::delete_tree(entry).is_ok();
        let mut ji = JournalItem {
            kind: ItemKind::RegKey,
            original: entry.full(),
            stored: None,
            reg_file: if file.exists() {
                Some(file.to_string_lossy().into_owned())
            } else {
                None
            },
            size: 0,
            ok,
            error: None,
        };
        if !ok {
            ji.error = Some("Could not remove the uninstall entry".into());
            journal
                .errors
                .push("Could not remove the uninstall entry".into());
        }
        journal.items.push(ji);
    }

    save(&journal);
    journal
}

fn remove_folder(
    item: &Leftover,
    base: &Path,
    idx: usize,
    permanent: bool,
    ji: &mut JournalItem,
) -> Result<(), String> {
    let p = PathBuf::from(&item.path);
    if !p.exists() {
        return Err("Already gone".into());
    }
    if win::is_reparse_point(&p) {
        return Err("Skipped a link or junction".into());
    }
    if permanent {
        force_remove_dir(&p)
    } else {
        let dst = base.join(format!("{}-{}", idx, util::file_name_of(&p)));
        move_path(&p, &dst)?;
        ji.stored = Some(dst.to_string_lossy().into_owned());
        Ok(())
    }
}

fn remove_file(
    item: &Leftover,
    base: &Path,
    idx: usize,
    permanent: bool,
    ji: &mut JournalItem,
) -> Result<(), String> {
    let p = PathBuf::from(&item.path);
    if !p.exists() {
        return Err("Already gone".into());
    }
    if permanent {
        std::fs::remove_file(&p).map_err(|e| e.to_string())
    } else {
        let dst = base.join(format!("{}-{}", idx, util::file_name_of(&p)));
        move_path(&p, &dst)?;
        ji.stored = Some(dst.to_string_lossy().into_owned());
        Ok(())
    }
}

fn remove_reg(
    item: &Leftover,
    base: &Path,
    idx: usize,
    ji: &mut JournalItem,
) -> Result<(), String> {
    let loc = item.reg.as_ref().ok_or("Missing registry location")?;
    let file = base.join(format!("{}-key.reg", idx));
    reg::export(loc, &file)?;
    ji.reg_file = Some(file.to_string_lossy().into_owned());
    reg::delete_tree(loc)
}

fn remove_service(item: &Leftover) -> Result<(), String> {
    let name = item.service.as_ref().ok_or("Missing service name")?;
    win::stop_service(name)?;
    win::delete_service(name)
}

fn move_path(src: &Path, dst: &Path) -> Result<(), String> {
    if std::fs::rename(src, dst).is_ok() {
        return Ok(());
    }
    // Different volume: copy then remove.
    copy_tree(src, dst)?;
    if src.is_dir() {
        force_remove_dir(src)
    } else {
        std::fs::remove_file(src).map_err(|e| e.to_string())
    }
}

fn copy_tree(src: &Path, dst: &Path) -> Result<(), String> {
    if src.is_dir() {
        std::fs::create_dir_all(dst).map_err(|e| e.to_string())?;
        for e in std::fs::read_dir(src).map_err(|e| e.to_string())?.flatten() {
            copy_tree(&e.path(), &dst.join(e.file_name()))?;
        }
        Ok(())
    } else {
        if let Some(parent) = dst.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::copy(src, dst).map(|_| ()).map_err(|e| e.to_string())
    }
}

pub fn force_remove_dir(p: &Path) -> Result<(), String> {
    match std::fs::remove_dir_all(p) {
        Ok(()) => Ok(()),
        Err(_) => {
            clear_readonly(p);
            std::fs::remove_dir_all(p).map_err(|e| e.to_string())
        }
    }
}

fn clear_readonly(p: &Path) {
    let Ok(md) = std::fs::metadata(p) else { return };
    let mut perms = md.permissions();
    if perms.readonly() {
        perms.set_readonly(false);
        let _ = std::fs::set_permissions(p, perms);
    }
    if md.is_dir() {
        if let Ok(rd) = std::fs::read_dir(p) {
            for e in rd.flatten() {
                clear_readonly(&e.path());
            }
        }
    }
}

pub fn save(j: &Journal) {
    let dir = util::journal_dir();
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(text) = serde_json::to_string_pretty(j) {
        let _ = std::fs::write(dir.join(format!("{}.json", j.id)), text);
    }
}

pub fn history() -> Vec<Journal> {
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir(util::journal_dir()) {
        for e in rd.flatten() {
            if let Ok(text) = std::fs::read_to_string(e.path()) {
                if let Ok(j) = serde_json::from_str::<Journal>(&text) {
                    out.push(j);
                }
            }
        }
    }
    out.sort_by(|a, b| b.id.cmp(&a.id));
    out
}

pub fn restore(id: &str) -> Result<String, String> {
    let dir = util::journal_dir();
    let path = dir.join(format!("{}.json", id));
    let mut j: Journal = serde_json::from_str(
        &std::fs::read_to_string(&path).map_err(|_| "This operation has no record")?,
    )
    .map_err(|_| "The operation record is damaged")?;
    let mut restored = 0;
    let mut failed = 0;
    for item in j.items.iter_mut().filter(|i| i.ok) {
        let mut ok = true;
        if let Some(stored) = &item.stored {
            let src = PathBuf::from(stored);
            let dst = PathBuf::from(&item.original);
            if src.exists() {
                ok = move_path(&src, &dst).is_ok();
            }
        }
        if let Some(reg_file) = &item.reg_file {
            ok = reg::import(Path::new(reg_file)).is_ok() && ok;
        }
        if ok {
            restored += 1;
        } else {
            failed += 1;
        }
    }
    j.restored = true;
    j.timestamp = format!("{} (restored)", j.timestamp);
    save(&j);
    if failed == 0 {
        Ok(format!("Restored {} item(s)", restored))
    } else {
        Err(format!("Restored {}, failed {}", restored, failed))
    }
}

pub fn purge(id: &str) -> Result<(), String> {
    let dir = util::journal_dir();
    let path = dir.join(format!("{}.json", id));
    let j: Journal = serde_json::from_str(
        &std::fs::read_to_string(&path).map_err(|_| "This operation has no record")?,
    )
    .map_err(|_| "The operation record is damaged")?;
    let base = util::quarantine_dir().join(&j.id);
    if base.exists() {
        force_remove_dir(&base)?;
    }
    let _ = std::fs::remove_file(&path);
    Ok(())
}
