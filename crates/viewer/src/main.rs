//! Command line of the viewer. Everything it writes is derived from the user's ROM set:
//! keep it out of the repository.

use fightnow_core::{
    smooth::{Look, Smoothing},
    sound::{Format, SAMPLE_RATE},
};
use fightnow_viewer::{
    alpha,
    compare::compare,
    html,
    load::{load_alpha, load_any, load_rom},
    picture, play, random, sound, steps, trace,
};
use std::{env, fs, path::Path, process::ExitCode};

const USAGE: &str = "\
usage: fightnow-viewer html ROM OUT.html
  Writes a page with Ryu's animations and boxes, to open in a browser.
       fightnow-viewer html ROM OUT.html CHARACTER
  The same for a character of Street Fighter Alpha 3, by name or number.
       fightnow-viewer alpha ROM DUMP
  Checks the sprites and colors of a dump made with tools/compare_alpha.sh.
       fightnow-viewer alpha-steps ROM DUMP...
  Plays the fight of a dump made with tools/compare_alpha.sh steps, and stops at the first difference.
       fightnow-viewer alpha-asks ROM DUMP...
  The same with tools/compare_alpha.sh asks, and tells which sounds and things that are seen for a while differ.
       fightnow-viewer alpha-stage ROM DUMP...
  Follows the stage of a dump made with tools/compare_alpha.sh stage, and stops at the first difference.
       fightnow-viewer alpha-picture ROM DUMP...
  Draws the pictures of a dump made with tools/compare_alpha.sh picture, and compares every pixel.
       fightnow-viewer alpha-scene ROM DUMP...
  Follows the fight of a dump made with tools/compare_alpha.sh scene, and looks for everything that we draw among the objects.
       fightnow-viewer alpha-intros ROM DUMP...
  Follows how the players come in, in a dump made with tools/compare_alpha.sh intros, and stops at the first difference.
       fightnow-viewer alpha-play ROM FIRST SECOND STAGE PICTURES OUT.ppm|OUT.wav
       fightnow-viewer arcade ROM PLAYERS PICTURES EVERY LUCK OUT.ppm
       fightnow-viewer alpha-arcade ROM PLAYERS PICTURES EVERY LUCK OUT.ppm [SMOOTH]
  Plays Street Fighter Alpha 3 with inputs at random, and writes the last picture. A character with 100 more has the
  style X, and with 200 more, V.
       fightnow-viewer alpha-wide ROM FIRST LAST OUT.ppm [SMOOTH]
  Writes the wide view of some stages of Street Fighter Alpha 3, at both ends and in the middle, with
  the edges smoothed if SMOOTH goes from 1 to 4. From 5 to 9 is the same with what is transparent.
       fightnow-viewer alpha-epilogue ROM WHO EVERY OUT.ppm [SMOOTH]
       fightnow-viewer alpha-dialogue ROM WHO BEATEN COUNT EVERY OUT.ppm [SMOOTH]
  Writes the wide view of how the story of a character of Street Fighter Alpha 3 ends, one of EVERY pictures.
       fightnow-viewer program ROM CODE DATA
  Writes the program of Street Fighter Alpha 3 decrypted, as code and as data, for tools/alpha/listing.py.
       fightnow-viewer compare ROM TRACE
  Checks the sprites, boxes and pictures of a trace made with tools/mame/dump.sh.
       fightnow-viewer random LIST
  Checks the random numbers of a list made with FN_RNG=1 and tools/mame/dump.sh.
       fightnow-viewer steps ROM STEPS
  Plays a fight made with FN_STEPS=1 and tools/mame/dump.sh, and compares every step.
       fightnow-viewer sound ROM LIST [OUT.wav]
  Checks our sound board with a list made with FN_SOUND=1 and tools/mame/dump.sh, and writes
  what it plays.
       fightnow-viewer tiles ROM KIND CODE COLUMNSxROWS OUT.png [COLORS]
  Writes some of the graphics as a picture that a mod can bring, as MODS.md explains.
ROM is a zip file, which can have its key next to it, or a folder.";

/// How the pictures are seen: how smooth they are, and five more if there are transparent things.
fn read_look(texts: &[&str]) -> Result<Look, String> {
    const ERROR: &str = "SMOOTH goes from 0 to 9";
    let number: usize = texts.first().unwrap_or(&"0").parse().map_err(|_| ERROR)?;
    let count = Smoothing::ALL.len();
    if number / count > 1 {
        return Err(ERROR.into());
    }
    Ok(Look { smoothing: Smoothing::ALL[number % count], blends: number >= count, between: false })
}

