//! `hul unpack`: from an update package to the files `docker/bench.sh import` needs.

use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use hul_firmware::{Entry, Manifest, Package, verify};
use hul_platform::{Profile, Train, built_in};
use lexopt::prelude::*;

use crate::{Result, USAGE};

struct Options {
    package: PathBuf,
    out: PathBuf,
    sha256: Option<String>,
    system: Option<String>,
    interface: Option<String>,
}

fn options(args: Vec<OsString>) -> Result<Options> {
    let mut args = lexopt::Parser::from_args(args);
    let (mut package, mut out, mut sha256, mut system, mut interface) = (None, None, None, None, None);
    while let Some(arg) = args.next()? {
        match arg {
            Long("sha256") => sha256 = Some(args.value()?.string()?),
            Long("system") => system = Some(args.value()?.string()?),
            Long("interface") => interface = Some(args.value()?.string()?),
            Value(v) if package.is_none() => package = Some(v.into()),
            Value(v) if out.is_none() => out = Some(v.into()),
            _ => return Err(arg.unexpected().into()),
        }
    }
    Ok(Options { package: package.ok_or(USAGE)?, out: out.ok_or(USAGE)?, sha256, system, interface })
}

/// The only candidate, or the one the user named. A guess here would waste hours later.
fn choose(
    what: &str,
    flag: &str,
    wanted: Option<&str>,
    candidates: Vec<&Entry>,
    all: &[Entry],
) -> Result<Entry> {
    if let Some(name) = wanted {
        return Ok(all.iter().find(|e| e.name == name).ok_or(format!("no {name} in the package"))?.clone());
    }
    match candidates[..] {
        [one] => Ok(one.clone()),
        _ => {
            let (why, list) = match candidates.is_empty() {
                true => ("none found among the archives", all.iter().filter(|e| is_zip(e)).collect()),
                false => ("several found", candidates),
            };
            let list: Vec<_> = list.iter().map(|e| format!("  {} ({} bytes)", e.name, e.size)).collect();
            Err(format!("{what}: {why}; choose one with --{flag}\n{}", list.join("\n")).into())
        }
    }
}

fn is_zip(e: &Entry) -> bool {
    e.name.to_ascii_lowercase().ends_with(".zip")
}

fn has_words(e: &Entry, words: &[String]) -> bool {
    let name = e.name.to_ascii_lowercase();
    words.iter().all(|w| name.contains(&w.to_ascii_lowercase()))
}

fn find_profile(manifest: &Manifest) -> Result<Profile> {
    let version = manifest.version.as_deref().unwrap_or("");
    let name = format!("{}_MU{version}", manifest.release);
    let train = Train::parse(&name).ok_or(format!("unknown kind of release: {}", manifest.release))?;
    let mut found: Vec<_> = built_in().into_iter().filter(|p| p.matches(&train)).collect();
    match found.len() {
        1 => Ok(found.remove(0)),
        n => Err(format!("{n} profiles match release {} version {version}", manifest.release).into()),
    }
}

fn copy(package: &mut Package, entry: &Entry, to: &Path) -> Result<()> {
    println!("copying {} ({} MB)", entry.name, entry.size >> 20);
    let mut out = File::create(to)?;
    let n = io::copy(&mut package.read(&entry.name)?, &mut out)?;
    out.flush()?;
    if n == entry.size { Ok(()) } else { Err(format!("{} is cut short", entry.name).into()) }
}

pub fn run(args: Vec<OsString>) -> Result<()> {
    let o = options(args)?;
    match &o.sha256 {
        Some(_) if o.package.is_dir() => {
            return Err("a folder has no SHA-256; check the original file".into());
        }
        Some(expected) => {
            println!("checking the SHA-256 of {}", o.package.display());
            verify(File::open(&o.package)?, expected)?.map_err(|m| m.to_string())?;
        }
        None => println!("no --sha256 given: a damaged download may fail in confusing ways"),
    }
    let mut package = Package::open(&o.package)?;
    let all = package.entries()?;

    let manifests: Vec<_> = all.iter().filter(|e| e.name.rsplit('/').next() == Some("main.mnf")).collect();
    let [manifest] = manifests[..] else {
        let names: Vec<_> = all.iter().take(20).map(|e| format!("  {}", e.name)).collect();
        return Err(format!(
            "expected one main.mnf, found {}; the package has:\n{}",
            manifests.len(),
            names.join("\n")
        )
        .into());
    };
    let manifest = Manifest::parse(&package.read_text(&manifest.name)?)?;
    let profile = find_profile(&manifest)?;
    println!("release {}, profile {} ({})", manifest.release, profile.id, profile.status);

    let updates = all.iter().filter(|e| e.name.ends_with("update.zip")).collect();
    let system = choose("system partition", "system", o.system.as_deref(), updates, &all)?;
    let words = &profile.package.interface_words;
    let interfaces = all.iter().filter(|e| is_zip(e) && **e != system && has_words(e, words)).collect();
    let interface = choose("interface", "interface", o.interface.as_deref(), interfaces, &all)?;

    fs::create_dir_all(&o.out)?;
    let update = o.out.join("update.zip.tmp");
    copy(&mut package, &system, &update)?;
    println!("rebuilding the system partition");
    let rebuilt = Package::open(&update)
        .and_then(|mut u| u.rebuild_system(&mut File::create(o.out.join("system.img"))?));
    fs::remove_file(&update)?;
    println!("system.img: {} MB", rebuilt? >> 20);
    copy(&mut package, &interface, &o.out.join("interface.zip"))?;
    // Last: its presence means that the folder is complete.
    fs::write(o.out.join("unit.env"), profile.to_env())?;
    println!("ready in {}", o.out.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str) -> Entry {
        Entry { name: name.into(), size: 1 }
    }

    #[test]
    fn it_asks_instead_of_guessing() {
        let all = [entry("Data/CPU/21/update.zip"), entry("Data/CPU/31/update.zip")];
        let error = choose("system", "system", None, all.iter().collect(), &all).unwrap_err().to_string();
        assert!(error.contains("--system") && error.contains("CPU/31"), "{error}");
        let chosen = choose("system", "system", Some("Data/CPU/31/update.zip"), vec![], &all).unwrap();
        assert_eq!(chosen, all[1]);
        assert!(choose("system", "system", Some("nope"), vec![], &all).is_err());
    }

    #[test]
    fn the_manifest_selects_the_profile() {
        let manifest = |release: &str, version: Option<&str>| Manifest {
            release: release.into(),
            version: version.map(Into::into),
            variant: None,
        };
        assert_eq!(find_profile(&manifest("MOI3_EU_VW_R9850L", Some("1985"))).unwrap().id, "vw-moi3-10");
        assert!(find_profile(&manifest("MOI3_EU_VW_R9850L", None)).is_err(), "ambiguous");
        assert!(find_profile(&manifest("something else", None)).is_err());
    }
}
