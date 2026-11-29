mod ui;

use crate::engine;
use crate::model::{App, RegLoc};
use crate::ops::{self, Action, Plan};
use crate::scan::{Confidence, Leftover};
use crate::util;
use crossterm::event::{
    self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEvent, KeyEventKind,
    KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;
use std::collections::HashSet;
use std::io::stdout;
use std::sync::mpsc::{channel, Receiver};
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    All,
    Desktop,
    Store,
    Packages,
    Orphans,
}

impl Filter {
    fn next(self) -> Self {
        match self {
            Filter::All => Filter::Desktop,
            Filter::Desktop => Filter::Store,
            Filter::Store => Filter::Packages,
            Filter::Packages => Filter::Orphans,
            Filter::Orphans => Filter::All,
        }
    }
    fn label(self) -> &'static str {
        match self {
            Filter::All => "all",
            Filter::Desktop => "desktop",
            Filter::Store => "store",
            Filter::Packages => "packages",
            Filter::Orphans => "orphans",
        }
    }
    fn matches(self, a: &App) -> bool {
        match self {
            Filter::All => true,
            Filter::Desktop => a.source == crate::model::Source::Registry,
            Filter::Store => a.source == crate::model::Source::Store,
            Filter::Packages => {
                matches!(
                    a.source,
                    crate::model::Source::Scoop | crate::model::Source::Chocolatey
                )
            }
            Filter::Orphans => a.is_orphan(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sort {
    Name,
    Size,
    Date,
    Publisher,
}

impl Sort {
    fn next(self) -> Self {
        match self {
            Sort::Name => Sort::Size,
            Sort::Size => Sort::Date,
            Sort::Date => Sort::Publisher,
            Sort::Publisher => Sort::Name,
        }
    }
    fn label(self) -> &'static str {
        match self {
            Sort::Name => "name",
            Sort::Size => "size",
            Sort::Date => "date",
            Sort::Publisher => "publisher",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    List,
    Actions,
}

pub struct ActionItem {
    pub label: &'static str,
    pub hint: &'static str,
    pub enabled: bool,
}

pub enum Modal {
    Confirm {
        title: String,
        body: Vec<String>,
        danger: bool,
        intent: Intent,
    },
    Progress {
        title: String,
        log: Vec<String>,
        rx: Option<Receiver<Msg>>,
        done: bool,
    },
    Leftovers {
        items: Vec<Leftover>,
        cursor: usize,
        permanent: bool,
        app_name: String,
        entry: Option<RegLoc>,
        kill_root: Option<String>,
        action: Action,
    },
    Menu {
        title: String,
        items: Vec<MenuItem>,
        cursor: usize,
        filter: String,
        filterable: bool,
    },
    Message {
        title: String,
        body: Vec<String>,
        error: bool,
        scroll: u16,
    },
    Help,
}

pub struct MenuItem {
    pub label: String,
    pub detail: String,
    pub intent: Intent,
    pub danger: bool,
}

pub enum Intent {
    Uninstall(String),
    Force(String),
    RemoveEntry(String),
    Restore(String),
    Purge(String),
    Quarantine,
    History,
    ToggleFilter,
    CycleSort,
    Help,
    Refresh,
    Quit,
    Dismiss,
}

pub enum Effect {
    None,
    Quit,
    RunUninstaller(String),
    StartScan {
        app_id: String,
        action: Action,
        entry: Option<RegLoc>,
        kill_root: Option<String>,
    },
    BatchRun(Vec<String>),
    Apply(Box<Plan>),
    Open(String),
    Reload,
    Dismiss,
}

pub enum Msg {
    Log(String),
    Apps(Vec<App>),
    Scan {
        app_id: String,
        items: Vec<Leftover>,
        entry: Option<RegLoc>,
        kill_root: Option<String>,
        action: Action,
    },
    Batch {
        items: Vec<Leftover>,
    },
}

pub struct Ui {
    pub apps: Vec<App>,
    pub view: Vec<usize>,
    pub sel: usize,
    pub marks: HashSet<String>,
    pub query: String,
    pub searching: bool,
    pub filter: Filter,
    pub sort: Sort,
    pub focus: Focus,
    pub action: usize,
    pub modal: Option<Modal>,
    pub status: String,
    pub error: bool,
    pub tick: usize,
    pub list_offset: usize,
    pub list_area: ratatui::layout::Rect,
    pub loading: bool,
}

impl Ui {
    fn new() -> Self {
        Ui {
            apps: Vec::new(),
            view: Vec::new(),
            sel: 0,
            marks: HashSet::new(),
            query: String::new(),
            searching: false,
            filter: Filter::All,
            sort: Sort::Name,
            focus: Focus::List,
            action: 0,
            modal: Some(Modal::Progress {
                title: "Reading installed programs".into(),
                log: vec!["Looking at the registry, the Store and package managers...".into()],
                rx: None,
                done: false,
            }),
            status: String::new(),
            error: false,
            tick: 0,
            list_offset: 0,
            list_area: ratatui::layout::Rect::default(),
            loading: true,
        }
    }

    pub fn selected_app(&self) -> Option<&App> {
        self.view.get(self.sel).and_then(|i| self.apps.get(*i))
    }

    pub fn actions(&self) -> Vec<ActionItem> {
        let app = self.selected_app();
        let has = app.is_some();
        let uninstallable = app.map(|a| a.has_uninstaller()).unwrap_or(false);
        let orphan = app.map(|a| a.is_orphan()).unwrap_or(false);
        let registry = app.map(|a| a.reg.is_some()).unwrap_or(false);
        vec![
            ActionItem { label: "Uninstall", hint: "u  Enter", enabled: uninstallable },
            ActionItem { label: "Force removal", hint: "F", enabled: has },
            ActionItem { label: "Scan for leftovers", hint: "s", enabled: has },
            ActionItem { label: "Open install folder", hint: "o", enabled: has },
            ActionItem { label: "Remove registry entry", hint: "d", enabled: registry && orphan },
            ActionItem {
                label: "Batch uninstall marked",
                hint: "b",
                enabled: !self.marks.is_empty(),
            },
            ActionItem { label: "Quarantine", hint: "q", enabled: true },
            ActionItem { label: "History", hint: "i", enabled: true },
            ActionItem { label: "Refresh list", hint: "F5", enabled: true },
        ]
    }

    fn rebuild(&mut self) {
        let q = util::normalize(&self.query);
        let mut idx: Vec<usize> = self
            .apps
            .iter()
            .enumerate()
            .filter(|(_, a)| self.filter.matches(a))
            .filter(|(_, a)| {
                q.is_empty()
                    || util::normalize(&a.name).contains(&q)
                    || a.publisher
                        .as_ref()
                        .map(|p| util::normalize(p).contains(&q))
                        .unwrap_or(false)
            })
            .map(|(i, _)| i)
            .collect();
        match self.sort {
            Sort::Name => idx.sort_by(|a, b| {
                self.apps[*a]
                    .name
                    .to_lowercase()
                    .cmp(&self.apps[*b].name.to_lowercase())
            }),
            Sort::Size => idx.sort_by(|a, b| {
                self.apps[*b]
                    .size_bytes
                    .unwrap_or(0)
                    .cmp(&self.apps[*a].size_bytes.unwrap_or(0))
            }),
            Sort::Date => idx.sort_by(|a, b| {
                self.apps[*b]
                    .install_date
                    .clone()
                    .unwrap_or_default()
                    .cmp(&self.apps[*a].install_date.clone().unwrap_or_default())
            }),
            Sort::Publisher => idx.sort_by(|a, b| {
                let pa = self.apps[*a].publisher.clone().unwrap_or_default().to_lowercase();
                let pb = self.apps[*b].publisher.clone().unwrap_or_default().to_lowercase();
                pa.cmp(&pb).then(
                    self.apps[*a]
                        .name
                        .to_lowercase()
                        .cmp(&self.apps[*b].name.to_lowercase()),
                )
            }),
        }
        self.view = idx;
        if self.sel >= self.view.len() {
            self.sel = self.view.len().saturating_sub(1);
        }
        if self.action >= 9 {
            self.action = 0;
        }
    }

    fn clamp(&mut self) {
        if self.view.is_empty() {
            self.sel = 0;
        } else if self.sel >= self.view.len() {
            self.sel = self.view.len() - 1;
        }
    }

    fn top_actions(&self) -> Vec<ActionItem> {
        self.actions()
    }

    fn run_action(&mut self, idx: usize) -> Effect {
        let actions = self.actions();
        let Some(item) = actions.get(idx) else {
            return Effect::None;
        };
        if !item.enabled {
            self.set_status("That action is not available for this program", true);
            return Effect::None;
        }
        let app = match self.selected_app() {
            Some(a) => (a.id.clone(), a.name.clone(), a.install_location.clone(), a.uninstall_string.clone(), a.has_uninstaller(), a.reg.clone()),
            None => return Effect::None,
        };
        match item.label {
            "Uninstall" => {
                let cmd = app.3.clone().unwrap_or_default();
                self.modal = Some(Modal::Confirm {
                    title: format!("Uninstall {}", util::truncate(&app.1, 48)),
                    body: vec![
                        "Prune will start the program's own uninstaller.".into(),
                        "When it finishes, Prune scans for what it left behind.".into(),
                        String::new(),
                        format!("Command: {}", util::truncate(&cmd, 160)),
                    ],
                    danger: true,
                    intent: Intent::Uninstall(app.0),
                });
                Effect::None
            }
            "Force removal" => {
                self.modal = Some(Modal::Confirm {
                    title: format!("Force removal: {}", util::truncate(&app.1, 40)),
                    body: vec![
                        "The program's own uninstaller will not be used.".into(),
                        "Prune scans for its files, folders, shortcuts and registry keys,".into(),
                        "shows you every item, and only then removes what you confirm.".into(),
                        String::new(),
                        "This is for programs whose uninstaller is broken or missing.".into(),
                    ],
                    danger: true,
                    intent: Intent::Force(app.0),
                });
                Effect::None
            }
            "Scan for leftovers" => Effect::StartScan {
                app_id: app.0,
                action: Action::Clean,
                entry: None,
                kill_root: app.2,
            },
            "Open install folder" => match app.2 {
                Some(p) => Effect::Open(p),
                None => {
                    self.set_status("No install folder is recorded for this program", true);
                    Effect::None
                }
            },
            "Remove registry entry" => {
                if let Some(reg) = app.5 {
                    self.modal = Some(Modal::Confirm {
                        title: "Remove the uninstall entry".into(),
                        body: vec![
                            format!("{} is no longer installed, but it is still listed.", app.1),
                            String::new(),
                            format!("Key: {}", reg.full()),
                            String::new(),
                            "The key is exported to quarantine first, so it can be restored.".into(),
                        ],
                        danger: true,
                        intent: Intent::RemoveEntry(app.0),
                    });
                }
                Effect::None
            }
            "Batch uninstall marked" => {
                let ids: Vec<String> = self
                    .apps
                    .iter()
                    .filter(|a| self.marks.contains(&a.id))
                    .map(|a| a.id.clone())
                    .collect();
                Effect::BatchRun(ids)
            }
            "Quarantine" => {
                self.modal = Some(Modal::Menu {
                    title: "Quarantine".into(),
                    items: quarantine_items(),
                    cursor: 0,
                    filter: String::new(),
                    filterable: false,
                });
                Effect::None
            }
            "History" => {
                self.modal = Some(Modal::Menu {
                    title: "Activity history".into(),
                    items: history_items(),
                    cursor: 0,
                    filter: String::new(),
                    filterable: false,
                });
                Effect::None
            }
            "Refresh list" => Effect::Reload,
            _ => Effect::None,
        }
    }

    fn set_status(&mut self, s: &str, error: bool) {
        self.status = s.to_string();
        self.error = error;
    }

    fn open_actions_menu(&mut self) {
        let name = self.selected_app().map(|a| a.name.clone()).unwrap_or_default();
        let items: Vec<MenuItem> = self
            .actions()
            .iter()
            .enumerate()
            .map(|(i, a)| MenuItem {
                label: a.label.to_string(),
                detail: if a.enabled { a.hint.to_string() } else { "unavailable".into() },
                intent: Intent::Dismiss,
                danger: i == 1,
            })
            .collect();
        self.modal = Some(Modal::Menu {
            title: format!("Actions for {}", util::truncate(&name, 40)),
            items,
            cursor: 0,
            filter: String::new(),
            filterable: false,
        });
    }
}

fn quarantine_items() -> Vec<MenuItem> {
    let mut out = Vec::new();
    for j in ops::history().into_iter().filter(|j| j.restorable() > 0 && !j.restored) {
        out.push(MenuItem {
            label: format!("{}  ({})", j.app_name, j.id),
            detail: format!(
                "{} item(s), {}  -  Enter restores everything",
                j.restorable(),
                util::human_size(j.size())
            ),
            intent: Intent::Restore(j.id.clone()),
            danger: false,
        });
        out.push(MenuItem {
            label: format!("Delete quarantined data for {}", j.app_name),
            detail: format!("{}  -  this cannot be undone", j.id),
            intent: Intent::Purge(j.id.clone()),
            danger: true,
        });
    }
    if out.is_empty() {
        out.push(MenuItem {
            label: "Quarantine is empty".into(),
            detail: "Removed items stay here until you delete them".into(),
            intent: Intent::Dismiss,
            danger: false,
        });
    }
    out
}

fn history_items() -> Vec<MenuItem> {
    let mut out = Vec::new();
    for j in ops::history() {
        out.push(MenuItem {
            label: format!(
                "{}  {:<40} {}",
                j.timestamp,
                util::truncate(&j.app_name, 40),
                j.action.label()
            ),
            detail: format!(
                "{} removed, {} failed, {}{}",
                j.removed(),
                j.failed(),
                util::human_size(j.size()),
                if j.restored { "  (restored)" } else { "" }
            ),
            intent: Intent::Dismiss,
            danger: false,
        });
    }
    if out.is_empty() {
        out.push(MenuItem {
            label: "No operations yet".into(),
            detail: String::new(),
            intent: Intent::Dismiss,
            danger: false,
        });
    }
    out
}

pub fn run() -> i32 {
    let mut ui = Ui::new();
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let mut send_log = |s: &str| {
            let _ = tx.send(Msg::Log(s.to_string()));
        };
        let apps = crate::discover::discover(&mut send_log);
        let _ = tx.send(Msg::Apps(apps));
    });
    if let Some(Modal::Progress { rx: slot, .. }) = &mut ui.modal {
        *slot = Some(rx);
    }
    let res = event_loop(&mut ui);
    match res {
        Ok(code) => code,
        Err(e) => {
            eprintln!("Prune could not start: {}", e);
            1
        }
    }
}

struct TerminalGuard;

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        let _ = execute!(stdout(), LeaveAlternateScreen, DisableMouseCapture, crossterm::cursor::Show);
    }
}

