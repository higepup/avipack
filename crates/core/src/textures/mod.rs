//! Texture inputs (doc/generation.md, image gathering; doc/config.md, textures).
//!
//! - [`ingest`]: reads loose texture files and folders and works out what each file is (role from the file
//!   name, colour space, alpha use, single-colour detection, texture-set name guess)
//! - [`assign`]: roles of raw Painter channels, and which textures feed each material (with how they were
//!   matched and a confidence)
//! - [`repack`]: the textures each target shader reads (Poiyomi, XiexeToon, PBS), written to the project cache
//!
//! Input files are only read, never written.

pub mod assign;
pub mod ingest;
mod names;
mod pixels;
mod psd;
pub mod repack;
pub mod size;

pub use ingest::{Ingest, ingest};
pub use names::{NameInfo, parse_name};

#[cfg(test)]
mod tests;
