use crate::model::{App, Hive, RegLoc};
use crate::safety;
use crate::util;
use crate::win;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ItemKind {
    Folder,
    File,
    RegKey,
    Shortcut,
    Service,
}

impl ItemKind {
    pub fn tag(self) -> &'static str {
        match self {
            ItemKind::Folder => "DIR ",
            ItemKind::File => "FILE",
            ItemKind::RegKey => "REG ",
            ItemKind::Shortcut => "LINK",
            ItemKind::Service => "SVC ",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Confidence {
    Exact,
    Strong,
    Weak,
}

impl Confidence {
    pub fn label(self) -> &'static str {
        match self {
            Confidence::Exact => "certain",
            Confidence::Strong => "likely",
            Confidence::Weak => "similar name",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Leftover {
    pub kind: ItemKind,
    pub path: String,
    pub evidence: String,
    pub confidence: Confidence,
    pub selected: bool,
    pub size: u64,
    pub note: String,
    pub reg: Option<RegLoc>,
    pub service: Option<String>,
}

impl Leftover {
    fn new(kind: ItemKind, path: String, evidence: &str, confidence: Confidence) -> Self {
        Leftover {
            kind,
            path,
            evidence: evidence.to_string(),
            confidence,
            selected: confidence != Confidence::Weak,
            size: 0,
            note: String::new(),
            reg: None,
            service: None,
        }
    }
}

pub fn scan(app: &App, apps: &[App], notify: &mut dyn FnMut(&str)) -> Vec<Leftover> {
    let mut out: Vec<Leftover> = Vec::new();
    let mut seen: Vec<String> = Vec::new();

    notify("Checking the install folder...");
    if let Some(loc) = &app.install_location {
        let p = PathBuf::from(loc);
        if p.is_dir() && !is_system_managed(&p) {
            if safety::blocked(&p, apps).is_none() {
                let mut item = Leftover::new(
                    ItemKind::Folder,
                    p.to_string_lossy().into_owned(),
                    "Registered install location",
                    Confidence::Exact,
                );
                item.size = util::dir_size(&p, 30_000);
                let (docs, sample) = safety::user_data_in(&p);
                if docs > 0 {
                    item.note = format!(
                        "{} personal file(s) inside{}",
                        docs,
                        sample.map(|s| format!(", e.g. {}", s)).unwrap_or_default()
                    );
                }
                seen.push(item.path.clone());
                out.push(item);
            }
        }
    }

    notify("Checking app data folders...");
    let aliases = crate::rules::rule_for(app);
    let roots = [
        util::roaming_appdata(),
        util::local_appdata(),
        util::program_data(),
    ];
    for root in roots.into_iter().flatten() {
        if let Some(rule) = aliases {
            for rel in rule.dirs {
                let p = root.join(rel);
                if p.is_dir() && !seen.iter().any(|s| util::same_path(Path::new(s), &p)) {
                    let mut item = Leftover::new(
                        ItemKind::Folder,
                        p.to_string_lossy().into_owned(),
                        "Known location for this program",
                        Confidence::Strong,
                    );
                    item.size = util::dir_size(&p, 30_000);
                    seen.push(item.path.clone());
                    out.push(item);
                }
            }
        }
        for (p, confidence) in name_matches_in(&root, app) {
            if seen.iter().any(|s| util::same_path(Path::new(s), &p)) {
                continue;
            }
            let mut item = Leftover::new(
                ItemKind::Folder,
                p.to_string_lossy().into_owned(),
                match confidence {
                    Confidence::Exact => "Registered install location",
                    Confidence::Strong => "Folder name matches this program",
                    Confidence::Weak => "Folder name matches the publisher",
                },
                confidence,
            );
            item.size = util::dir_size(&p, 30_000);
            seen.push(item.path.clone());
            out.push(item);
        }
    }

    notify("Checking registry keys...");
    for item in registry_candidates(app, aliases) {
        if seen.iter().any(|s| s.eq_ignore_ascii_case(&item.path)) {
            continue;
        }
        seen.push(item.path.clone());
        out.push(item);
    }

    notify("Checking shortcuts...");
    for lnk in win::shortcuts_matching(&app.name) {
        if seen.iter().any(|s| util::same_path(Path::new(s), &lnk)) {
            continue;
        }
        let item = Leftover::new(
            ItemKind::Shortcut,
            lnk.to_string_lossy().into_owned(),
            "Shortcut name matches this program",
            Confidence::Strong,
        );
        seen.push(item.path.clone());
        out.push(item);
    }

    notify("Checking services...");
    for svc in win::services() {
        let service_matches = app
            .install_location
            .as_ref()
            .map(|loc| svc.image.to_lowercase().contains(&loc.to_lowercase()))
            .unwrap_or(false);
        if service_matches {
            let mut item = Leftover::new(
                ItemKind::Service,
                format!("{} ({})", svc.display, svc.name),
                "Service runs from this program's folder",
                Confidence::Exact,
            );
            item.service = Some(svc.name.clone());
            out.push(item);
        }
    }

    out.sort_by(|a, b| {
        a.confidence
            .cmp(&b.confidence)
            .then(b.size.cmp(&a.size))
            .then(a.path.cmp(&b.path))
    });
    out
}

fn is_system_managed(p: &Path) -> bool {
    let s = p.to_string_lossy().to_lowercase();
    s.contains(r"\windowsapps") || s.contains(r"\program files\common files")
}

fn name_matches(app: &App, folder: &str) -> Option<Confidence> {
    let f = util::normalize(folder);
    let n = util::normalize(&app.name);
    if n.is_empty() || f.is_empty() {
        return None;
    }
    if f == n {
        return Some(Confidence::Strong);
    }
    if n.len() >= 5 && f.contains(&n) {
        return Some(Confidence::Strong);
    }
    if let Some(p) = &app.publisher {
        let pubn = util::normalize(p);
        if pubn.len() >= 4 && f == pubn {
            return Some(Confidence::Weak);
        }
        if n.len() >= 5 && (f == format!("{}{}", pubn, n) || f == format!("{}{}", n, pubn)) {
            return Some(Confidence::Strong);
        }
    }
    None
}

fn name_matches_in(root: &Path, app: &App) -> Vec<(PathBuf, Confidence)> {
    let mut v = scan_one_level(root, app);
    let programs = root.join("Programs");
    if programs.is_dir() {
        v.extend(scan_one_level(&programs, app));
    }
    // Publishers often group their programs in one folder: Adobe\Photoshop.
    let weak: Vec<PathBuf> = v
        .iter()
        .filter(|(p, c)| *c == Confidence::Weak && p.is_dir())
        .map(|(p, _)| p.clone())
        .collect();
    for folder in weak {
        for (p, c) in scan_one_level(&folder, app) {
            if c == Confidence::Strong && !v.iter().any(|(e, _)| e == &p) {
                v.push((p, c));
            }
        }
    }
    v
}

fn scan_one_level(root: &Path, app: &App) -> Vec<(PathBuf, Confidence)> {
    let mut v = Vec::new();
    let Ok(rd) = std::fs::read_dir(root) else {
        return v;
    };
    for e in rd.flatten() {
        let p = e.path();
        if !p.is_dir() {
            continue;
        }
        let folder = e.file_name().to_string_lossy().into_owned();
        if folder.eq_ignore_ascii_case("Microsoft")
            || folder.eq_ignore_ascii_case("Temp")
            || folder.eq_ignore_ascii_case("Packages")
            || folder.eq_ignore_ascii_case("Programs")
            || folder.eq_ignore_ascii_case("Package Cache")
        {
            continue;
        }
        if let Some(c) = name_matches(app, &folder) {
            v.push((p, c));
        }
    }
    v
}

fn registry_candidates(app: &App, aliases: Option<&'static crate::rules::Rule>) -> Vec<Leftover> {
    let mut out = Vec::new();
    let mut push = |hive: Hive, view: u32, path: String, evidence: &str, confidence: Confidence| {
        let loc = RegLoc {
            hive,
            view,
            path: path.clone(),
        };
        if crate::win::reg::open(&loc).is_err() {
            return;
        }
        let mut item = Leftover::new(
            ItemKind::RegKey,
            loc.full(),
            evidence,
            confidence,
        );
        item.reg = Some(loc);
        out.push(item);
    };

    if let Some(rule) = aliases {
        for rel in rule.regs {
            for (hive, view) in [(Hive::Hkcu, 64u32), (Hive::Hklm, 64u32), (Hive::Hklm, 32u32)] {
                push(
                    hive,
                    view,
                    format!(r"Software\{}", rel),
                    "Known registry location for this program",
                    Confidence::Strong,
                );
            }
        }
    }

    let n = util::normalize(&app.name);
    if n.len() >= 4 {
        for (hive, view) in [(Hive::Hkcu, 64u32), (Hive::Hklm, 64u32), (Hive::Hklm, 32u32)] {
            let Ok(base) = crate::win::reg::open_path(hive, view, "Software") else {
                continue;
            };
            for sub in crate::win::reg::subkeys(&base) {
                let norm = util::normalize(&sub);
                if norm == n || (n.len() >= 6 && norm.contains(&n)) {
                    push(
                        hive,
                        view,
                        format!(r"Software\{}", sub),
                        "Registry key name matches this program",
                        Confidence::Strong,
                    );
                }
            }
        }
    }
    out
}
