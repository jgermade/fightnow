//! Prints the checksum of the prototype's pictures when it runs natively. See
//! `tools/check_web.sh`.

use fightnow_core::{
    game::{Game, Match},
    rom::RomSet,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args().nth(1).ok_or("usage: self_check ROM.zip")?;
    let mut game = Game::new(RomSet::from_zip(&std::fs::read(path)?)?, Match::default())?;
    println!("{:08x}", game.self_check()?);
    Ok(())
}