fn event_loop(ui: &mut Ui) -> std::io::Result<i32> {
    enable_raw_mode()?;
    let mut out = stdout();
    execute!(out, EnterAlternateScreen, EnableMouseCapture)?;
    let _guard = TerminalGuard;
    let backend = CrosstermBackend::new(stdout());
    let mut terminal = Terminal::new(backend)?;
    terminal.clear()?;

    loop {
        terminal.draw(|f| ui::draw(f, ui))?;
        ui.tick += 1;
        let mut effect = Effect::None;
        if event::poll(Duration::from_millis(60))? {
            match event::read()? {
                Event::Key(k) if k.kind != KeyEventKind::Release => {
                    effect = handle_key(ui, k);
                }
                Event::Mouse(m) => {
                    effect = handle_mouse(ui, m);
                }
                Event::Resize(_, _) => terminal.clear()?,
                _ => {}
            }
        }
        ui.poll_background();
        if matches!(effect, Effect::None) {
            continue;
        }
        match effect {
            Effect::Quit => return Ok(0),
            Effect::Open(path) => match crate::win::open_in_explorer(std::path::Path::new(&path)) {
                Ok(()) => ui.set_status("Opened in Explorer", false),
                Err(e) => ui.set_status(&e, true),
            },
            Effect::Reload => {
                restart_scan(ui, None);
            }
            Effect::RunUninstaller(id) => {
                run_uninstaller(ui, &mut terminal, &id)?;
            }
            Effect::BatchRun(ids) => {
                batch_run(ui, &mut terminal, &ids)?;
            }
            Effect::StartScan {
                app_id,
                action,
                entry,
                kill_root,
            } => {
                start_scan(ui, app_id, action, entry, kill_root);
            }
            Effect::Apply(plan) => {
                apply_with_elevation(ui, &mut terminal, *plan)?;
            }
            Effect::None => {}
        }
    }
}

