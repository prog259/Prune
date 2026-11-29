use crate::model::App;
use crate::scan::Leftover;

/// Runs an uninstall command through cmd.exe so registry strings with
/// quotes, spaces and arguments behave the way Windows expects.
pub fn run_command(cmd: &str) -> Result<i32, String> {
    use std::os::windows::process::CommandExt;
    let mut command = std::process::Command::new("cmd.exe");
    // raw_arg keeps the command's own quotes instead of escaping them.
    command.raw_arg("/C");
    command.raw_arg(cmd);
    let status = command
        .status()
        .map_err(|e| format!("Could not start the uninstaller: {}", e))?;
    Ok(status.code().unwrap_or(-1))
}

pub fn uninstall(app: &App) -> Result<i32, String> {
    match &app.uninstall_string {
        Some(cmd) => run_command(cmd),
        None => Err("This program has no uninstaller".into()),
    }
}

pub fn silent_uninstall(app: &App) -> Result<i32, String> {
    match app.quiet_command() {
        Some(cmd) => run_command(&cmd),
        None => Err(format!(
            "No silent uninstall is known for {}. Its installer type is {}",
            app.name,
            app.installer.label()
        )),
    }
}

pub fn scan_leftovers(app: &App, apps: &[App]) -> Vec<Leftover> {
    let mut sink = |_: &str| {};
    crate::scan::scan(app, apps, &mut sink)
}

/// Applies a plan, elevating through UAC first when the current process is not
/// running as administrator. The heavy lifting always happens in one place.
pub fn apply_plan(plan: &crate::ops::Plan) -> Result<crate::ops::Journal, String> {
    if crate::win::is_elevated() || !plan.needs_elevation() {
        return Ok(crate::ops::apply(plan));
    }
    let text = serde_json::to_string_pretty(plan).map_err(|e| e.to_string())?;
    let file = std::env::temp_dir().join(format!("prune-plan-{}.json", plan.id));
    std::fs::write(&file, text).map_err(|e| e.to_string())?;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let args = format!("--apply \"{}\"", file.display());
    let result = crate::win::run_elevated(&exe, &args);
    let _ = std::fs::remove_file(&file);
    result?;
    let journal_path = crate::util::journal_dir().join(format!("{}.json", plan.id));
    let text = std::fs::read_to_string(&journal_path)
        .map_err(|_| "The elevated operation did not report back".to_string())?;
    serde_json::from_str(&text).map_err(|_| "The operation report could not be read".to_string())
}