fn run(arguments: &[&str]) -> Result<bool, String> {
    match arguments {
        ["html", rom, out] => {
            let page = html::ryu(&load_rom(Path::new(rom))?).map_err(|e| e.to_string())?;
            fs::write(out, page).map_err(|e| format!("{out}: {e}"))?;
            println!("{out}: contains graphics from the ROM, do not share or commit it");
            Ok(true)
        }
        ["html", rom, out, character] => {
            let page = alpha::page(&load_alpha(Path::new(rom))?, character)?;
            fs::write(out, page).map_err(|e| format!("{out}: {e}"))?;
            println!("{out}: contains graphics from the ROM, do not share or commit it");
            Ok(true)
        }
        ["alpha-play", rom, first, second, stage, count, path] => {
            let number = |text: &str| text.parse::<u32>().map_err(|e| format!("{text}: {e}"));
            let [first, second, stage] = [number(first)?, number(second)?, number(stage)?];
            let set = load_alpha(Path::new(rom))?;
            let players = [first as u16, second as u16];
            let [picture, sound] = alpha::play::play(set, players, stage as u8, number(count)?)?;
            let is_sound = path.ends_with(".wav");
            fs::write(path, if is_sound { sound } else { picture })
                .map_err(|e| format!("{path}: {e}"))?;
            Ok(true)
        }
        ["arcade", rom, players, count, every, luck, path] => {
            let number = |text: &str| text.parse::<u32>().map_err(|e| format!("{text}: {e}"));
            let [players, count, luck] = [number(players)?, number(count)?, number(luck)?];
            let set = load_rom(Path::new(rom))?;
            let sheet = play::arcade(set, players, [count, number(every)?.max(1)], luck as u16)?;
            fs::write(path, sheet).map_err(|e| format!("{path}: {e}"))?;
            Ok(true)
        }
        ["alpha-arcade", rom, players, count, every, luck, path, look @ ..] if look.len() < 2 => {
            let number = |text: &str| text.parse::<u32>().map_err(|e| format!("{text}: {e}"));
            let [players, count] = [number(players)?, number(count)?];
            let set = load_alpha(Path::new(rom))?;
            let every = number(every)?.max(1);
            let sheet = alpha::play::arcade(
                set,
                players,
                [count, every],
                number(luck)? as u16,
                read_look(look)?,
            )?;
            fs::write(path, sheet).map_err(|e| format!("{path}: {e}"))?;
            Ok(true)
        }
        ["alpha-epilogue", rom, who, every, path, look @ ..] if look.len() < 2 => {
            let number = |text: &str| text.parse::<u8>().map_err(|e| format!("{text}: {e}"));
            let set = load_alpha(Path::new(rom))?;
            let every = number(every)?.max(1);
            let sheet = alpha::play::ending(set, number(who)?, every.into(), read_look(look)?)?;
            fs::write(path, sheet).map_err(|e| format!("{path}: {e}"))?;
            Ok(true)
        }
        ["alpha-dialogue", rom, who, beaten, count, every, path, look @ ..] if look.len() < 2 => {
            let number = |text: &str| text.parse::<u16>().map_err(|e| format!("{text}: {e}"));
            let set = load_alpha(Path::new(rom))?;
            let who = u8::try_from(number(who)?).map_err(|e| format!("{who}: {e}"))?;
            let times = [number(count)?, number(every)?.max(1)];
            let sheet =
                alpha::play::dialogue(set, who, number(beaten)?.into(), times, read_look(look)?)?;
            fs::write(path, sheet).map_err(|e| format!("{path}: {e}"))?;
            Ok(true)
        }
        ["alpha-wide", rom, first, last, path, look @ ..] if look.len() < 2 => {
            let number = |text: &str| text.parse::<u8>().map_err(|e| format!("{text}: {e}"));
            let set = load_alpha(Path::new(rom))?;
            let sheet =
                alpha::play::stages(&set, number(first)?..number(last)? + 1, read_look(look)?)?;
            fs::write(path, sheet).map_err(|e| format!("{path}: {e}"))?;
            Ok(true)
        }
        ["alpha", rom, path] => {
            let rom = load_alpha(Path::new(rom))?;
            let dump = fs::read(path).map_err(|e| format!("{path}: {e}"))?;
            println!("{}", alpha::compare(&rom, &dump).map_err(|e| format!("{path}: {e}"))?);
            Ok(true)
        }
        [
            command @ ("alpha-steps" | "alpha-asks" | "alpha-stage" | "alpha-picture"
            | "alpha-scene" | "alpha-signs" | "alpha-hud" | "alpha-intros"
            | "alpha-screens" | "alpha-ending" | "alpha-ranking" | "alpha-attract"
            | "alpha-talk"),
            rom,
            paths @ ..,
        ] => {
            let check = match *command {
                "alpha-steps" => alpha::steps::check,
                "alpha-asks" => alpha::asks::check,
                "alpha-stage" => alpha::stage::check,
                "alpha-picture" => alpha::picture::check,
                "alpha-hud" => alpha::hud::check,
                "alpha-intros" => alpha::scene::check_intros,
                "alpha-signs" => alpha::signs::check,
                "alpha-screens" => alpha::screens::check,
                "alpha-ranking" => alpha::screens::check_ranking,
                "alpha-attract" => alpha::screens::check_attract,
                "alpha-ending" => alpha::screens::check_ending,
                "alpha-talk" => alpha::screens::check_talk,
                _ => alpha::scene::check,
            };
            let rom = load_alpha(Path::new(rom))?;
            let mut is_equal = true;
            for path in paths {
                let dump = fs::read(path).map_err(|e| format!("{path}: {e}"))?;
                match check(&rom, &dump) {
                    Ok(report) if paths.len() == 1 => println!("{report}"),
                    Ok(report) => println!("{path}: {report}"),
                    Err(e) => {
                        is_equal = false;
                        println!("{path}: {}", e.replace('\n', ";"));
                    }
                }
            }
            Ok(is_equal)
        }
        ["program", rom, code_path, data_path] => {
            let rom = load_alpha(Path::new(rom))?;
            let (code, data) = rom.program.code_and_data();
            for (path, bytes) in [(code_path, code), (data_path, data)] {
                fs::write(path, bytes).map_err(|e| format!("{path}: {e}"))?;
                println!("{path}: comes from the ROM, do not share or commit it");
            }
            Ok(true)
        }
        ["compare", rom, trace_path] => {
            let rom = load_rom(Path::new(rom))?;
            let data = fs::read(trace_path).map_err(|e| format!("{trace_path}: {e}"))?;
            let frames = trace::frames(&data, rom.program.is_champion())
                .map_err(|e| format!("{trace_path}: {e}"))?;
            let report = compare(&rom, &frames).map_err(|e| e.to_string())?;
            println!("{report}");
            Ok(report.mismatches.is_empty())
        }
        ["random", path] => {
            let list = fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
            let uses = random::check(&list).map_err(|e| format!("{path}: {e}"))?;
            println!("OK: {uses} random numbers");
            Ok(true)
        }
        ["steps", rom, path] => {
            let rom = load_rom(Path::new(rom))?;
            let dump = fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
            let summary = steps::check(&rom.program, &dump).map_err(|e| format!("{path}: {e}"))?;
            println!("OK: {summary}");
            Ok(true)
        }
        ["sound", rom, path, out @ ..] if out.len() < 2 => {
            let rom = load_rom(Path::new(rom))?;
            let list = fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
            let report = sound::check(&rom, &list).map_err(|e| format!("{path}: {e}"))?;
            println!("OK: {}", report.summary);
            if let [out] = out {
                let format = Format { rate: SAMPLE_RATE, channels: 1 };
                fs::write(out, sound::wav(&report.samples, format))
                    .map_err(|e| format!("{out}: {e}"))?;
                println!("{out}: contains sounds from the ROM, do not share or commit it");
            }
            Ok(true)
        }
        ["tiles", rom, kind, code, size, out, colors @ ..] if colors.len() < 2 => {
            let set = load_any(Path::new(rom))?;
            let file = picture::tiles(&set, [kind, code, size], colors.first().copied())?;
            fs::write(out, file).map_err(|e| format!("{out}: {e}"))?;
            println!("{out}: contains graphics from the ROM, do not share or commit it");
            Ok(true)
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