fn restart_scan(ui: &mut Ui, _unused: Option<()>) {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let mut send_log = |s: &str| {
            let _ = tx.send(Msg::Log(s.to_string()));
        };
        let apps = crate::discover::discover(&mut send_log);
        let _ = tx.send(Msg::Apps(apps));
    });
    ui.apps.clear();
    ui.view.clear();
    ui.marks.clear();
    ui.loading = true;
    ui.modal = Some(Modal::Progress {
        title: "Reading installed programs".into(),
        log: vec![],
        rx: Some(rx),
        done: false,
    });
}

fn start_scan(
    ui: &mut Ui,
    app_id: String,
    action: Action,
    entry: Option<RegLoc>,
    kill_root: Option<String>,
) {
    let Some(app) = ui.apps.iter().find(|a| a.id == app_id).cloned() else {
        return;
    };
    let apps = ui.apps.clone();
    let name = app.name.clone();
    let (tx, rx) = channel();
    let id = app_id.clone();
    std::thread::spawn(move || {
        let mut send_log = |s: &str| {
            let _ = tx.send(Msg::Log(s.to_string()));
        };
        let items = crate::scan::scan(&app, &apps, &mut send_log);
        let _ = tx.send(Msg::Scan {
            app_id: id,
            items,
            entry,
            kill_root,
            action,
        });
    });
    ui.modal = Some(Modal::Progress {
        title: format!("Scanning {}", util::truncate(&name, 44)),
        log: vec![],
        rx: Some(rx),
        done: false,
    });
}

