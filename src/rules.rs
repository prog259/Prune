use crate::model::App;

pub struct Rule {
    pub key: &'static str,
    /// Relative to AppData, LocalAppData and ProgramData.
    pub dirs: &'static [&'static str],
    /// Relative to HKCU\Software and HKLM\Software.
    pub regs: &'static [&'static str],
}

/// Built-in knowledge for common programs. This replaces the old remote rule server:
/// it ships inside the executable and needs no network.
pub const RULES: &[Rule] = &[
    Rule { key: "googlechrome", dirs: &[r"Google\Chrome"], regs: &[r"Google\Chrome"] },
    Rule { key: "mozillafirefox", dirs: &[r"Mozilla\Firefox"], regs: &[r"Mozilla\Firefox"] },
    Rule { key: "microsoftedge", dirs: &[r"Microsoft\Edge"], regs: &[r"Microsoft\Edge"] },
    Rule { key: "visualstudiocode", dirs: &["Code", "Visual Studio Code"], regs: &["Code"] },
    Rule { key: "vscode", dirs: &["Code"], regs: &["Code"] },
    Rule { key: "7zip", dirs: &["7-Zip"], regs: &["7-Zip"] },
    Rule { key: "notepadplusplus", dirs: &["Notepad++"], regs: &["Notepad++"] },
    Rule { key: "vlcmediaplayer", dirs: &["vlc"], regs: &["vlc"] },
    Rule { key: "discord", dirs: &["Discord"], regs: &["Discord"] },
    Rule { key: "spotify", dirs: &["Spotify"], regs: &["Spotify"] },
    Rule { key: "slack", dirs: &["Slack"], regs: &["Slack"] },
    Rule { key: "zoom", dirs: &["Zoom"], regs: &["Zoom"] },
    Rule { key: "obsstudio", dirs: &["obs-studio"], regs: &["OBS Studio"] },
    Rule { key: "steam", dirs: &["Steam"], regs: &[r"Valve\Steam"] },
    Rule { key: "gimp", dirs: &["GIMP"], regs: &["GIMP"] },
    Rule { key: "inkscape", dirs: &["Inkscape"], regs: &["Inkscape"] },
    Rule { key: "audacity", dirs: &["audacity"], regs: &["Audacity"] },
    Rule { key: "libreoffice", dirs: &["LibreOffice"], regs: &["LibreOffice"] },
    Rule { key: "putty", dirs: &[r"SimonTatham\PuTTY"], regs: &[r"SimonTatham\PuTTY"] },
    Rule { key: "git", dirs: &["Git"], regs: &["GitForWindows"] },
    Rule { key: "python", dirs: &["Python"], regs: &["Python"] },
    Rule { key: "nodejs", dirs: &["Node"], regs: &["Node.js"] },
    Rule { key: "powertoys", dirs: &[r"Microsoft\PowerToys"], regs: &[] },
    Rule { key: "windowsterminal", dirs: &[r"Microsoft\Windows Terminal"], regs: &[] },
    Rule { key: "firefox", dirs: &[r"Mozilla\Firefox"], regs: &[r"Mozilla\Firefox"] },
];

pub fn rule_for(app: &App) -> Option<&'static Rule> {
    let n = crate::util::normalize(&app.name);
    if n.is_empty() {
        return None;
    }
    if let Some(r) = RULES.iter().find(|r| r.key == n) {
        return Some(r);
    }
    RULES
        .iter()
        .filter(|r| r.key.len() >= 5 && n.contains(r.key))
        .max_by_key(|r| r.key.len())
}
