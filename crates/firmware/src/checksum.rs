use std::fmt;
use std::io::{self, Read};

use sha2::{Digest, Sha256};

/// SHA-256 of a stream, as lowercase hex.
pub fn sha256(mut input: impl Read) -> io::Result<String> {
    let mut hash = Sha256::new();
    let mut buf = vec![0; 1 << 20];
    loop {
        match input.read(&mut buf)? {
            0 => break,
            n => hash.update(&buf[..n]),
        }
    }
    Ok(hash.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

#[derive(Debug, PartialEq, Eq)]
pub struct Mismatch {
    pub expected: String,
    pub actual: String,
}

impl fmt::Display for Mismatch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "SHA-256 is {}, expected {}", self.actual, self.expected)
    }
}

/// Compares a stream with a published hash. This finds broken downloads; it says nothing about
/// who made the file.
pub fn verify(input: impl Read, expected: &str) -> io::Result<Result<(), Mismatch>> {
    let expected = expected.trim().to_ascii_lowercase();
    let actual = sha256(input)?;
    Ok(if actual == expected { Ok(()) } else { Err(Mismatch { expected, actual }) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_hash_in_any_case() {
        let abc = "BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD\n";
        assert_eq!(verify(&b"abc"[..], abc).unwrap(), Ok(()));
        assert!(verify(&b"abd"[..], abc).unwrap().is_err());
    }
}
