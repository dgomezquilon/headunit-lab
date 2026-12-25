//! Finds who is affected by a Cargo.lock change, so that updating a dependency of one crate does
//! not re-test the others.

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

type Package = (String, String); // name, version

struct Lock {
    /// Package to (its fingerprint, its dependencies as written: `name` or `name version`).
    packages: BTreeMap<Package, (String, Vec<String>)>,
}

impl Lock {
    fn parse(text: &str) -> Result<Self, Box<dyn Error>> {
        let table: toml::Table = text.parse()?;
        let mut packages = BTreeMap::new();
        for p in table.get("package").and_then(|p| p.as_array()).ok_or("Cargo.lock without packages")? {
            let get = |k: &str| p.get(k).and_then(|v| v.as_str()).unwrap_or_default().to_owned();
            let deps: Vec<String> = (p.get("dependencies").and_then(|d| d.as_array()).into_iter().flatten())
                .filter_map(|d| d.as_str().map(str::to_owned))
                .collect();
            let fingerprint = format!("{}{}{deps:?}", get("source"), get("checksum"));
            packages.insert((get("name"), get("version")), (fingerprint, deps));
        }
        Ok(Self { packages })
    }

    fn resolves_to(dep: &str, package: &Package) -> bool {
        let mut words = dep.split(' ');
        words.next() == Some(&package.0) && words.next().is_none_or(|v| v == package.1)
    }
}

/// Names of all packages in `new` that changed or that depend, at any depth, on one that did.
pub fn users_of_changes(old: &str, new: &str) -> Result<BTreeSet<String>, Box<dyn Error>> {
    let (old, new) = (Lock::parse(old)?, Lock::parse(new)?);
    let mut dirty: BTreeSet<&Package> =
        new.packages.iter().filter(|(k, v)| old.packages.get(*k) != Some(v)).map(|(k, _)| k).collect();
    loop {
        let more: Vec<&Package> = (new.packages.iter())
            .filter(|(k, (_, deps))| {
                !dirty.contains(k) && deps.iter().any(|d| dirty.iter().any(|p| Lock::resolves_to(d, p)))
            })
            .map(|(k, _)| k)
            .collect();
        if more.is_empty() {
            return Ok(dirty.into_iter().map(|(name, _)| name.clone()).collect());
        }
        dirty.extend(more);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lock(png: &str) -> String {
        let package = |name: &str, version: &str, deps: &str| {
            format!("[[package]]\nname = \"{name}\"\nversion = \"{version}\"\ndependencies = [{deps}]\n")
        };
        [
            package("png", png, ""),
            package("image", "1.0.0", "\"png\""),
            package("hul-viewer", "0.1.0", "\"image\""),
            package("hul-wire", "0.1.0", ""),
        ]
        .concat()
    }

    #[test]
    fn an_update_reaches_only_its_users() {
        let users = users_of_changes(&lock("1.0.0"), &lock("1.0.1")).unwrap();
        assert_eq!(users.into_iter().collect::<Vec<_>>(), ["hul-viewer", "image", "png"]);
        assert!(users_of_changes(&lock("1.0.0"), &lock("1.0.0")).unwrap().is_empty());
    }
}
