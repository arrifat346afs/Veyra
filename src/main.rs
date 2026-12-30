mod app;
mod updates;
mod animations;
mod settings;
mod keyboard_shortcuts;
mod windows;
mod layouts;
mod services;
mod picker;
mod external_open;

use std::ffi::OsStr;

fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    match args.first().and_then(|arg| arg.to_str()) {
        Some("--file-manager-service") => {
            if let Err(error) = external_open::dbus::run() {
                eprintln!("Veyra FileManager1: {error}");
                std::process::exit(1);
            }
        }
        Some("--portal") => {
            if let Err(error) = picker::portal::run() { eprintln!("Veyra portal: {error}"); std::process::exit(1); }
        }
        Some("--picker-json") => {
            match serde_json::from_reader(std::io::stdin().lock()) {
                Ok(request) => app::run(Some(request)),
                Err(error) => {eprintln!("Invalid picker request: {error}"); std::process::exit(2);}
            }
        }
        Some("--pick-file") => app::run(Some(picker::Request {
            title: "Choose a file".into(), multiple: args.iter().any(|a| a == OsStr::new("--multiple")),
            directory: args.iter().any(|a| a == OsStr::new("--directory")), ..Default::default()
        })),
        Some("--help" | "-h") => println!("Veyra\n  veyra [DIRECTORY ...]         Open file manager\n  veyra --pick-file [--multiple] [--directory]\n                                Pick paths; print a JSON response\n  veyra --portal                Run desktop portal backend"),
        _ => match external_open::window_requests(&args) {
            Ok(None) => app::run(None),
            Ok(Some(requests)) => app::run_external(requests),
            Err(error) => { eprintln!("{error}. See --help."); std::process::exit(2); }
        },
    }
}

mod selection;

mod thumbnails;
mod properties;
mod search;

mod components;

mod context_menu;

mod batch_rename;
mod places;
