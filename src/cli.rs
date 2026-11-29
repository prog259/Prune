use crate::engine;
use crate::model::App;
use crate::ops::{self, Action, Plan};
use crate::scan::Confidence;
use crate::util;

pub const HELP: &str = "\
Prune - remove Windows programs and what they leave behind.

Usage:
  prune                         Open the interactive interface
  prune --list [--json]         List installed programs
  prune --scan <name>           Show leftover items found for a program
  prune --uninstall <name> [--silent] [--yes] [--permanent]
                                Run the program's uninstaller, then clean up
  prune --clean <name> [--yes] [--permanent]
                                Remove leftovers without running an uninstaller
  prune --history               Show past operations
  prune --restore <id>          Put back everything from an operation
  prune --purge <id>            Delete an operation's quarantined files for good
  prune --version               Show the version
  prune --help                  Show this text

Options:
  --yes        Do not ask for confirmation
  --silent     Use the program's silent uninstall switches when known
  --permanent  Delete instead of moving to quarantine

The interactive interface is the normal way to use Prune. No command
memorisation is needed.";

pub fn run(args: &[String]) -> i32 {
    if args.iter().any(|a| a == "--help" || a == "-h" || a == "help") {
        println!("{}", HELP);
        return 0;
    }
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("Prune {}", env!("CARGO_PKG_VERSION"));
        return 0;
    }
    if args.iter().any(|a| a == "--apply") {
        let Some(file) = flag_value(args, "--apply") else {
            eprintln!("Missing plan file.");
            return 2;
        };
        return apply_file(&file);
    }
    let mut sink = |_: &str| {};
    let apps = crate::discover::discover(&mut sink);

    if args.iter().any(|a| a == "--list" || a == "-l") {
        if args.iter().any(|a| a == "--json") {
            println!("{}", serde_json::to_string_pretty(&apps).unwrap_or_default());
        } else {
            print_list(&apps);
        }
        return 0;
    }
    if args.iter().any(|a| a == "--history") {
        print_history();
        return 0;
    }
    if let Some(id) = flag_value(args, "--restore") {
        return match ops::restore(&id) {
            Ok(msg) => {
                println!("{}", msg);
                0
            }
            Err(e) => {
                eprintln!("{}", e);
                1
            }
        };
    }
    if let Some(id) = flag_value(args, "--purge") {
        return match ops::purge(&id) {
            Ok(()) => {
                println!("Quarantined data for {} deleted.", id);
                0
            }
            Err(e) => {
                eprintln!("{}", e);
                1
            }
        };
    }
    if let Some(q) = flag_value(args, "--scan") {
        return match find(&apps, &q) {
            Ok(app) => {
                let items = engine::scan_leftovers(app, &apps);
                print_leftovers(app, &items);
                0
            }
            Err(e) => {
                eprintln!("{}", e);
                1
            }
        };
    }
    let uninstall = flag_value(args, "--uninstall");
    let clean = flag_value(args, "--clean");
    if let Some(q) = uninstall.clone().or(clean.clone()) {
        return run_cleanup(
            &apps,
            &q,
            uninstall.is_some(),
            args.iter().any(|a| a == "--yes"),
            args.iter().any(|a| a == "--silent"),
            args.iter().any(|a| a == "--permanent"),
        );
    }
    eprintln!("Unknown arguments: {}", args.join(" "));
    eprintln!("Run 'prune --help' for the list of commands.");
    2
}

fn flag_value(args: &[String], flag: &str) -> Option<String> {
    args.iter()
        .position(|a| a == flag)
        .and_then(|i| args.get(i + 1))
        .cloned()
}

fn find<'a>(apps: &'a [App], q: &str) -> Result<&'a App, String> {
    if let Some(a) = apps.iter().find(|a| a.id.eq_ignore_ascii_case(q)) {
        return Ok(a);
    }
    let needle = util::normalize(q);
    if needle.is_empty() {
        return Err("Please give a program name.".into());
    }
    let hits: Vec<&App> = apps
        .iter()
        .filter(|a| util::normalize(&a.name).contains(&needle))
        .collect();
    match hits.len() {
        0 => Err(format!("No installed program matches '{}'.", q)),
        1 => Ok(hits[0]),
        _ => Err(format!(
            "'{}' matches several programs:\n{}",
            q,
            hits.iter()
                .take(15)
                .map(|a| format!("  {}  ({})", a.name, a.id))
                .collect::<Vec<_>>()
                .join("\n")
        )),
    }
}

