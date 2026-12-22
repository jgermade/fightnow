//! Command line of the viewer. Everything it writes is derived from the user's ROM set:
//! keep it out of the repository.

use fightnow_viewer::{compare::compare, html, load::load_rom, trace};
use std::{env, fs, path::Path, process::ExitCode};

const USAGE: &str = "\
usage: fightnow-viewer html ROM OUT.html
  Writes a page with Ryu's animations and boxes, to open in a browser.
       fightnow-viewer compare ROM TRACE
  Checks the sprites, boxes and pictures of a trace made with tools/mame/dump.sh.
ROM is a zip file or a folder.";

fn run(arguments: &[&str]) -> Result<bool, String> {
    match arguments {
        ["html", rom, out] => {
            let page = html::ryu(&load_rom(Path::new(rom))?).map_err(|e| e.to_string())?;
            fs::write(out, page).map_err(|e| format!("{out}: {e}"))?;
            println!("{out}: contains graphics from the ROM, do not share or commit it");
            Ok(true)
        }
        ["compare", rom, trace_path] => {
            let rom = load_rom(Path::new(rom))?;
            let data = fs::read(trace_path).map_err(|e| format!("{trace_path}: {e}"))?;
            let frames = trace::frames(&data).map_err(|e| format!("{trace_path}: {e}"))?;
            let report = compare(&rom, &frames).map_err(|e| e.to_string())?;
            println!("{report}");
            Ok(report.mismatches.is_empty())
        }
        _ => Err(USAGE.into()),
    }
}

fn main() -> ExitCode {
    let arguments: Vec<String> = env::args().skip(1).collect();
    match run(&arguments.iter().map(String::as_str).collect::<Vec<_>>()) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::from(2)
        }
    }
}
