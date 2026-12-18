// No console window on Windows release builds.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod alerts;
mod app;
mod config;
mod devices;
mod model;
mod monitors;
mod overlay;
mod settings;
mod tray;

use std::process::ExitCode;
use std::time::Duration;

use config::Config;
use devices::Scanner;

const HELP: &str = "\
battery-monitor — battery overlay for game controllers

USAGE:
    battery-monitor [OPTIONS]

OPTIONS:
    -l, --list             Print the connected controllers and exit
    -w, --watch            Print the controllers every poll interval
    -b, --backend <NAME>   Use only this backend (repeatable)
    -h, --help             Show this help
    -V, --version          Show the version

Set RUST_LOG=debug for diagnostics.";

enum Mode {
    Gui,
    List,
    Watch,
}

fn main() -> ExitCode {
    // Release builds have no console of their own: with arguments, print to
    // the terminal we were started from.
    #[cfg(all(windows, not(debug_assertions)))]
    if std::env::args_os().len() > 1 {
        use windows::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
        let _ = unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
    }
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();

    let mut mode = Mode::Gui;
    let mut backends: Vec<String> = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-l" | "--list" => mode = Mode::List,
            "-w" | "--watch" => mode = Mode::Watch,
            "-b" | "--backend" => match args.next() {
                Some(b) => backends.push(b),
                None => return usage_error("--backend needs a value"),
            },
            "-h" | "--help" => {
                println!("{HELP}\n\nBackends: {}", devices::available_backends().join(", "));
                return ExitCode::SUCCESS;
            }
            "-V" | "--version" => {
                println!("battery-monitor {}", env!("CARGO_PKG_VERSION"));
                return ExitCode::SUCCESS;
            }
            other => return usage_error(&format!("unknown argument '{other}'")),
        }
    }
    if backends.is_empty() {
        backends = devices::default_backend_names().iter().map(|s| s.to_string()).collect();
    }
    let mut scanner = match Scanner::new(&backends) {
        Ok(s) => s,
        Err(e) => return usage_error(&e),
    };
    let cfg = Config::load();

    match mode {
        Mode::List => print_controllers(&mut scanner),
        Mode::Watch => loop {
            print_controllers(&mut scanner);
            println!();
            std::thread::sleep(Duration::from_secs(cfg.poll_interval_secs));
        },
        Mode::Gui => run_gui(cfg, scanner),
    }
}

fn usage_error(msg: &str) -> ExitCode {
    eprintln!("error: {msg}\n\n{HELP}");
    ExitCode::from(2)
}

fn print_controllers(scanner: &mut Scanner) -> ExitCode {
    let controllers = scanner.scan();
    if controllers.is_empty() {
        println!("No controller found.");
    }
    for c in controllers {
        println!("{c}");
    }
    ExitCode::SUCCESS
}

fn run_gui(cfg: Config, scanner: Scanner) -> ExitCode {
    let icon = tray::IconImage::load();
    let options = eframe::NativeOptions {
        viewport: app::viewport(&icon),
        // Nothing animates on its own; only repaint on events.
        run_and_return: false,
        ..Default::default()
    };
    let result = eframe::run_native(
        "battery-monitor",
        options,
        Box::new(move |cc| Ok(Box::new(app::App::new(cc, cfg, scanner, &icon)))),
    );
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            log::error!("{e}");
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}
