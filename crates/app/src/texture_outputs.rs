//! The files the texture repacking writes, looked up for the views (task 156): which of them a material's map ends
//! up in on each platform, so its thumbnail shows what the engine gets ([`crate::thumbnails::Texture`]).

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use avipack_core::config::{AvatarConfig, Platform};
use avipack_core::derived::{DerivedData, TextureRole};
use avipack_core::textures::repack::{self, FileJob, Plan, Slot};

use crate::thumbnails::{Texture, Used};

/// The filled slots of a material on a platform: the file in each.
type Slots = (Platform, BTreeMap<Slot, String>);

/// A [`Plan`] with its files by name and by material.
#[derive(Default)]
pub struct Outputs {
    pub plan: Plan,
    files: HashMap<String, Arc<FileJob>>,
    slots: HashMap<String, Vec<Slots>>,
}

impl Outputs {
    pub fn new(plan: Plan) -> Self {
        let files = plan
            .files
            .iter()
            .map(|f| (f.file_name.clone(), Arc::new(f.clone())))
            .collect();
        let mut slots: HashMap<String, Vec<Slots>> = HashMap::new();
        for m in &plan.materials {
            slots
                .entry(m.material.clone())
                .or_default()
                .push((m.shader.platform(), m.slots.clone()));
        }
        Self { plan, files, slots }
    }

    /// The map `source` that `material` uses as `role`: the files it goes into on each platform, the file itself
    /// when it goes into none (the shader has no slot for it).
    pub fn map(&self, material: &str, role: TextureRole, source: &str) -> Texture {
        let slot = Slot::of_role(role);
        let on = |platform| {
            let (_, slots) = self
                .slots
                .get(material)?
                .iter()
                .find(|(p, _)| *p == platform)?;
            let job = self.files.get(slots.get(&slot?)?)?;
            (job.sources.get(&role).map(String::as_str) == Some(source)).then(|| job.clone())
        };
        Used::new(source, on(Platform::Unity), on(Platform::Resonite))
            .map_or_else(|| Texture::File(source.into()), Texture::Used)
    }

    /// The written file `name`, as `platforms` use it.
    pub fn file(&self, name: &str, platforms: &[Platform]) -> Option<Texture> {
        let job = self.files.get(name)?;
        let on = |p| platforms.contains(&p).then(|| job.clone());
        let source = job.sources.values().next()?;
        Used::new(source, on(Platform::Unity), on(Platform::Resonite)).map(Texture::Used)
    }
}

/// [`Outputs`] made again only when the derived data (its revision) or the config change.
#[derive(Default)]
pub struct OutputCache {
    made: Option<(u64, AvatarConfig, Arc<Outputs>)>,
}

impl OutputCache {
    pub fn get(
        &mut self,
        revision: u64,
        derived: &DerivedData,
        config: &AvatarConfig,
    ) -> Arc<Outputs> {
        if let Some((r, c, outputs)) = &self.made
            && *r == revision
            && c == config
        {
            return outputs.clone();
        }
        let outputs = Arc::new(Outputs::new(repack::plan(derived, config)));
        self.made = Some((revision, config.clone(), outputs.clone()));
        outputs
    }
}
