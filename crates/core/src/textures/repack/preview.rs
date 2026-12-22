//! One planned file rendered in memory, for the UI's texture previews (task 156): the pixels [`super::run`] would
//! write, by the same code (`pixels.rs`), optionally smaller. GPU compression is not simulated.

use std::sync::{Arc, Mutex, OnceLock};
use std::time::SystemTime;

use super::FileJob;
use super::pixels::{self, Source};
use crate::textures::ingest::Thumbnail;

/// Decoded sources held at most, in bytes (a 4096 x 4096 RGBA image is 64 MB).
const HELD_BYTES: usize = 256 * 1024 * 1024;

/// File size and modification time.
type Stamp = Option<(u64, SystemTime)>;

fn stamp(path: &str) -> Stamp {
    let m = std::fs::metadata(path).ok()?;
    Some((m.len(), m.modified().ok()?))
}

type Decoded = Arc<OnceLock<Result<Arc<Source>, String>>>;

struct Held {
    path: String,
    stamp: Stamp,
    source: Decoded,
}

/// Sources decoded for [`preview`], shared between threads: several files made from one source, or several sizes of
/// one file, decode it once. The least recently used go first over a memory limit; [`Self::clear`] lets go of all.
#[derive(Default)]
pub struct SourceCache {
    held: Mutex<Vec<Held>>,
}

impl SourceCache {
    fn get(&self, path: &str) -> Result<Arc<Source>, String> {
        let stamp = stamp(path);
        let source = {
            let mut held = self.held.lock().expect("source cache lock");
            let entry = match held.iter().position(|h| h.path == path) {
                Some(i) if held[i].stamp == stamp => held.remove(i),
                found => {
                    if let Some(i) = found {
                        held.remove(i);
                    }
                    Held {
                        path: path.to_owned(),
                        stamp,
                        source: Decoded::default(),
                    }
                }
            };
            let source = entry.source.clone();
            held.push(entry);
            source
        };
        // Outside the lock: only a thread that needs this very source waits for it.
        let result = source
            .get_or_init(|| pixels::load(path).map(Arc::new))
            .clone();
        self.trim();
        result
    }

    fn trim(&self) {
        let mut held = self.held.lock().expect("source cache lock");
        let bytes = |h: &Held| match h.source.get() {
            Some(Ok(s)) => s.bytes(),
            _ => 0,
        };
        let mut total: usize = held.iter().map(bytes).sum();
        while total > HELD_BYTES && held.len() > 1 {
            total -= bytes(&held.remove(0));
        }
    }

    /// Lets go of every decoded source.
    pub fn clear(&self) {
        self.held.lock().expect("source cache lock").clear();
    }

    /// Number of sources held.
    pub fn len(&self) -> usize {
        self.held.lock().expect("source cache lock").len()
    }

    /// Whether no source is held.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// The file `job` as [`super::run`] would write it, at most `max_edge` pixels on its longer side, in 8 bits. At the
/// written size (or a larger `max_edge`) the pixels are the written ones; smaller, the sources are scaled straight
/// to the preview's size and packed there. [`Thumbnail::source`] is the written size, [`Thumbnail::alpha`] whether
/// the written file has an alpha channel. An error (English technical text) when no source could be read: the file
/// would not be written. Nothing is written to disk.
pub fn preview(job: &FileJob, max_edge: u32, sources: &SourceCache) -> Result<Thumbnail, String> {
    let mut errors = Vec::new();
    let mut read = std::collections::BTreeMap::new();
    for (role, path) in &job.sources {
        match sources.get(path) {
            Ok(s) => {
                read.insert(*role, s);
            }
            Err(e) => errors.push(format!("{}: {e}", super::file_name_of(path))),
        }
    }
    let Some(written) = pixels::written_size(job, &read) else {
        return Err(errors.join("; "));
    };
    let size = crate::textures::size::fit(written.0, written.1, max_edge.max(1));
    let image = pixels::compose(job.layout, &read, written, size);
    Ok(Thumbnail {
        alpha: image.color().has_alpha(),
        image: image.into_rgba8(),
        source: [written.0, written.1],
    })
}