fn print_list(apps: &[App]) {
    println!("{:<50} {:<14} {:<11} {:>9}", "NAME", "VERSION", "SOURCE", "SIZE");
    for a in apps {
        println!(
            "{:<50} {:<14} {:<11} {:>9}",
            util::truncate(&a.name, 50),
            util::truncate(a.version.as_deref().unwrap_or("-"), 14),
            a.source.label(),
            a.size_display()
        );
    }
    println!("\n{} program(s).", apps.len());
}

fn print_leftovers(app: &App, items: &[crate::scan::Leftover]) {
    println!("Leftovers for {}\n", app.name);
    if items.is_empty() {
        println!("Nothing was found.");
        return;
    }
    for i in items {
        println!(
            "{} [{}] {:<10} {}\n     reason: {}",
            if i.selected { "*" } else { " " },
            i.confidence.label(),
            i.kind.tag().trim(),
            i.path,
            i.evidence
        );
        if !i.note.is_empty() {
            println!("     note:   {}", i.note);
        }
    }
    println!("\n{} item(s). Items marked 'similar name' are never removed automatically.", items.len());
}

fn run_cleanup(
    apps: &[App],
    query: &str,
    uninstall: bool,
    yes: bool,
    silent: bool,
    permanent: bool,
) -> i32 {
    let app = match find(apps, query) {
        Ok(a) => a.clone(),
        Err(e) => {
            eprintln!("{}", e);
            return 1;
        }
    };
    if uninstall {
        println!("Running the uninstaller for {}...", app.name);
        let result = if silent {
            engine::silent_uninstall(&app)
        } else {
            engine::uninstall(&app)
        };
        match result {
            Ok(code) => println!("Uninstaller finished with exit code {}.", code),
            Err(e) => {
                eprintln!("{}", e);
                eprintln!("Use --clean to remove the leftovers anyway.");
                return 1;
            }
        }
    }
    let items = engine::scan_leftovers(&app, apps);
    let mut plan = Plan::new(&app, Action::Clean, permanent);
    if uninstall {
        plan.entry = app.reg.clone();
    }
    plan.keep = apps
        .iter()
        .filter(|a| a.id != app.id)
        .filter_map(|a| a.install_location.clone())
        .collect();
    plan.items = items.clone();
    let chosen = plan.selected();
    if chosen.is_empty() {
        println!("Nothing left to clean for {}.", app.name);
        return 0;
    }
    println!("\n{} item(s) will be {}:", chosen.len(), if permanent { "deleted" } else { "moved to quarantine" });
    for i in &chosen {
        println!(
            "  {:<6} {:<12} {}",
            i.kind.tag().trim(),
            i.confidence.label(),
            i.path
        );
    }
    if !yes {
        println!("\nNothing was changed. Run again with --yes to apply.");
        return 0;
    }
    if chosen.iter().any(|i| i.confidence == Confidence::Weak) {
        println!("\nItems found by name similarity alone are skipped.");
    }
    match engine::apply_plan(&plan) {
        Ok(j) => {
            println!(
                "\nDone. {} item(s) removed, {} failed. Operation id: {}",
                j.removed(),
                j.failed(),
                j.id
            );
            if !permanent && j.restorable() > 0 {
                println!("Undo with: prune --restore {}", j.id);
            }
            if j.failed() > 0 {
                1
            } else {
                0
            }
        }
        Err(e) => {
            eprintln!("{}", e);
            1
        }
    }
}

fn apply_file(path: &str) -> i32 {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("Cannot read plan: {}", e);
            return 1;
        }
    };
    let plan: Plan = match serde_json::from_str(&text) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("Cannot parse plan: {}", e);
            return 1;
        }
    };
    let j = ops::apply(&plan);
    println!(
        "{}: {} removed, {} failed",
        j.app_name,
        j.removed(),
        j.failed()
    );
    for e in &j.errors {
        println!("  {}", e);
    }
    0
}

fn print_history() {
    let h = ops::history();
    if h.is_empty() {
        println!("No operations recorded yet.");
        return;
    }
    for j in h {
        println!(
            "{}  {:<28} {:<16} {:>2} removed {:>2} failed{}",
            j.id,
            util::truncate(&j.app_name, 28),
            j.action.label(),
            j.removed(),
            j.failed(),
            if j.restored { "  (restored)" } else { "" }
        );
    }
}
