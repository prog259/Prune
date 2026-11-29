#![cfg_attr(not(debug_assertions), windows_subsystem = "console")]

mod cli;
mod discover;
mod engine;
mod model;
mod ops;
mod rules;
mod safety;
mod scan;
mod tui;
mod util;
mod win;

fn main() {
    unsafe {
        use windows_sys::Win32::System::Console::{SetConsoleCP, SetConsoleOutputCP};
        SetConsoleOutputCP(65001);
        SetConsoleCP(65001);
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = if args.is_empty() {
        tui::run()
    } else {
        cli::run(&args)
    };
    std::process::exit(code);
}
