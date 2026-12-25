//! Tells the tests whether the user's ROM sets are available, so that the ones that need them
//! are reported as ignored, with a reason, instead of silently passing.

use std::{env, path::PathBuf};

/// For each set, the variable that says where it is, its usual name, and what the tests check.
const SETS: [(&str, &str, &str); 6] = [
    ("FIGHTNOW_ROM", "sf2.zip", "has_rom"),
    ("FIGHTNOW_CHAMPION_ROM", "sf2ce.zip", "has_champion"),
    ("FIGHTNOW_SUPER_ROM", "ssf2.zip", "has_super"),
    ("FIGHTNOW_SUPER_KEY", "ssf2.key", "has_super_key"),
    ("FIGHTNOW_ALPHA_ROM", "sfa3.zip", "has_alpha"),
    ("FIGHTNOW_ALPHA_KEY", "sfa3.key", "has_alpha_key"),
];

fn main() {
    let roms = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).join("../../roms");
    for (variable, name, flag) in SETS {
        let path = env::var_os(variable).map_or_else(|| roms.join(name), PathBuf::from);
        println!("cargo::rustc-check-cfg=cfg({flag})");
        println!("cargo::rerun-if-env-changed={variable}");
        println!("cargo::rerun-if-changed={}", path.display());
        println!("cargo::rustc-env={variable}_PATH={}", path.display());
        if path.is_file() {
            println!("cargo::rustc-cfg={flag}");
        }
    }
}
