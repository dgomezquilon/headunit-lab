//! What differs between head units, as data.
//!
//! Supporting another unit should start with a new file in `profiles/`, not with an `if` in the
//! code. Code is only needed when a unit does something no profile field can express.

use std::fmt;

use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub id: String,
    pub name: String,
    /// Who built the unit; the same car model can ship with units from different vendors.
    pub vendor: String,
    pub status: Status,
    pub train: TrainMatch,
    pub displays: Vec<Display>,
    pub graphics: Graphics,
    pub package: Package,
    pub runtime: Runtime,
}

/// How far the lab gets with a unit. Never claim more than somebody has seen working.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    /// Described from public notes; nobody has run it here.
    Untested,
    /// Its interface starts and draws.
    Boots,
    /// Menus can be used.
    Usable,
}

/// Which firmware a profile is for, read from the release name (`MOI3_EU_VW_R1234L`).
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrainMatch {
    pub prefix: String,
    /// Last letter of the release, which names the vendor.
    pub suffix: String,
    /// Inclusive range of the four-digit software version (MU).
    pub versions: [u16; 2],
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Display {
    pub name: String,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Graphics {
    /// File names under which the unit's software looks for its GPU driver.
    pub driver_names: Vec<String>,
}

/// Where things are in the unit's update package.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Package {
    /// Words that the path of the interface's archive contains, in any case.
    pub interface_words: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Runtime {
    pub arch: String,
    /// Newest C library the unit has; the shim must not need a newer one.
    pub glibc: String,
    /// CPUs the software expects to see.
    pub cpus: u32,
    /// File name of the script that starts the interface.
    pub launcher: String,
    /// Directories the software writes to. They are kept in memory.
    pub writable: Vec<String>,
}

/// A firmware release name, split into the parts the lab cares about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Train<'a> {
    pub full: &'a str,
    pub prefix: &'a str,
    pub suffix: &'a str,
    /// Software version, when the name carries one (`_MU1985`).
    pub version: Option<u16>,
}

impl<'a> Train<'a> {
    /// Accepts a bare train or a package file name that starts with one.
    pub fn parse(name: &'a str) -> Option<Self> {
        let name = name.trim();
        // The release is the first word made of a letter, digits and a letter: R9850L.
        let mut start = 0;
        for word in name.split('_') {
            let release = word.split(|c: char| !c.is_ascii_alphanumeric()).next().unwrap_or("");
            let end = start + release.len();
            if start > 0 && is_release(release) {
                let version = name[end..].find("MU").and_then(|at| {
                    let digits = &name[end + at + 2..];
                    let len = digits.find(|c: char| !c.is_ascii_digit()).unwrap_or(digits.len());
                    digits[..len].parse().ok()
                });
                let suffix = &release[release.len() - 1..];
                return Some(Self { full: &name[..end], prefix: &name[..start - 1], suffix, version });
            }
            start += word.len() + 1;
        }
        None
    }
}

fn is_release(word: &str) -> bool {
    let b = word.as_bytes();
    b.len() >= 5
        && b[0].is_ascii_uppercase()
        && b[b.len() - 1].is_ascii_uppercase()
        && b[1..b.len() - 1].iter().all(u8::is_ascii_digit)
}

impl Profile {
    /// Settings for `docker/bench.sh`, as shell assignments.
    pub fn to_env(&self) -> String {
        let screen = &self.displays[0];
        [
            ("HUL_PROFILE", self.id.clone()),
            ("HUL_SIZE", format!("{}x{}", screen.width, screen.height)),
            ("HUL_CPUS", self.runtime.cpus.to_string()),
            ("HUL_LAUNCHER", self.runtime.launcher.clone()),
            ("HUL_DRIVERS", self.graphics.driver_names.join(" ")),
            ("HUL_WRITABLE", self.runtime.writable.join(" ")),
        ]
        .map(|(name, value)| format!("{name}='{value}'\n"))
        .concat()
    }

    pub fn matches(&self, train: &Train) -> bool {
        let [first, last] = self.train.versions;
        train.prefix == self.train.prefix
            && train.suffix == self.train.suffix
            && train.version.is_none_or(|v| (first..=last).contains(&v))
    }
}

impl fmt::Display for Status {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Untested => "untested",
            Self::Boots => "boots",
            Self::Usable => "usable",
        })
    }
}

const BUILT_IN: &[&str] =
    &[include_str!("../../../profiles/vw-moi3-10.toml"), include_str!("../../../profiles/vw-moi3-8.toml")];

pub fn parse(text: &str) -> Result<Profile, toml::de::Error> {
    toml::from_str(text)
}

/// The profiles shipped with the lab.
pub fn built_in() -> Vec<Profile> {
    BUILT_IN.iter().map(|t| parse(t).expect("checked by a test")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_in_profiles_are_valid_and_unique() {
        let profiles = built_in();
        for (i, p) in profiles.iter().enumerate() {
            assert!(profiles[i + 1..].iter().all(|q| q.id != p.id), "duplicate id {}", p.id);
            assert!(!p.displays.is_empty() && !p.graphics.driver_names.is_empty(), "{}", p.id);
            assert!(p.train.versions[0] <= p.train.versions[1], "{}", p.id);
            // Two quotes per line: no value may end its own quoting.
            assert!(p.to_env().lines().all(|l| l.matches('\'').count() == 2), "{}", p.id);
        }
    }

    #[test]
    fn trains_are_read_from_package_names() {
        let t = Train::parse("MOI3_EU_VW_R9850L_MU1985_3G8919360BR - Golf Mk8 .zip").unwrap();
        assert_eq!(
            (t.full, t.prefix, t.suffix, t.version),
            ("MOI3_EU_VW_R9850L", "MOI3_EU_VW", "L", Some(1985))
        );
        let bare = Train::parse("MOI3_EU_VWMQB_P33000P").unwrap();
        assert_eq!((bare.prefix, bare.suffix, bare.version), ("MOI3_EU_VWMQB", "P", None));
        assert_eq!(Train::parse("holiday-photos.zip"), None);
        assert_eq!(Train::parse(""), None);
    }

    #[test]
    fn the_version_picks_between_units_that_share_a_train() {
        let find = |name: &str| {
            let t = Train::parse(name).unwrap();
            built_in().into_iter().filter(|p| p.matches(&t)).map(|p| p.id).collect::<Vec<_>>()
        };
        assert_eq!(find("MOI3_EU_VW_R9850L_MU1985"), ["vw-moi3-10"]);
        assert_eq!(find("MOI3_EU_VW_R8830L_MU0883"), ["vw-moi3-8"]);
        assert_eq!(find("MOI3_EU_VW_R9850L").len(), 2, "ambiguous without a version");
        assert!(find("MOI3_EU_VW_P3300P").is_empty(), "same car, other vendor");
    }
}