fn start_batch_scan(ui: &mut Ui, ids: Vec<String>) {
    let apps = ui.apps.clone();
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let mut all = Vec::new();
        let mut send_log = |s: &str| {
            let _ = tx.send(Msg::Log(s.to_string()));
        };
        for id in ids {
            if let Some(app) = apps.iter().find(|a| a.id == id) {
                send_log(&format!("Scanning {}", app.name));
                all.extend(crate::scan::scan(app, &apps, &mut send_log));
            }
        }
        let _ = tx.send(Msg::Batch { items: all });
    });
    ui.modal = Some(Modal::Progress {
        title: "Scanning the marked programs".into(),
        log: vec![],
        rx: Some(rx),
        done: false,
    });
}

fn run_uninstaller(
    ui: &mut Ui,
    terminal: &mut Terminal<CrosstermBackend<std::io::Stdout>>,
    id: &str,
) -> std::io::Result<()> {
    let Some(app) = ui.apps.iter().find(|a| a.id == id).cloned() else {
        return Ok(());
    };
    let Some(cmd) = app.uninstall_string.clone() else {
        ui.set_status("This program has no uninstaller", true);
        return Ok(());
    };
    suspend(terminal)?;
    println!("\nUninstalling {}...\n", app.name);
    println!("Command: {}\n", cmd);
    let result = engine::run_command(&cmd);
    match &result {
        Ok(code) => println!("\nThe uninstaller finished with exit code {}.", code),
        Err(e) => println!("\n{}", e),
    }
    print!("\nScanning for leftovers. Press Enter to continue.");
    use std::io::Write;
    let _ = std::io::stdout().flush();
    let mut line = String::new();
    let _ = std::io::stdin().read_line(&mut line);
    resume(terminal)?;
    start_scan(ui, id.to_string(), Action::Clean, app.reg.clone(), app.install_location.clone());
    Ok(())
}

fn batch_run(
    ui: &mut Ui,
    terminal: &mut Terminal<CrosstermBackend<std::io::Stdout>>,
    ids: &[String],
) -> std::io::Result<()> {
    let apps: Vec<App> = ui
        .apps
        .iter()
        .filter(|a| ids.contains(&a.id) && a.uninstall_string.is_some())
        .cloned()
        .collect();
    if apps.is_empty() {
        ui.set_status("None of the marked programs has an uninstaller", true);
        return Ok(());
    }
    suspend(terminal)?;
    println!("\nUninstalling {} program(s). Each uninstaller runs in turn.\n", apps.len());
    for (i, app) in apps.iter().enumerate() {
        println!("[{}/{}] {}", i + 1, apps.len(), app.name);
        if let Some(cmd) = &app.uninstall_string {
            match engine::run_command(cmd) {
                Ok(code) => println!("      finished with exit code {}", code),
                Err(e) => println!("      {}", e),
            }
        }
    }
    print!("\nPress Enter to scan for leftovers.");
    use std::io::Write;
    let _ = std::io::stdout().flush();
    let mut line = String::new();
    let _ = std::io::stdin().read_line(&mut line);
    resume(terminal)?;
    start_batch_scan(ui, ids.to_vec());
    Ok(())
}

