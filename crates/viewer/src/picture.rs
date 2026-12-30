//! Writes some of the graphics of the ROM as a PNG that a mod can bring back, with changes.

use fightnow_core::{
    any::AnySet, checksum::crc32, mods, palette::Rgb, png::Picture, video::TRANSPARENT_PEN,
};

/// The most that a block of deflate without compression can have.
const BLOCK: usize = 0xFFFF;

fn adler32(data: &[u8]) -> u32 {
    let (a, b) = data.iter().fold((1, 0), |(a, b), byte| {
        let a = (a + u32::from(*byte)) % 65521;
        (a, (b + a) % 65521)
    });
    b << 16 | a
}

/// A PNG file with a list of 16 colors. The one of the pen that is not drawn is transparent.
pub fn png(picture: &Picture, colors: &[Rgb; 16]) -> Vec<u8> {
    let rows: Vec<u8> = picture
        .pens
        .chunks(picture.width)
        .flat_map(|row| std::iter::once(0).chain(row.iter().copied()))
        .collect();
    let mut stream = vec![0x78, 1];
    let blocks = rows.chunks(BLOCK);
    let last = blocks.len() - 1;
    for (i, block) in blocks.enumerate() {
        let length = block.len() as u16;
        stream.push((i == last).into());
        stream.extend(length.to_le_bytes());
        stream.extend((!length).to_le_bytes());
        stream.extend(block);
    }
    stream.extend(adler32(&rows).to_be_bytes());
    let sides = [picture.width, picture.height].map(|side| (side as u32).to_be_bytes());
    let header = [sides.as_flattened(), &[8, 3, 0, 0, 0]].concat();
    let mut solid = [255; TRANSPARENT_PEN as usize + 1];
    solid[TRANSPARENT_PEN as usize] = 0;
    let mut file = b"\x89PNG\r\n\x1A\n".to_vec();
    for (kind, contents) in [
        (b"IHDR", &header[..]),
        (b"PLTE", colors.as_flattened()),
        (b"tRNS", &solid),
        (b"IDAT", &stream),
        (b"IEND", &[]),
    ] {
        file.extend((contents.len() as u32).to_be_bytes());
        let part = [kind, contents].concat();
        file.extend(&part);
        file.extend(crc32(&part).to_be_bytes());
    }
    file
}

/// Some tiles, as the lines of a mod name them: `sprites`, `0x120` and `4x6`, for example. The
/// colors are those of a character or of an address, or grays.
pub fn tiles(
    set: &AnySet,
    [kind, code, size]: [&str; 3],
    colors: Option<&str>,
) -> Result<Vec<u8>, String> {
    let number = |text: &str| match text.strip_prefix("0x") {
        Some(digits) => usize::from_str_radix(digits, 16).ok(),
        None => text.parse().ok(),
    };
    let size = size.split_once('x').and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?)));
    let picture = number(code)
        .zip(size)
        .filter(|(_, (columns, rows))| *columns <= 16 && *rows <= 256)
        .and_then(|(code, size)| mods::picture(set, kind, code, size))
        .ok_or("there are no such tiles")?;
    let colors = match colors {
        Some(place) => {
            mods::palette(set, place).ok_or_else(|| format!("{place}: no colors there"))?
        }
        None => std::array::from_fn(|i| [17 * i as u8; 3]),
    };
    Ok(png(&picture, &colors))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_can_be_read_again() {
        // More than a block.
        let (width, height) = (256, 300);
        let pens = (0..width * height).map(|i| (i % 7 + i / 256 % 9) as u8).collect();
        let colors = vec![[1, 2, 3]; 16];
        let picture = Picture { width, height, colors, pens };
        assert_eq!(Picture::read(&png(&picture, &[[1, 2, 3]; 16])).unwrap(), picture);
        assert_eq!(adler32(b"Wikipedia"), 0x11E6_0398);
    }
}
