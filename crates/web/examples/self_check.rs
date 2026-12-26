//! Prints the checksum of the prototype's pictures when it runs natively. See
//! `tools/check_web.sh`.

use fightnow_core::{
    any::{AnyGame, AnyMatch, AnySet},
    game::Match,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args().nth(1).ok_or("usage: self_check ROM.zip [KEY]")?;
    let key = std::env::args().nth(2).map(std::fs::read).transpose()?;
    let set = AnySet::from_zip(&std::fs::read(path)?, key.as_slice())?;
    let mut game = AnyGame::new(set, AnyMatch::Street(Match::default()), 0)?;
    println!("{:08x}", game.self_check()?);
    Ok(())
}