fn apply_with_elevation(
    ui: &mut Ui,
    terminal: &mut Terminal<CrosstermBackend<std::io::Stdout>>,
    plan: Plan,
) -> std::io::Result<()> {
    suspend(terminal)?;
    println!(
        "\n{} item(s) from {}. This needs administrator rights.",
        plan.selected().len(),
        plan.app_name
    );
    println!("If Windows asks for permission, choose Yes.\n");
    let result = engine::apply_plan(&plan);
    match result {
        Ok(j) => {
            println!("Removed {} item(s), {} failed.", j.removed(), j.failed());
            for e in j.errors.iter().take(10) {
                println!("  {}", e);
            }
            if j.restorable() > 0 {
                println!("\nYou can undo this from Quarantine.");
            }
            ui.modal = Some(Modal::Message {
                title: "Cleanup finished".into(),
                body: {
                    let mut b = vec![
                        format!("{} removed", j.removed()),
                        format!("{} failed", j.failed()),
                        format!("{} moved to quarantine", j.restorable()),
                        String::new(),
                        format!("Operation {}", j.id),
                    ];
                    b.extend(j.errors.iter().take(6).cloned());
                    b
                },
                error: j.failed() > 0,
                scroll: 0,
            });
            ui.marks.clear();
        }
        Err(e) => {
            println!("{}", e);
            ui.modal = Some(Modal::Message {
                title: "Nothing was removed".into(),
                body: vec![e],
                error: true,
                scroll: 0,
            });
        }
    }
    print!("\nPress Enter to return to Prune.");
    use std::io::Write;
    let _ = std::io::stdout().flush();
    let mut line = String::new();
    let _ = std::io::stdin().read_line(&mut line);
    resume(terminal)?;
    restart_scan(ui, None);
    Ok(())
}

fn suspend(terminal: &mut Terminal<CrosstermBackend<std::io::Stdout>>) -> std::io::Result<()> {
    disable_raw_mode()?;
    execute!(stdout(), LeaveAlternateScreen, DisableMouseCapture, crossterm::cursor::Show)?;
    terminal.clear()?;
    Ok(())
}

fn resume(terminal: &mut Terminal<CrosstermBackend<std::io::Stdout>>) -> std::io::Result<()> {
    enable_raw_mode()?;
    execute!(stdout(), EnterAlternateScreen, EnableMouseCapture, crossterm::cursor::Hide)?;
    terminal.clear()?;
    Ok(())
}

impl Ui {
    fn poll_background(&mut self) {
        let Some(mut modal) = self.modal.take() else {
            return;
        };
        let mut next: Option<Modal> = None;
        let mut close = false;
        if let Modal::Progress { log, rx, done, .. } = &mut modal {
            let mut finished = false;
            if let Some(rx) = rx {
                while let Ok(msg) = rx.try_recv() {
                    match msg {
                        Msg::Log(s) => log.push(s),
                        Msg::Apps(apps) => {
                            self.apps = apps;
                            self.loading = false;
                            self.rebuild();
                            self.marks.retain(|id| self.apps.iter().any(|a| &a.id == id));
                            self.status = format!("{} programs found", self.apps.len());
                            finished = true;
                            close = true;
                        }
                        Msg::Scan {
                            app_id,
                            items,
                            entry,
                            kill_root,
                            action,
                        } => {
                            finished = true;
                            let name = self
                                .apps
                                .iter()
                                .find(|a| a.id == app_id)
                                .map(|a| a.name.clone())
                                .unwrap_or_default();
                            if items.is_empty() {
                                next = Some(Modal::Message {
                                    title: "Nothing left behind".into(),
                                    body: vec![format!(
                                        "No leftover files or registry keys were found for {}.",
                                        name
                                    )],
                                    error: false,
                                    scroll: 0,
                                });
                            } else {
                                next = Some(Modal::Leftovers {
                                    items,
                                    cursor: 0,
                                    permanent: false,
                                    app_name: name,
                                    entry,
                                    kill_root,
                                    action,
                                });
                            }
                        }
                        Msg::Batch { items } => {
                            finished = true;
                            if items.is_empty() {
                                next = Some(Modal::Message {
                                    title: "Nothing left behind".into(),
                                    body: vec!["No leftovers were found.".into()],
                                    error: false,
                                    scroll: 0,
                                });
                            } else {
                                next = Some(Modal::Leftovers {
                                    items,
                                    cursor: 0,
                                    permanent: false,
                                    app_name: "marked programs".into(),
                                    entry: None,
                                    kill_root: None,
                                    action: Action::Clean,
                                });
                            }
                        }
                    }
                }
            }
            if log.len() > 6 {
                let skip = log.len() - 6;
                log.drain(0..skip);
            }
            if finished {
                *done = true;
            }
        }
        if let Some(m) = next {
            self.modal = Some(m);
        } else if !close {
            self.modal = Some(modal);
        }
    }
}

