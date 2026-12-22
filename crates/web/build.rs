//! Tells the tests whether the user's ROM set is available, so that the ones that need it
//! are reported as ignored, with a reason, instead of silently passing.

use std::{env, path::PathBuf};

fn main() {
    let default = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).join("../../roms/sf2.zip");
    let path = env::var_os("FIGHTNOW_ROM").map_or(default, PathBuf::from);
    println!("cargo::rustc-check-cfg=cfg(has_rom)");
    println!("cargo::rerun-if-env-changed=FIGHTNOW_ROM");
    println!("cargo::rerun-if-changed={}", path.display());
    println!("cargo::rustc-env=FIGHTNOW_ROM_PATH={}", path.display());
    if path.is_file() {
        println!("cargo::rustc-cfg=has_rom");
    }
}
