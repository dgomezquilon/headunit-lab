//! Reads firmware packages that the user already has. Nothing here writes to a package.

mod checksum;
mod manifest;
mod ota;
mod package;

pub use checksum::{Mismatch, sha256, verify};
pub use manifest::Manifest;
pub use ota::{BLOCK, TransferList};
pub use package::{Entry, Package};
