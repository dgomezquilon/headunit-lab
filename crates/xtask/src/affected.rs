use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fs;
use std::path::Path;

use serde_json::Value;

use crate::{capture, lock};

/// Files outside a crate that its build or tests read.
const EXTRA_INPUTS: &[(&str, &str)] =
    &[("spec/", "hul-gl-codegen"), ("profiles/", "hul-platform"), ("rustfmt.toml", "hul-gl-codegen")];

/// Changes here can break any crate.
const GLOBAL: &[&str] = &["Cargo.toml", ".cargo/", ".github/workflows/"];

/// The container test exercises these end to end.
const BENCH_CRATES: &[&str] = &[
    "hul-gl-shim",
    "hul-gl-host",
    "hul-display-client",
    "hul-display-hub",
    "hul-ipc",
    "hul-ipc-shim",
    "hul-cli",
];
const BENCH_FILES: &[&str] = &["docker/", "tests/", ".dockerignore"];

pub struct Workspace {
    /// Crate directory, relative to the root and ending in `/`, and crate name.
    pub dirs: Vec<(String, String)>,
    /// Crate name to the workspace crates it depends on, tests included.
    pub deps: BTreeMap<String, BTreeSet<String>>,
}

pub enum Change {
    Everything,
    Some { files: Vec<String>, crates: BTreeSet<String> },
}

#[derive(Debug, PartialEq, Eq)]
pub struct Plan {
    pub crates: BTreeSet<String>,
    pub bench: bool,
}

impl Workspace {
    pub fn load() -> Result<Self, Box<dyn Error>> {
        Self::parse(&capture("cargo", &["metadata", "--no-deps", "--format-version", "1"])?)
    }

    fn parse(metadata: &str) -> Result<Self, Box<dyn Error>> {
        let v: Value = serde_json::from_str(metadata)?;
        let text = |v: &Value| v.as_str().map(str::to_owned).ok_or("unexpected cargo metadata");
        let root = text(&v["workspace_root"])?;
        let (mut dirs, mut deps) = (Vec::new(), BTreeMap::new());
        for p in v["packages"].as_array().ok_or("unexpected cargo metadata")? {
            let (name, manifest) = (text(&p["name"])?, text(&p["manifest_path"])?);
            let dir = Path::new(&manifest).parent().and_then(|d| d.strip_prefix(&root).ok());
            dirs.push((format!("{}/", dir.ok_or("crate outside the workspace")?.display()), name.clone()));
            // Only workspace dependencies have a path.
            let local = p["dependencies"].as_array().into_iter().flatten().filter(|d| !d["path"].is_null());
            deps.insert(name, local.map(|d| text(&d["name"])).collect::<Result<_, _>>()?);
        }
        Ok(Self { dirs, deps })
    }

    fn with_dependents(&self, mut set: BTreeSet<String>) -> BTreeSet<String> {
        loop {
            let more: Vec<_> = (self.deps.iter())
                .filter(|(name, deps)| !set.contains(*name) && !deps.is_disjoint(&set))
                .map(|(name, _)| name.clone())
                .collect();
            if more.is_empty() {
                return set;
            }
            set.extend(more);
        }
    }
}

impl Change {
    /// Everything that differs from the point where this branch left `base`.
    pub fn since(base: &str, workspace: &Workspace) -> Result<Self, Box<dyn Error>> {
        let fork = capture("git", &["merge-base", base, "HEAD"])?;
        let fork = fork.trim();
        let mut files: Vec<String> =
            capture("git", &["diff", "--name-only", "--no-renames", fork])?.lines().map(Into::into).collect();
        files
            .extend(capture("git", &["ls-files", "--others", "--exclude-standard"])?.lines().map(Into::into));
        let mut crates = BTreeSet::new();
        if files.iter().any(|f| f == "Cargo.lock") {
            let old = capture("git", &["show", &format!("{fork}:Cargo.lock")])?;
            crates = lock::users_of_changes(&old, &fs::read_to_string("Cargo.lock")?)?;
            crates.retain(|c| workspace.deps.contains_key(c));
        }
        Ok(Self::Some { files, crates })
    }
}

pub fn plan(workspace: &Workspace, change: &Change) -> Plan {
    let all = || Plan { crates: workspace.deps.keys().cloned().collect(), bench: true };
    let Change::Some { files, crates } = change else { return all() };
    if files.iter().any(|f| GLOBAL.iter().any(|g| f.starts_with(g))) {
        return all();
    }
    let mut touched = crates.clone();
    for file in files {
        let owners = workspace.dirs.iter().filter(|(dir, _)| file.starts_with(dir)).map(|(_, c)| c.as_str());
        let readers = EXTRA_INPUTS.iter().filter(|(path, _)| file.starts_with(path)).map(|(_, c)| *c);
        touched.extend(owners.chain(readers).map(str::to_owned));
    }
    let crates = workspace.with_dependents(touched);
    let bench = BENCH_CRATES.iter().any(|c| crates.contains(*c))
        || files.iter().any(|f| BENCH_FILES.iter().any(|b| f.starts_with(b)));
    Plan { crates, bench }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// wire <- proto <- shim; platform and codegen stand alone.
    fn workspace() -> Workspace {
        let crates: [(&str, &[&str]); 5] = [
            ("hul-wire", &[]),
            ("hul-gl-proto", &["hul-wire"]),
            ("hul-gl-shim", &["hul-gl-proto"]),
            ("hul-platform", &[]),
            ("hul-gl-codegen", &[]),
        ];
        Workspace {
            dirs: crates.iter().map(|(n, _)| (format!("crates/{}/", &n[4..]), n.to_string())).collect(),
            deps: crates
                .iter()
                .map(|(n, d)| (n.to_string(), d.iter().map(|d| d.to_string()).collect()))
                .collect(),
        }
    }

    fn affected(files: &[&str]) -> (Vec<String>, bool) {
        let files = files.iter().map(|f| f.to_string()).collect();
        let p = plan(&workspace(), &Change::Some { files, crates: BTreeSet::new() });
        (p.crates.into_iter().collect(), p.bench)
    }

    #[test]
    fn a_leaf_change_stays_in_its_crate() {
        assert_eq!(affected(&["crates/platform/src/lib.rs"]), (vec!["hul-platform".into()], false));
        assert_eq!(affected(&["profiles/new.toml"]), (vec!["hul-platform".into()], false));
    }

    #[test]
    fn a_base_change_reaches_every_dependent() {
        let (crates, bench) = affected(&["crates/wire/src/lib.rs"]);
        assert_eq!(crates, ["hul-gl-proto", "hul-gl-shim", "hul-wire"]);
        assert!(bench);
    }

    #[test]
    fn documentation_runs_nothing_and_ci_runs_everything() {
        assert_eq!(affected(&["README.md", "docs/architecture.md"]), (vec![], false));
        assert_eq!(affected(&[".github/workflows/ci.yml"]).0.len(), 5);
        assert_eq!(affected(&["docker/bench.sh"]), (vec![], true));
    }

    #[test]
    fn this_workspace_is_understood() {
        let w = Workspace::load().unwrap();
        assert!(w.dirs.contains(&("crates/xtask/".into(), "hul-xtask".into())));
        assert!(w.deps["hul-gl-shim"].contains("hul-gl-proto"));
        for name in BENCH_CRATES.iter().chain(EXTRA_INPUTS.iter().map(|(_, c)| c)) {
            assert!(w.deps.contains_key(*name), "{name} was renamed");
        }
    }
}
