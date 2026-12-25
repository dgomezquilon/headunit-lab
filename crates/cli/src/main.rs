//! `hul`: inspects firmware files and tells which head unit profile they belong to.

mod unpack;

use std::error::Error;
use std::fs::{self, File};
use std::io::BufReader;
use std::path::PathBuf;
use std::process::ExitCode;

use hul_firmware::{Manifest, TransferList, sha256, verify};
use hul_platform::{Train, built_in};
use lexopt::prelude::*;

const USAGE: &str = "\
hul profiles                      list the head units the lab knows
hul identify NAME                 find the profile for a train or package file name
hul manifest main.mnf             show the release described by a package manifest
hul sha256 FILE [EXPECTED]        hash a file, or check it against a published hash
hul rebuild LIST DATA IMAGE       turn system.transfer.list + system.new.dat into an ext4 image
hul unpack PACKAGE DIR [--sha256 HASH] [--system ENTRY] [--interface ENTRY]
                                  prepare a package (.zip or folder) for docker/bench.sh import";

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn profiles() {
    for p in built_in() {
        let screens: Vec<_> =
            p.displays.iter().map(|d| format!("{} {}x{}", d.name, d.width, d.height)).collect();
        println!("{:<12} {:<9} {} ({})", p.id, p.status, p.name, screens.join(", "));
    }
}

fn identify(name: &str) -> Result<()> {
    let train = Train::parse(name).ok_or("no firmware train in that name")?;
    let version = train.version.map_or(String::new(), |v| format!(", software {v:04}"));
    println!("train {}{version}", train.full);
    let found: Vec<_> = built_in().into_iter().filter(|p| p.matches(&train)).collect();
    if found.is_empty() {
        return Err("no profile covers it yet; see docs/adding-a-head-unit.md".into());
    }
    for p in found {
        println!("profile {} ({}): {}", p.id, p.status, p.name);
    }
    Ok(())
}

fn rebuild(list: PathBuf, data: PathBuf, image: PathBuf) -> Result<()> {
    let list = TransferList::parse(&fs::read_to_string(list)?)?;
    let mut out = File::create_new(&image).map_err(|e| format!("{}: {e}", image.display()))?;
    out.set_len(list.image_bytes())?;
    list.rebuild(&mut File::open(data)?, &mut out)?;
    println!("{} bytes in {}", list.image_bytes(), image.display());
    Ok(())
}

fn run() -> Result<()> {
    let mut words: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    if words.first().is_some_and(|w| w == "unpack") {
        return unpack::run(words.split_off(1));
    }
    words.clear();
    let mut args = lexopt::Parser::from_env();
    while let Some(arg) = args.next()? {
        match arg {
            Short('h') | Long("help") => {
                println!("{USAGE}");
                return Ok(());
            }
            Value(v) => words.push(v),
            _ => return Err(arg.unexpected().into()),
        }
    }
    let command = words.first().and_then(|w| w.to_str()).unwrap_or("").to_owned();
    let open = |i: usize| File::open(&words[i]).map_err(|e| format!("{}: {e}", words[i].display()));
    match (command.as_str(), words.len()) {
        ("profiles", 1) => profiles(),
        ("identify", 2) => identify(&words[1].clone().string()?)?,
        ("manifest", 2) => {
            let m = Manifest::parse(&fs::read_to_string(&words[1])?)?;
            println!("release {}", m.release);
            println!("version {}", m.version.as_deref().unwrap_or("unknown"));
            println!("variant {}", m.variant.as_deref().unwrap_or("unknown"));
        }
        ("sha256", 2) => println!("{}", sha256(BufReader::new(open(1)?))?),
        ("sha256", 3) => {
            verify(open(1)?, &words[2].clone().string()?)?.map_err(|m| m.to_string())?;
            println!("OK");
        }
        ("rebuild", 4) => rebuild((&words[1]).into(), (&words[2]).into(), (&words[3]).into())?,
        _ => return Err(USAGE.into()),
    }
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