fn shift(ui: &mut Ui, delta: isize) {
    if ui.view.is_empty() {
        return;
    }
    let n = ui.view.len() as isize;
    ui.sel = (ui.sel as isize + delta).clamp(0, n - 1) as usize;
}

fn handle_key(ui: &mut Ui, key: KeyEvent) -> Effect {
    if key.modifiers.contains(KeyModifiers::CONTROL) {
        match key.code {
            KeyCode::Char('c') | KeyCode::Char('q') => return Effect::Quit,
            KeyCode::Char('p') if ui.modal.is_none() => {
                open_palette(ui);
                return Effect::None;
            }
            KeyCode::Char('r') if ui.modal.is_none() => return Effect::Reload,
            _ => {}
        }
    }
    if ui.modal.is_some() {
        return handle_modal_key(ui, key);
    }

    if ui.searching {
        match key.code {
            KeyCode::Esc => {
                if ui.query.is_empty() {
                    ui.searching = false;
                } else {
                    ui.query.clear();
                    ui.rebuild();
                }
            }
            KeyCode::Enter => ui.searching = false,
            KeyCode::Backspace => {
                ui.query.pop();
                ui.rebuild();
            }
            KeyCode::Up => shift(ui, -1),
            KeyCode::Down => shift(ui, 1),
            KeyCode::PageUp => shift(ui, -10),
            KeyCode::PageDown => shift(ui, 10),
            KeyCode::Home => ui.sel = 0,
            KeyCode::End => ui.sel = ui.view.len().saturating_sub(1),
            KeyCode::Char(c) if !c.is_control() => {
                ui.query.push(c);
                ui.rebuild();
            }
            _ => {}
        }
        return Effect::None;
    }

    if key.code == KeyCode::F(1) || key.code == KeyCode::Char('?') {
        ui.modal = Some(Modal::Help { scroll: 0 });
        return Effect::None;
    }
    if key.code == KeyCode::F(5) {
        return Effect::Reload;
    }

    if ui.focus == Focus::Actions {
        match key.code {
            KeyCode::Up | KeyCode::Char('k') => {
                ui.action = ui.action.saturating_sub(1);
            }
            KeyCode::Down | KeyCode::Char('j') => {
                if ui.action + 1 < ui.actions().len() {
                    ui.action += 1;
                }
            }
            KeyCode::Tab | KeyCode::BackTab => {
                ui.focus = Focus::List;
            }
            KeyCode::Enter => return ui.run_action(ui.action),
            KeyCode::Esc => ui.focus = Focus::List,
            _ => {}
        }
        return Effect::None;
    }

    match key.code {
        KeyCode::Up | KeyCode::Char('k') => shift(ui, -1),
        KeyCode::Down | KeyCode::Char('j') => shift(ui, 1),
        KeyCode::PageUp => shift(ui, -10),
        KeyCode::PageDown => shift(ui, 10),
        KeyCode::Home => ui.sel = 0,
        KeyCode::End => ui.sel = ui.view.len().saturating_sub(1),
        KeyCode::Tab | KeyCode::BackTab => {
            ui.focus = Focus::Actions;
            ui.action = 0;
        }
        KeyCode::Enter => return ui.run_action(0),
        KeyCode::Esc => {
            ui.query.clear();
            ui.rebuild();
        }
        KeyCode::Char(' ') => {
            if let Some(app) = ui.selected_app() {
                let id = app.id.clone();
                if !ui.marks.remove(&id) {
                    ui.marks.insert(id);
                }
            }
        }
        KeyCode::Char('u') => return ui.run_action(0),
        KeyCode::Char('F') => return ui.run_action(1),
        KeyCode::Char('s') => return ui.run_action(2),
        KeyCode::Char('o') => return ui.run_action(3),
        KeyCode::Char('d') => return ui.run_action(4),
        KeyCode::Char('b') => return ui.run_action(5),
        KeyCode::Char('q') => return ui.run_action(6),
        KeyCode::Char('i') => return ui.run_action(7),
        KeyCode::Char('f') => {
            ui.filter = ui.filter.next();
            ui.rebuild();
        }
        KeyCode::Char('t') => {
            ui.sort = ui.sort.next();
            ui.rebuild();
        }
        KeyCode::Char(c) if !c.is_control() && !c.is_ascii_whitespace() => {
            ui.searching = true;
            ui.query.clear();
            ui.query.push(c);
            ui.rebuild();
        }
        _ => {}
    }
    Effect::None
}

