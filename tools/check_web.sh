#!/usr/bin/env bash
# Checks that the web build draws the same pictures as the native one. It needs Node.js.
#
# Usage: tools/check_web.sh [ROM.zip]    (default: roms/sf2.zip)
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
rom=$(realpath "${1:-$root/roms/sf2.zip}")
"$root/tools/build_web.sh"
cd "$root"
native=$(cargo run --quiet --release -p fightnow-web --example self_check -- "$rom")
web=$(node --input-type=module - "$rom" target/web/fightnow_web.wasm <<'JS'
import { readFileSync } from "node:fs";
const [rom, wasm] = process.argv.slice(2).map(path => readFileSync(path));
const { instance: { exports: core } } = await WebAssembly.instantiate(wasm);
const at = core.upload_buffer(rom.length);
new Uint8Array(core.memory.buffer, at, rom.length).set(rom);
if (!core.load_rom()) throw new Error("the ROM set was rejected");
console.log((core.self_check() >>> 0).toString(16).padStart(8, "0"));
JS
)
echo "native $native, web $web"
[[ $native == "$web" && $web != 00000000 ]] && echo OK
