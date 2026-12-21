//! Decompilation front end for JVM artifacts (jar/zip + class files).
//!
//! Pipeline: [`zip`] walks the archive, [`classfile`] parses the constant pool, members
//! and attributes, [`bytecode`] decodes every instruction, [`emit`] renders the parsed
//! model as Rust source or JSON. [`mappings`] reads Lunar `.kin` rename tables and
//! converts them between the usual mapping formats; [`remap`] applies one to a jar or
//! directory and writes the renamed artifact back. Nothing here executes Java and
//! nothing needs a JDK.
//!
//! Coverage: the whole class-file format through Java 21 (constant pool tags 1-20,
//! `Code`, `BootstrapMethods`, nested and switch bytecodes), including obfuscated
//! member names — they are preserved byte for byte, which is what makes Lunar's
//! renamed packages readable at all.

pub mod bytecode;
pub mod calls;
pub mod class_graph;
pub mod classfile;
pub mod emit;
pub mod emit_classfile;
pub mod graph_cli;
pub mod index;
pub mod jardiff;
pub mod json;
pub mod mappings;
pub mod remap;
pub mod roles;
pub mod search;
pub mod slap;
pub mod srcmap;
pub mod verify;
pub mod vineflower;
pub mod zip;

use std::io;

/// Everything that can go wrong while reading an artifact.
#[derive(Debug)]
pub enum Error {
    Io(io::Error),
    Zip(String),
    Class { class: String, message: String },
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Io(e) => write!(f, "{e}"),
            Error::Zip(m) => write!(f, "zip: {m}"),
            Error::Class { class, message } => {
                if class.is_empty() {
                    // Class-file parse errors already carry "class file offset N: ...".
                    write!(f, "{message}")
                } else {
                    write!(f, "{class}: {message}")
                }
            }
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
