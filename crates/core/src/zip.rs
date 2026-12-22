//! Minimal zip reader: stored and deflated files, no encryption and no zip64.

use crate::{
    checksum::crc32,
    inflate::{InflateError, inflate},
};
use alloc::{string::String, vec::Vec};
use core::fmt;

/// Why a zip file could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ZipError {
    /// The data has no zip directory.
    NotAZip,
    /// The directory or a file header is damaged.
    Damaged,
    /// The file uses a zip feature this reader does not support.
    Unsupported(&'static str),
    /// The compressed data of a file is damaged.
    Inflate(InflateError),
    /// The contents of a file do not match its checksum.
    BadChecksum,
}

impl fmt::Display for ZipError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAZip => write!(f, "not a zip file"),
            Self::Damaged => write!(f, "the zip file is damaged"),
            Self::Unsupported(what) => write!(f, "unsupported zip feature: {what}"),
            Self::Inflate(error) => write!(f, "the zip file is damaged: {error}"),
            Self::BadChecksum => write!(f, "the zip file is damaged: checksum mismatch"),
        }
    }
}

impl core::error::Error for ZipError {}

/// A file listed in the zip directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Path inside the zip.
    pub name: String,
    /// Uncompressed size in bytes.
    pub size: u32,
    /// CRC-32 of the uncompressed contents, as announced by the zip.
    pub crc: u32,
    flags: u16,
    method: u16,
    compressed_size: u32,
    header: u32,
}

/// A zip file held in memory.
pub struct Zip<'a> {
    data: &'a [u8],
    entries: Vec<Entry>,
}

fn u16_at(data: &[u8], offset: usize) -> Result<u16, ZipError> {
    let bytes = data.get(offset..).and_then(|d| d.first_chunk()).ok_or(ZipError::Damaged)?;
    Ok(u16::from_le_bytes(*bytes))
}

fn u32_at(data: &[u8], offset: usize) -> Result<u32, ZipError> {
    let bytes = data.get(offset..).and_then(|d| d.first_chunk()).ok_or(ZipError::Damaged)?;
    Ok(u32::from_le_bytes(*bytes))
}

impl<'a> Zip<'a> {
    /// Reads the directory of a zip file.
    pub fn new(data: &'a [u8]) -> Result<Self, ZipError> {
        // The end record is 22 bytes plus a comment of up to 64 KiB.
        let last = data.len().checked_sub(22).ok_or(ZipError::NotAZip)?;
        let end = (last.saturating_sub(0xFFFF)..=last)
            .rev()
            .find(|&i| data[i..].starts_with(b"PK\x05\x06"))
            .ok_or(ZipError::NotAZip)?;
        let count = u16_at(data, end + 10)?;
        let mut at = u32_at(data, end + 16)? as usize;
        if count == 0xFFFF || at == 0xFFFF_FFFF {
            return Err(ZipError::Unsupported("zip64"));
        }
        let mut entries = Vec::with_capacity(count.into());
        for _ in 0..count {
            if !data.get(at..).is_some_and(|d| d.starts_with(b"PK\x01\x02")) {
                return Err(ZipError::Damaged);
            }
            let name_length = usize::from(u16_at(data, at + 28)?);
            let name = data.get(at + 46..at + 46 + name_length).ok_or(ZipError::Damaged)?;
            entries.push(Entry {
                name: String::from_utf8_lossy(name).into_owned(),
                flags: u16_at(data, at + 8)?,
                method: u16_at(data, at + 10)?,
                crc: u32_at(data, at + 16)?,
                compressed_size: u32_at(data, at + 20)?,
                size: u32_at(data, at + 24)?,
                header: u32_at(data, at + 42)?,
            });
            at += 46
                + name_length
                + usize::from(u16_at(data, at + 30)?)
                + usize::from(u16_at(data, at + 32)?);
        }
        Ok(Self { data, entries })
    }

    /// The files in the zip, in directory order.
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// Decompresses a file of this zip and checks it against its CRC-32.
    pub fn read(&self, entry: &Entry) -> Result<Vec<u8>, ZipError> {
        if entry.flags & 1 != 0 {
            return Err(ZipError::Unsupported("encryption"));
        }
        let header = entry.header as usize;
        if !self.data.get(header..).is_some_and(|d| d.starts_with(b"PK\x03\x04")) {
            return Err(ZipError::Damaged);
        }
        let start = header
            + 30
            + usize::from(u16_at(self.data, header + 26)?)
            + usize::from(u16_at(self.data, header + 28)?);
        let packed = self
            .data
            .get(start..start + entry.compressed_size as usize)
            .ok_or(ZipError::Damaged)?;
        let contents = match entry.method {
            0 if entry.size == entry.compressed_size => packed.to_vec(),
            0 => return Err(ZipError::Damaged),
            8 => inflate(packed, entry.size as usize).map_err(ZipError::Inflate)?,
            _ => return Err(ZipError::Unsupported("compression method")),
        };
        if crc32(&contents) == entry.crc { Ok(contents) } else { Err(ZipError::BadChecksum) }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Builds a zip with stored (uncompressed) files.
    pub(crate) fn stored_zip(files: &[(&str, &[u8])]) -> Vec<u8> {
        let (mut out, mut directory) = (Vec::new(), Vec::new());
        for (name, data) in files {
            let offset = out.len() as u32;
            let mut common = Vec::new();
            common.extend([20, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
            common.extend(crc32(data).to_le_bytes());
            common.extend((data.len() as u32).to_le_bytes());
            common.extend((data.len() as u32).to_le_bytes());
            common.extend((name.len() as u16).to_le_bytes());
            common.extend([0, 0]);
            out.extend(b"PK\x03\x04");
            out.extend(&common);
            out.extend(name.as_bytes());
            out.extend(*data);
            directory.extend(b"PK\x01\x02\x14\0");
            directory.extend(&common);
            directory.extend([0; 10]);
            directory.extend(offset.to_le_bytes());
            directory.extend(name.as_bytes());
        }
        let start = out.len() as u32;
        out.extend(&directory);
        out.extend(b"PK\x05\x06\0\0\0\0");
        out.extend((files.len() as u16).to_le_bytes());
        out.extend((files.len() as u16).to_le_bytes());
        out.extend((directory.len() as u32).to_le_bytes());
        out.extend(start.to_le_bytes());
        out.extend([0, 0]);
        out
    }

    #[test]
    fn lists_and_reads_files() {
        let data = stored_zip(&[("a.bin", b"first"), ("dir/b.bin", b"second")]);
        let zip = Zip::new(&data).unwrap();
        let names: Vec<_> = zip.entries().iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["a.bin", "dir/b.bin"]);
        assert_eq!(zip.entries()[1].crc, crc32(b"second"));
        assert_eq!(zip.read(&zip.entries()[1]).unwrap(), b"second");
    }

    #[test]
    fn detects_damage() {
        assert_eq!(Zip::new(b"hello").err(), Some(ZipError::NotAZip));
        assert_eq!(Zip::new(&[0; 100]).err(), Some(ZipError::NotAZip));
        let mut data = stored_zip(&[("a.bin", b"first")]);
        let contents = data.windows(5).position(|w| w == b"first").unwrap();
        data[contents] ^= 1;
        let zip = Zip::new(&data).unwrap();
        assert_eq!(zip.read(&zip.entries()[0]), Err(ZipError::BadChecksum));
    }
}
