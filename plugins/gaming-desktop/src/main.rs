//! Gaming Desktop: a fullscreen game library over the WinRust desktop. The desktop below keeps running untouched, so
//! changing between the two modes is only showing and hiding this window.
//!
//!   gaming-desktop.exe              gaming mode (starts it, or brings the running one up)
//!   gaming-desktop.exe --desktop    back to the traditional desktop, gaming mode stays ready
//!   gaming-desktop.exe --toggle     the other of the two
//!   gaming-desktop.exe --guide      the compact guide
//!   gaming-desktop.exe --quit       ends it
//!   gaming-desktop.exe --scan       lists the games found, as JSON
//!   gaming-desktop.exe --shot <file.png> <width> <height> <page>   draws a page to a file, without a window
#![windows_subsystem = "windows"]
mod art;
mod gfx;
mod library;
mod model;
mod pad;
mod settings;
mod shot;
mod system;
mod ui;
mod updates;
mod win;

pub const COMMANDS: [&str; 5] = ["--show", "--desktop", "--toggle", "--guide", "--quit"];

fn main() {
    winrust_common::crash::log_panics("gaming-desktop");
    winrust_common::launch::trust_env();
    let args: Vec<String> = winrust_common::launch::args().skip(1).collect();
    let code = match args.first().map(String::as_str) {
        Some("--scan") => shot::scan(),
        Some(updates::HELPER) => updates::helper(&args[1..]),
        Some("--shot") => shot::shot(&args[1..]),
        first => match COMMANDS.iter().position(|c| *c == first.unwrap_or("--show")) {
            Some(c) => win::run(c),
            None => 2,
        },
    };
    std::process::exit(code);
}
