//! The Android "block image" format, used by some units to ship their system partition.

use std::io::{self, Read, Seek, SeekFrom, Write};

pub const BLOCK: u64 = 4096;

/// A parsed `system.transfer.list` of a full (not incremental) update.
#[derive(Debug, PartialEq, Eq)]
pub struct TransferList {
    /// Block ranges, in the order in which `system.new.dat` fills them.
    new: Vec<(u64, u64)>,
    /// Size of the image, in blocks.
    blocks: u64,
}

fn invalid(what: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, what.into())
}

/// `4,0,10,20,30` means the ranges 0..10 and 20..30.
fn ranges(text: &str) -> Option<Vec<(u64, u64)>> {
    let mut numbers = text.split(',').map(|n| n.parse::<u64>());
    let count = numbers.next()?.ok()?;
    let numbers = numbers.collect::<Result<Vec<_>, _>>().ok()?;
    if numbers.len() as u64 != count || !count.is_multiple_of(2) {
        return None;
    }
    let pairs: Vec<_> = numbers.as_chunks().0.iter().map(|[a, b]| (*a, *b)).collect();
    pairs.iter().all(|(a, b)| a < b && *b <= u64::MAX / BLOCK).then_some(pairs)
}

impl TransferList {
    pub fn parse(text: &str) -> io::Result<Self> {
        let mut lines = text.lines();
        let version: u32 =
            lines.next().and_then(|l| l.trim().parse().ok()).ok_or_else(|| invalid("not a transfer list"))?;
        if !(1..=4).contains(&version) {
            return Err(invalid(format!("transfer list version {version} is not supported")));
        }
        // Total written blocks, then two stash limits since version 2. None of them are needed.
        let commands = lines.skip(if version == 1 { 1 } else { 3 });
        let (mut new, mut blocks) = (Vec::new(), 0);
        for line in commands.filter(|l| !l.trim().is_empty()) {
            let (command, args) = line.trim().split_once(' ').unwrap_or((line, ""));
            if !matches!(command, "new" | "zero" | "erase") {
                return Err(invalid(format!("`{command}` needs a previous version of the image")));
            }
            let parsed = ranges(args).ok_or_else(|| invalid(format!("bad ranges in: {line}")))?;
            // Erased blocks may lie past the end of the file system.
            if command != "erase" {
                blocks = parsed.iter().map(|r| r.1).fold(blocks, u64::max);
            }
            if command == "new" {
                new.extend(parsed);
            }
        }
        if new.is_empty() {
            return Err(invalid("the transfer list writes nothing"));
        }
        Ok(Self { new, blocks })
    }

    pub fn image_bytes(&self) -> u64 {
        self.blocks * BLOCK
    }

    /// Rebuilds the partition image from `system.new.dat`. Blocks that are not in it stay zero.
    pub fn rebuild(&self, data: &mut impl Read, image: &mut (impl Write + Seek)) -> io::Result<()> {
        for (first, end) in &self.new {
            let len = (end - first) * BLOCK;
            image.seek(SeekFrom::Start(first * BLOCK))?;
            if io::copy(&mut data.by_ref().take(len), image)? != len {
                return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "the data file is too short"));
            }
        }
        if data.read(&mut [0])? != 0 {
            return Err(invalid("the data file is longer than the transfer list says"));
        }
        image.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn block(v: u8) -> Vec<u8> {
        vec![v; BLOCK as usize]
    }

    #[test]
    fn blocks_land_where_the_list_says() {
        let list = TransferList::parse("4\n3\n0\n0\nerase 2,0,9\nnew 4,2,3,0,1\nzero 2,1,2\n").unwrap();
        assert_eq!(list.image_bytes(), 3 * BLOCK);
        let mut image = Cursor::new(Vec::new());
        list.rebuild(&mut &[block(7), block(8)].concat()[..], &mut image).unwrap();
        assert_eq!(image.into_inner(), [block(8), block(0), block(7)].concat());
    }

    #[test]
    fn data_of_the_wrong_size_is_an_error() {
        let list = TransferList::parse("1\n1\nnew 2,0,1\n").unwrap();
        let build = |d: &[u8]| list.rebuild(&mut &d[..], &mut Cursor::new(Vec::new()));
        assert!(build(&block(1)[1..]).is_err());
        assert!(build(&[block(1), vec![0]].concat()).is_err());
        assert!(build(&block(1)).is_ok());
    }

    #[test]
    fn incremental_and_malformed_lists_are_rejected() {
        for bad in
            ["", "9\n1\n0\n0\nnew 2,0,1", "1\n1\nmove 2,0,1", "1\n1\nnew 2,5,1", "1\n1\nnew 3,0,1", "1\n0\n"]
        {
            assert!(TransferList::parse(bad).is_err(), "{bad:?}");
        }
    }
}