fn handle_modal_key(ui: &mut Ui, key: KeyEvent) -> Effect {
    if matches!(ui.modal, Some(Modal::Progress { .. })) {
        return Effect::None;
    }
    let Some(modal) = ui.modal.take() else {
        return Effect::None;
    };
    match modal {
        Modal::Progress { .. } => Effect::None,
        Modal::Confirm { title, body, danger, intent } => match key.code {
            KeyCode::Enter | KeyCode::Char('y') | KeyCode::Char('Y') => run_intent(ui, intent),
            KeyCode::Esc
            | KeyCode::Char('n')
            | KeyCode::Char('N')
            | KeyCode::Char('q')
            | KeyCode::Char('Q') => Effect::None,
            _ => {
                ui.modal = Some(Modal::Confirm {
                    title,
                    body,
                    danger,
                    intent,
                });
                Effect::None
            }
        },
        Modal::Leftovers {
            mut items,
            mut cursor,
            permanent,
            app_name,
            entry,
            kill_root,
            action,
        } => {
            match key.code {
                KeyCode::Up | KeyCode::Char('k') => cursor = cursor.saturating_sub(1),
                KeyCode::Down | KeyCode::Char('j') => {
                    if cursor + 1 < items.len() {
                        cursor += 1;
                    }
                }
                KeyCode::PageUp => cursor = cursor.saturating_sub(8),
                KeyCode::PageDown => cursor = (cursor + 8).min(items.len().saturating_sub(1)),
                KeyCode::Home => cursor = 0,
                KeyCode::End => cursor = items.len().saturating_sub(1),
                KeyCode::Char(' ') => {
                    if let Some(item) = items.get_mut(cursor) {
                        if item.confidence != Confidence::Weak {
                            item.selected = !item.selected;
                        }
                    }
                }
                KeyCode::Char('a') => {
                    for item in items.iter_mut() {
                        if item.confidence != Confidence::Weak {
                            item.selected = true;
                        }
                    }
                }
                KeyCode::Char('n') => {
                    for item in items.iter_mut() {
                        item.selected = false;
                    }
                }
                KeyCode::Char('p') => {
                    let permanent = !permanent;
                    ui.modal = Some(Modal::Leftovers {
                        items,
                        cursor,
                        permanent,
                        app_name,
                        entry,
                        kill_root,
                        action,
                    });
                    return Effect::None;
                }
                KeyCode::Enter => {
                    let chosen = items
                        .iter()
                        .filter(|i| i.selected && i.confidence != Confidence::Weak)
                        .count();
                    if chosen == 0 {
                        ui.set_status("Nothing is selected, so nothing will be removed", true);
                        ui.modal = Some(Modal::Leftovers {
                            items,
                            cursor,
                            permanent,
                            app_name,
                            entry,
                            kill_root,
                            action,
                        });
                        return Effect::None;
                    }
                    let app = ui
                        .apps
                        .iter()
                        .find(|a| a.name == app_name)
                        .cloned()
                        .unwrap_or_else(|| {
                            crate::model::App::new(app_name.clone(), crate::model::Source::Registry)
                        });
                    let mut plan = Plan::new(&app, action, permanent);
                    let excluded: HashSet<String> = if app_name == "marked programs" {
                        ui.marks.clone()
                    } else {
                        std::iter::once(app.id.clone()).collect()
                    };
                    plan.keep = ui
                        .apps
                        .iter()
                        .filter(|a| !excluded.contains(&a.id))
                        .filter_map(|a| a.install_location.clone())
                        .collect();
                    plan.items = items;
                    plan.entry = entry;
                    plan.kill_root = kill_root;
                    return Effect::Apply(Box::new(plan));
                }
                KeyCode::Esc => return Effect::None,
                _ => {}
            }
            ui.modal = Some(Modal::Leftovers {
                items,
                cursor,
                permanent,
                app_name,
                entry,
                kill_root,
                action,
            });
            Effect::None
        }
        Modal::Menu {
            title,
            items,
            mut cursor,
            filter,
            filterable,
        } => {
            match key.code {
                KeyCode::Up | KeyCode::Char('k') => cursor = cursor.saturating_sub(1),
                KeyCode::Down | KeyCode::Char('j') => {
                    if cursor + 1 < items.len() {
                        cursor += 1;
                    }
                }
                KeyCode::Home => cursor = 0,
                KeyCode::End => cursor = items.len().saturating_sub(1),
                KeyCode::Enter => {
                    if let Some(item) = items.into_iter().nth(cursor) {
                        return run_intent(ui, item.intent);
                    }
                    return Effect::None;
                }
                KeyCode::Esc => return Effect::None,
                _ => {}
            }
            ui.modal = Some(Modal::Menu {
                title,
                items,
                cursor,
                filter,
                filterable,
            });
            Effect::None
        }
        Modal::Message {
            title,
            body,
            error,
            mut scroll,
        } => {
            match key.code {
                KeyCode::Up => {
                    scroll = scroll.saturating_sub(1);
                    ui.modal = Some(Modal::Message {
                        title,
                        body,
                        error,
                        scroll,
                    });
                }
                KeyCode::Down => {
                    scroll = scroll.saturating_add(1);
                    ui.modal = Some(Modal::Message {
                        title,
                        body,
                        error,
                        scroll,
                    });
                }
                KeyCode::Enter | KeyCode::Esc | KeyCode::Char(' ') => {}
                _ => {
                    ui.modal = Some(Modal::Message {
                        title,
                        body,
                        error,
                        scroll,
                    });
                }
            }
            Effect::None
        }
        Modal::Help { mut scroll } => {
            match key.code {
                KeyCode::Up | KeyCode::Char('k') => scroll = scroll.saturating_sub(1),
                KeyCode::Down | KeyCode::Char('j') => scroll = scroll.saturating_add(1),
                KeyCode::Enter | KeyCode::Esc | KeyCode::Char('?') | KeyCode::Char('q') => {}
                _ => {
                    ui.modal = Some(Modal::Help { scroll });
                }
            }
            Effect::None
        }
    }
}

