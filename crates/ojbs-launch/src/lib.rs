//! Rust launcher for Minecraft 1.8.9.
//!
//! The pieces, in launch order:
//! [`version`] parses the Mojang version manifest and resolves libraries (rules, natives
//! classifiers); [`download`] fetches and SHA-1-verifies artifacts; [`natives`] unpacks
//! native jars; [`assets`] keeps the asset index and object store complete; [`jre`] finds a
//! Java runtime; [`runtime`] downloads Mojang's `jre-legacy` when none is installed;
//! [`launch`] assembles the classpath, JVM flags and game arguments and spawns the process.

pub mod accounts_flow;
pub mod assets;
pub mod deeplink;
pub mod download;
pub mod game_ipc;
pub mod genesis;
#[cfg(windows)]
pub mod gui;
pub mod jre;
pub mod launch;
pub mod natives;
pub mod packaging;
pub mod profile;
pub mod refresh;
pub mod runtime;
pub mod sha1;
pub mod updater;
pub mod version;

use std::fmt;
use std::io;

/// Everything that can go wrong while preparing or starting the game.
#[derive(Debug)]
pub enum Error {
    Io(io::Error),
    Json { what: &'static str, detail: String },
    Http { url: String, detail: String },
    Verify(String),
    Missing(String),
    Zip(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io(e) => write!(f, "io: {e}"),
            Error::Json { what, detail } => write!(f, "json ({what}): {detail}"),
            Error::Http { url, detail } => write!(f, "http {url}: {detail}"),
            Error::Verify(m) => write!(f, "verify: {m}"),
            Error::Missing(m) => write!(f, "missing: {m}"),
            Error::Zip(m) => write!(f, "zip: {m}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Error::Io(e)
    }
}

pub type Result<T> = std::result::Result<T, Error>;
