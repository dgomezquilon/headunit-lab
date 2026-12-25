use std::io;

use serde_json::Value;

/// The fields of a package's `main.mnf` that the lab uses.
///
/// The format is not documented, so unknown fields are ignored and only the release is required.
#[derive(Debug, PartialEq, Eq)]
pub struct Manifest {
    pub release: String,
    pub version: Option<String>,
    pub variant: Option<String>,
}

impl Manifest {
    pub fn parse(json: &str) -> io::Result<Self> {
        let v: Value = serde_json::from_str(json.trim_start_matches('\u{feff}'))?;
        let text = |key: &str| match v.get(key)? {
            Value::String(s) => Some(s.clone()),
            Value::Number(n) => Some(n.to_string()),
            _ => None,
        };
        let release = text("Release")
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "manifest without a Release"))?;
        Ok(Self { release, version: text("MUVersion"), variant: text("Variant") })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_it_knows_and_ignores_the_rest() {
        let m =
            Manifest::parse(r#"{"Release":"MOI3_EU_VW_R0000L","MUVersion":"0000","Includes":[1]}"#).unwrap();
        assert_eq!(
            (m.release.as_str(), m.version.as_deref(), m.variant),
            ("MOI3_EU_VW_R0000L", Some("0000"), None)
        );
        assert!(Manifest::parse("{}").is_err());
    }
}
