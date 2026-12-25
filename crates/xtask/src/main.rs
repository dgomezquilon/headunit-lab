//! `cargo xtask affected`: which crates can a change break?
//!
//! The answer is the crates whose files changed, plus every crate that depends on them. Changes
//! to Cargo.lock are traced to the crates that use the updated dependencies. Both CI and
//! `just test` run only what this prints.

mod affected;
mod lock;

use std::error::Error;
use std::process::{Command, ExitCode};

use affected::{Change, Workspace, plan};

const USAGE: &str = "\
cargo xtask affected [--base REF] [--all] [--json]

Compares the working tree with REF (default: origin/main).";

pub fn capture(program: &str, args: &[&str]) -> Result<String, Box<dyn Error>> {
    let out = Command::new(program).args(args).output()?;
    if !out.status.success() {
        return Err(format!("{program} {}: {}", args.join(" "), String::from_utf8_lossy(&out.stderr)).into());
    }
    Ok(String::from_utf8(out.stdout)?)
}

fn run() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() != Some("affected") {
        return Err(USAGE.into());
    }
    let (mut base, mut all, mut json) = ("origin/main".to_owned(), false, false);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--base" => base = args.next().ok_or(USAGE)?,
            "--all" => all = true,
            "--json" => json = true,
            _ => return Err(USAGE.into()),
        }
    }
    let workspace = Workspace::load()?;
    let change = if all { Change::Everything } else { Change::since(&base, &workspace)? };
    let plan = plan(&workspace, &change);
    if json {
        println!("{}", serde_json::json!({ "crates": plan.crates, "bench": plan.bench }));
    } else {
        // Cargo arguments, ready for a shell.
        println!("{}", plan.crates.iter().map(|c| format!("-p {c}")).collect::<Vec<_>>().join(" "));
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
