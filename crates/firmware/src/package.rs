//! Finds and copies parts of an update package, zipped or already unpacked.

use std::fs::{self, File};
use std::io::{self, BufReader, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use zip::ZipArchive;

use crate::TransferList;

pub struct Package(Source);

enum Source {
    Zip(Box<ZipArchive<BufReader<File>>>),
    Dir(PathBuf),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// Path inside the package, with `/` between parts.
    pub name: String,
    pub size: u64,
}

fn invalid(what: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, what.into())
}

fn walk(root: &Path, dir: &Path, found: &mut Vec<Entry>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let kind = entry.file_type()?; // does not follow links
        if kind.is_dir() {
            walk(root, &entry.path(), found)?;
        } else if kind.is_file() {
            let path = entry.path();
            let name = path.strip_prefix(root).map_err(io::Error::other)?;
            let parts: Vec<_> = name.iter().map(|p| p.to_string_lossy()).collect();
            found.push(Entry { name: parts.join("/"), size: entry.metadata()?.len() });
        }
    }
    Ok(())
}

impl Package {
    pub fn open(path: &Path) -> io::Result<Self> {
        if path.is_dir() {
            return Ok(Self(Source::Dir(path.to_owned())));
        }
        let mut file = File::open(path)?;
        let mut magic = [0; 6];
        let n = file.read(&mut magic)?;
        if magic[..n] == *b"7z\xBC\xAF\x27\x1C" {
            return Err(invalid("this is a .7z file: unpack it first and give me the folder"));
        }
        file.seek(SeekFrom::Start(0))?;
        Ok(Self(Source::Zip(Box::new(ZipArchive::new(BufReader::new(file))?))))
    }

    /// All files, by name.
    pub fn entries(&mut self) -> io::Result<Vec<Entry>> {
        let mut found = Vec::new();
        match &mut self.0 {
            Source::Dir(root) => walk(root, root, &mut found)?,
            Source::Zip(zip) => {
                for i in 0..zip.len() {
                    let f = zip.by_index_raw(i)?;
                    if f.is_file() {
                        found.push(Entry { name: f.name()?.into_owned(), size: f.size() });
                    }
                }
            }
        }
        found.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(found)
    }

    /// `name` must come from [`Package::entries`].
    pub fn read(&mut self, name: &str) -> io::Result<Box<dyn Read + '_>> {
        Ok(match &mut self.0 {
            Source::Dir(root) => Box::new(File::open(root.join(name))?),
            Source::Zip(zip) => Box::new(zip.by_name(name)?),
        })
    }

    pub fn read_text(&mut self, name: &str) -> io::Result<String> {
        let mut text = String::new();
        self.read(name)?.take(16 << 20).read_to_string(&mut text)?;
        Ok(text)
    }

    /// Turns the system partition of an `update.zip` into the disk image it stands for.
    pub fn rebuild_system(&mut self, image: &mut File) -> io::Result<u64> {
        let entries = self.entries()?;
        let has = |name: &str| entries.iter().any(|e| e.name == name);
        if has("system.new.dat.br") {
            return Err(invalid("the system image is Brotli-compressed, which is not supported yet"));
        }
        if !has("system.transfer.list") || !has("system.new.dat") {
            return Err(invalid("no system partition in this archive"));
        }
        let list = TransferList::parse(&self.read_text("system.transfer.list")?)?;
        image.set_len(list.image_bytes())?;
        list.rebuild(&mut self.read("system.new.dat")?, image)?;
        image.flush()?;
        Ok(list.image_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::BLOCK;
    use zip::write::{SimpleFileOptions, ZipWriter};

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("hul-package-{name}-{}", std::process::id()));
        _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_zip(path: &Path, files: &[(&str, &[u8])]) {
        let mut zip = ZipWriter::new(File::create(path).unwrap());
        for (name, data) in files {
            zip.start_file(*name, SimpleFileOptions::default()).unwrap();
            zip.write_all(data).unwrap();
        }
        zip.finish().unwrap();
    }

    #[test]
    fn a_zip_and_a_folder_look_the_same() {
        let dir = scratch("same");
        write_zip(&dir.join("p.zip"), &[("Meta/main.mnf", b"{}"), ("Data/a", b"abc")]);
        for (name, data) in [("Meta/main.mnf", "{}"), ("Data/a", "abc")] {
            let path = dir.join("p").join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, data).unwrap();
        }
        let mut zip = Package::open(&dir.join("p.zip")).unwrap();
        let mut folder = Package::open(&dir.join("p")).unwrap();
        assert_eq!(zip.entries().unwrap(), folder.entries().unwrap());
        assert_eq!(zip.read_text("Data/a").unwrap(), "abc");
        assert_eq!(folder.read_text("Data/a").unwrap(), "abc");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_system_image_is_rebuilt() {
        let dir = scratch("system");
        let (path, block) = (dir.join("update.zip"), [7; BLOCK as usize]);
        write_zip(&path, &[("system.transfer.list", b"1\n1\nnew 2,1,2\n"), ("system.new.dat", &block)]);
        let mut image = File::create(dir.join("system.img")).unwrap();
        assert_eq!(Package::open(&path).unwrap().rebuild_system(&mut image).unwrap(), 2 * BLOCK);
        assert_eq!(fs::read(dir.join("system.img")).unwrap(), [[0; BLOCK as usize], block].concat());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_7z_file_gets_a_useful_message() {
        let dir = scratch("7z");
        fs::write(dir.join("p.7z"), b"7z\xBC\xAF\x27\x1C....").unwrap();
        let error = Package::open(&dir.join("p.7z")).err().unwrap();
        assert!(error.to_string().contains("unpack it first"));
        fs::remove_dir_all(dir).unwrap();
    }
}
