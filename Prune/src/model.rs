use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Source {
    Registry,
    Store,
    Scoop,
    Chocolatey,
}

impl Source {
    pub fn label(self) -> &'static str {
        match self {
            Source::Registry => "Desktop",
            Source::Store => "Store",
            Source::Scoop => "Scoop",
            Source::Chocolatey => "Chocolatey",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Hive {
    Hklm,
    Hkcu,
}

impl Hive {
    pub fn label(self) -> &'static str {
        match self {
            Hive::Hklm => "HKLM",
            Hive::Hkcu => "HKCU",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegLoc {
    pub hive: Hive,
    pub view: u32,
    pub path: String,
}

impl RegLoc {
    pub fn full(&self) -> String {
        format!("{}\\{}", self.hive.label(), self.path)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum InstallerKind {
    Msi,
    Inno,
    Nsis,
    Squirrel,
    WiixBurn,
    Unknown,
}

impl InstallerKind {
    pub fn label(self) -> &'static str {
        match self {
            InstallerKind::Msi => "MSI",
            InstallerKind::Inno => "Inno Setup",
            InstallerKind::Nsis => "NSIS",
            InstallerKind::Squirrel => "Squirrel",
            InstallerKind::WiixBurn => "WiX Burn",
            InstallerKind::Unknown => "Unknown",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct App {
    pub id: String,
    pub name: String,
    pub version: Option<String>,
    pub publisher: Option<String>,
    pub install_date: Option<String>,
    pub install_location: Option<String>,
    pub uninstall_string: Option<String>,
    pub quiet_uninstall: Option<String>,
    pub size_bytes: Option<u64>,
    pub source: Source,
    pub reg: Option<RegLoc>,
    pub package_full_name: Option<String>,
    pub installer: InstallerKind,
    pub location_derived: bool,
}

impl App {
    pub fn new(name: String, source: Source) -> Self {
        App {
            id: name.to_lowercase(),
            name,
            version: None,
            publisher: None,
            install_date: None,
            install_location: None,
            uninstall_string: None,
            quiet_uninstall: None,
            size_bytes: None,
            source,
            reg: None,
            package_full_name: None,
            installer: InstallerKind::Unknown,
            location_derived: false,
        }
    }

    pub fn has_uninstaller(&self) -> bool {
        self.uninstall_string.is_some() || self.package_full_name.is_some()
    }

    /// Why this entry looks broken or untrustworthy.
    pub fn issues(&self) -> Vec<&'static str> {
        let mut out = Vec::new();
        match self.source {
            Source::Registry => {
                if self.uninstall_string.is_none() {
                    out.push("No uninstaller registered");
                }
                if let Some(loc) = &self.install_location {
                    if !std::path::Path::new(loc).exists() {
                        out.push("Install folder is missing");
                    }
                } else {
                    out.push("No install location");
                }
            }
            Source::Store => {}
            _ => {}
        }
        if self.version.is_none() {
            out.push("No version recorded");
        }
        out
    }

    pub fn is_orphan(&self) -> bool {
        match self.source {
            Source::Registry => {
                self.uninstall_string.is_none()
                    || self
                        .install_location
                        .as_ref()
                        .map(|p| !std::path::Path::new(p).exists())
                        .unwrap_or(false)
            }
            _ => false,
        }
    }

    pub fn install_date_display(&self) -> String {
        match &self.install_date {
            None => "—".into(),
            Some(d) if d.len() == 8 && d.chars().all(|c| c.is_ascii_digit()) => {
                format!("{}-{}-{}", &d[0..4], &d[4..6], &d[6..8])
            }
            Some(d) => d.clone(),
        }
    }

    pub fn size_display(&self) -> String {
        self.size_bytes
            .map(crate::util::human_size)
            .unwrap_or_else(|| "—".into())
    }

    /// Command that can be run without any user interaction, when known.
    pub fn quiet_command(&self) -> Option<String> {
        if let Some(q) = &self.quiet_uninstall {
            if !q.trim().is_empty() {
                return Some(q.clone());
            }
        }
        let u = self.uninstall_string.as_ref()?;
        let expanded = crate::util::expand_env(u);
        let lower = expanded.to_lowercase();
        if self.installer == InstallerKind::Msi || lower.contains("msiexec") {
            return Some(format!("{} /qn /norestart", expanded));
        }
        let exe = uninstaller_exe(u)?;
        let file = crate::util::file_name_of(std::path::Path::new(&exe)).to_lowercase();
        let switches = if file.starts_with("unins") {
            "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART"
        } else if file.starts_with("uninst") || file.starts_with("uninstall") {
            "/S"
        } else {
            return None;
        };
        Some(format!("\"{}\" {}", exe, switches))
    }
}

/// Split an uninstall command into the executable and the remaining arguments.
pub fn uninstaller_parts(cmd: &str) -> (String, String) {
    let cmd = crate::util::expand_env(cmd).trim().to_string();
    if let Some(rest) = cmd.strip_prefix('"') {
        if let Some(end) = rest.find('"') {
            let exe = rest[..end].to_string();
            let args = rest[end + 1..].trim().to_string();
            return (exe, args);
        }
    }
    let lower = cmd.to_lowercase();
    for ext in [".exe", "msiexec"] {
        if let Some(pos) = lower.find(ext) {
            let end = pos + ext.len();
            return (cmd[..end].to_string(), cmd[end..].trim().to_string());
        }
    }
    (cmd.clone(), String::new())
}

pub fn uninstaller_exe(cmd: &str) -> Option<String> {
    let (exe, _) = uninstaller_parts(cmd);
    let p = std::path::Path::new(&exe);
    if p.exists() {
        Some(exe)
    } else {
        None
    }
}

pub fn detect_installer(a: &App) -> InstallerKind {
    let haystack = format!(
        "{} {} {}",
        a.uninstall_string.clone().unwrap_or_default(),
        a.install_location.clone().unwrap_or_default(),
        a.quiet_uninstall.clone().unwrap_or_default()
    )
    .to_lowercase();
    if haystack.contains("msiexec") {
        return InstallerKind::Msi;
    }
    if haystack.contains("unins000") || haystack.contains("unins001") {
        return InstallerKind::Inno;
    }
    if haystack.contains("uninst.exe") || haystack.contains("uninstall.exe") {
        return InstallerKind::Nsis;
    }
    if haystack.contains("update.exe") || haystack.contains("squirrel") {
        return InstallerKind::Squirrel;
    }
    if haystack.contains("burn") || haystack.contains("wix") {
        return InstallerKind::WiixBurn;
    }
    InstallerKind::Unknown
}