fn run_intent(ui: &mut Ui, intent: Intent) -> Effect {
    match intent {
        Intent::Dismiss => Effect::None,
        Intent::Quit => Effect::Quit,
        Intent::Uninstall(id) => Effect::RunUninstaller(id),
        Intent::Force(id) => {
            let kill_root = ui
                .apps
                .iter()
                .find(|a| a.id == id)
                .and_then(|a| a.install_location.clone());
            Effect::StartScan {
                app_id: id,
                action: Action::ForceRemove,
                entry: None,
                kill_root,
            }
        }
        Intent::Scan(id) => {
            let kill_root = ui
                .apps
                .iter()
                .find(|a| a.id == id)
                .and_then(|a| a.install_location.clone());
            Effect::StartScan {
                app_id: id,
                action: Action::Clean,
                entry: None,
                kill_root,
            }
        }
        Intent::OpenFolder(id) => ui
            .apps
            .iter()
            .find(|a| a.id == id)
            .and_then(|a| a.install_location.clone())
            .map(Effect::Open)
            .unwrap_or(Effect::None),
        Intent::RemoveEntry(id) => {
            let app = ui.apps.iter().find(|a| a.id == id).cloned();
            match app.and_then(|a| a.reg.clone().map(|r| (a, r))) {
                Some((app, reg)) => {
                    let mut plan = Plan::new(&app, Action::RemoveEntry, true);
                    plan.entry = Some(reg);
                    Effect::Apply(Box::new(plan))
                }
                None => Effect::None,
            }
        }
        Intent::Batch(ids) => Effect::BatchRun(ids),
        Intent::Apply(plan) => Effect::Apply(plan),
        Intent::Restore(id) => {
            let result = ops::restore(&id);
            show_result(ui, "Restore", result);
            Effect::None
        }
        Intent::Purge(id) => {
            let result = ops::purge(&id).map(|_| "Quarantined data deleted".to_string());
            show_result(ui, "Delete quarantined data", result);
            Effect::None
        }
        Intent::Quarantine => {
            ui.modal = Some(Modal::Menu {
                title: "Quarantine".into(),
                items: quarantine_items(),
                cursor: 0,
                filter: String::new(),
                filterable: false,
            });
            Effect::None
        }
        Intent::History => {
            ui.modal = Some(Modal::Menu {
                title: "Activity history".into(),
                items: history_items(),
                cursor: 0,
                filter: String::new(),
                filterable: false,
            });
            Effect::None
        }
        Intent::ToggleFilter => {
            ui.filter = ui.filter.next();
            ui.rebuild();
            ui.set_status(&format!("Showing {}", ui.filter.label()), false);
            Effect::None
        }
        Intent::CycleSort => {
            ui.sort = ui.sort.next();
            ui.rebuild();
            ui.set_status(&format!("Sorted by {}", ui.sort.label()), false);
            Effect::None
        }
        Intent::Help => {
            ui.modal = Some(Modal::Help { scroll: 0 });
            Effect::None
        }
        Intent::Refresh => Effect::Reload,
    }
}

fn show_result(ui: &mut Ui, title: &str, result: Result<String, String>) {
    let error = result.is_err();
    let body = match result {
        Ok(s) => vec![s],
        Err(e) => vec![e],
    };
    ui.modal = Some(Modal::Message {
        title: title.to_string(),
        body,
        error,
        scroll: 0,
    });
}

fn open_palette(ui: &mut Ui) {
    let items = vec![
        MenuItem {
            label: "Rescan installed programs".into(),
            detail: "F5".into(),
            intent: Intent::Refresh,
            danger: false,
        },
        MenuItem {
            label: "Quarantine and restore".into(),
            detail: "q".into(),
            intent: Intent::Quarantine,
            danger: false,
        },
        MenuItem {
            label: "Activity history".into(),
            detail: "i".into(),
            intent: Intent::History,
            danger: false,
        },
        MenuItem {
            label: "Next filter".into(),
            detail: "all, desktop, store, packages, orphans  (f)".into(),
            intent: Intent::ToggleFilter,
            danger: false,
        },
        MenuItem {
            label: "Next sort order".into(),
            detail: "name, size, date, publisher  (t)".into(),
            intent: Intent::CycleSort,
            danger: false,
        },
        MenuItem {
            label: "Help".into(),
            detail: "?".into(),
            intent: Intent::Help,
            danger: false,
        },
        MenuItem {
            label: "Quit Prune".into(),
            detail: "q".into(),
            intent: Intent::Quit,
            danger: true,
        },
    ];
    ui.modal = Some(Modal::Menu {
        title: "Command palette".into(),
        items,
        cursor: 0,
        filter: String::new(),
        filterable: false,
    });
}

fn handle_mouse(ui: &mut Ui, m: MouseEvent) -> Effect {
    if ui.modal.is_some() {
        return Effect::None;
    }
    match m.kind {
        MouseEventKind::ScrollDown => shift(ui, 3),
        MouseEventKind::ScrollUp => shift(ui, -3),
        MouseEventKind::Down(MouseButton::Left) => {
            let area = ui.list_area;
            if m.row > area.y
                && m.row < area.y + area.height
                && m.column >= area.x
                && m.column < area.x + area.width
            {
                let row = (m.row - area.y - 1) as usize + ui.list_offset;
                if row < ui.view.len() {
                    ui.sel = row;
                    ui.focus = Focus::List;
                }
            }
        }
        _ => {}
    }
    Effect::None
}
