//! Prints the checksum of the prototype's pictures when it runs natively. See
//! `tools/check_web.sh`.

use fightnow_core::rom::RomSet;
use fightnow_web::demo::Demo;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args().nth(1).ok_or("usage: self_check ROM.zip")?;
    let mut demo = Demo::new(RomSet::from_zip(&std::fs::read(path)?)?)?;
    println!("{:08x}", demo.self_check()?);
    Ok(())
}
