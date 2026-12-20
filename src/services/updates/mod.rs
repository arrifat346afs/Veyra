//! GitHub release discovery and pacman package updates.
mod discovery;
mod install;
mod package;
pub use discovery::{Check, Release, check};
pub use install::{InstallResult, install};
pub use package::download;

const RELEASES: &str = "https://github.com/arrifat346afs/Veyra/releases/download";
