//! Materials and textures of a package (task 023; doc/mapping.md, materials): one material component per
//! material of the model, of the shader the config picks (`resonite.materialShaders`, else `resonite.shader`),
//! with the texture files of the repacking step ([`crate::textures::repack`]) as `StaticTexture2D`s.
//!
//! Every member is written in the reference package's order with its default unless set below (the writer test
//! compares the keys with the reference).

use std::collections::BTreeMap;

use super::bson::Value;
use super::record::SlotId;
use super::{ColorProfile, Materials, PackageBuilder, TextureOptions, codes, color, warning};
use crate::config::{AvatarConfig, Platform};
use crate::derived::{DerivedData, RenderMethod, Severity, Subject, Warning};
use crate::textures::repack::{Layout, Repack, Shader, Slot};
use crate::textures::size;

/// How a material blends (doc/mapping.md, materials).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Blend {
    Opaque,
    Cutout,
    Transparent,
}

/// The base colour file's alpha.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Alpha {
    /// No alpha channel (or it is never used).
    None,
    /// Mostly fully opaque or fully clear: holes, edges.
    Binary,
    /// At least [`PARTIAL_SHARE`] of the pixels are see-through in between (glass, soft fades).
    Partial,
}

/// Share of pixels with an alpha between 0.1 and 0.9 from which a base colour counts as [`Alpha::Partial`].
pub const PARTIAL_SHARE: f32 = 0.1;

impl Alpha {
    /// Reads the alpha of a PNG; a file that can't be read counts as [`Alpha::Binary`].
    pub fn of_file(path: &std::path::Path) -> Self {
        let Ok(img) = image::open(path) else {
            return Alpha::Binary;
        };
        if !img.color().has_alpha() {
            return Alpha::None;
        }
        let img = img.into_rgba8();
        let total = img.pixels().len().max(1);
        let partial = img.pixels().filter(|p| (26..=229).contains(&p[3])).count();
        if partial as f32 / total as f32 >= PARTIAL_SHARE {
            Alpha::Partial
        } else {
            Alpha::Binary
        }
    }
}

impl Blend {
    /// The rule: no alpha in the base colour file is opaque. With alpha, the Unity project's Poiyomi material
    /// decides when there is one (`_Mode` 0 opaque, 1 cutout and 9 trans clipping cutout, the rest transparent);
    /// else transparent only for Blender's blended render methods with an alpha that is really in between
    /// ([`Alpha::Partial`]), cutout for everything else. Blender's default render method is blended, so it
    /// alone says little; alpha blending hides depth and shows back faces through front ones.
    pub fn of(render_method: RenderMethod, alpha: Alpha, unity_mode: Option<f32>) -> Self {
        if alpha == Alpha::None {
            return Blend::Opaque;
        }
        if let Some(mode) = unity_mode {
            return match mode.round() as i32 {
                0 => Blend::Opaque,
                1 | 9 => Blend::Cutout,
                _ => Blend::Transparent,
            };
        }
        match (render_method, alpha) {
            (RenderMethod::Blended | RenderMethod::Blend, Alpha::Partial) => Blend::Transparent,
            _ => Blend::Cutout,
        }
    }
}

/// The real materials: [`Materials`] over the repacking result.
pub struct RepackMaterials<'a> {
    config: &'a AvatarConfig,
    derived: &'a DerivedData,
    repack: &'a Repack,
    /// Output file name -> `StaticTexture2D` ID (a file shared by several materials is one texture).
    textures: BTreeMap<String, Option<String>>,
    /// Xiexe's shadow ramp, made on first use.
    ramp: Option<String>,
    pub warnings: Vec<Warning>,
}

impl<'a> RepackMaterials<'a> {
    pub fn new(config: &'a AvatarConfig, derived: &'a DerivedData, repack: &'a Repack) -> Self {
        RepackMaterials {
            config,
            derived,
            repack,
            textures: BTreeMap::new(),
            ramp: None,
            warnings: Vec::new(),
        }
    }

    fn shader(&self, material: &str) -> Shader {
        if let Some(m) = self.repack.material(material, Platform::Resonite) {
            return m.shader;
        }
        Shader::resonite(
            self.config
                .resonite
                .material_shaders
                .get(material)
                .copied()
                .unwrap_or(self.config.resonite.shader),
        )
    }

    /// The texture of a repacked file (`None` when it can't be read: a warning, the slot stays empty).
    fn texture(&mut self, b: &mut PackageBuilder, material: &str, file: &str) -> Option<String> {
        if let Some(id) = self.textures.get(file) {
            return id.clone();
        }
        let id = match self.repack.file(file) {
            Some(f) => match std::fs::read(&f.path) {
                Ok(png) => {
                    let name = file.strip_suffix(".png").unwrap_or(file);
                    let output = &self.config.textures.output;
                    let format = size::resonite_format(
                        size::quality(output, file),
                        output.crunch,
                        size::TextureUse::of(f.layout, f.alpha_used),
                    );
                    Some(b.texture_with(
                        name,
                        png,
                        &TextureOptions {
                            profile: if f.layout.srgb() {
                                ColorProfile::Srgb
                            } else {
                                ColorProfile::Linear
                            },
                            normal_map: f.layout == Layout::Normal,
                            clamp: false,
                            uncompressed: format.uncompressed,
                            preferred_format: format.preferred(),
                            crunch: format.crunched,
                        },
                    ))
                }
                Err(e) => {
                    self.warnings.push(warning(
                        Severity::Error,
                        codes::TEXTURE_UNREADABLE,
                        &[
                            ("material", material),
                            ("file", file),
                            ("detail", &e.to_string()),
                        ],
                        Some(Subject::Material {
                            name: material.to_owned(),
                        }),
                    ));
                    None
                }
            },
            None => None,
        };
        self.textures.insert(file.to_owned(), id.clone());
        id
    }

    /// Our own toon ramp for Xiexe (Resonite's default ramp lives outside the slot tree; this one is a texture
    /// slot like the others): dark half at 0.5, a short soft edge, then up to white.
    fn ramp(&mut self, b: &mut PackageBuilder) -> String {
        if let Some(r) = &self.ramp {
            return r.clone();
        }
        let id = b.texture_with(
            "ShadowRamp",
            shadow_ramp_png(),
            &TextureOptions {
                profile: ColorProfile::Srgb,
                normal_map: false,
                clamp: true,
                uncompressed: true,
                preferred_format: None,
                crunch: true,
            },
        );
        self.ramp = Some(id.clone());
        id
    }
}

/// The ramp: 256 x 16, gray.
pub fn shadow_ramp_png() -> Vec<u8> {
    let (w, h) = (256u32, 16u32);
    let row: Vec<u8> = (0..w)
        .map(|x| {
            let x = x as f32;
            let v = if x < 128.0 {
                128.0
            } else if x < 136.0 {
                let t = (x - 128.0) / 8.0;
                128.0 + 64.0 * t * t * (3.0 - 2.0 * t)
            } else {
                let t = (x - 136.0) / 119.0;
                192.0 + 63.0 * (1.0 - (1.0 - t).powi(2))
            };
            v.round().clamp(0.0, 255.0) as u8
        })
        .collect();
    let img = image::GrayImage::from_fn(w, h, |x, _| image::Luma([row[x as usize]]));
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png)
        .expect("PNG encoding in memory");
    out.into_inner()
}

impl Materials for RepackMaterials<'_> {
    fn material(&mut self, b: &mut PackageBuilder, slot: SlotId, name: Option<&str>) -> String {
        let Some(name) = name else {
            return super::PlaceholderMaterials.material(b, slot, None);
        };
        let shader = self.shader(name);
        let source = self
            .derived
            .model
            .as_ref()
            .and_then(|m| m.materials.iter().find(|m| m.name == name));
        let double_sided = source.is_some_and(|m| m.double_sided);
        let render_method = source.map_or(RenderMethod::Unknown, |m| m.render_method);
        let slots: BTreeMap<Slot, String> = self
            .repack
            .material(name, Platform::Resonite)
            .map(|m| m.slots.clone())
            .unwrap_or_default();
        let alpha = match slots
            .get(&Slot::BaseColor)
            .and_then(|f| self.repack.file(f))
        {
            Some(f) if f.alpha_used => Alpha::of_file(&f.path),
            _ => Alpha::None,
        };
        let unity_mode = crate::textures::assign::unity_material(self.derived, name)
            .filter(|m| m.poiyomi)
            .and_then(|m| m.floats.get("_Mode").copied());
        let blend = Blend::of(render_method, alpha, unity_mode);
        let mut tex: BTreeMap<Slot, String> = BTreeMap::new();
        for (s, file) in &slots {
            if let Some(id) = self.texture(b, name, file) {
                tex.insert(*s, id);
            }
        }
        let t = |s: Slot| tex.get(&s).map(String::as_str);
        let white = color([1.0, 1.0, 1.0, 1.0]);
        let emission = |default: Value| {
            if t(Slot::Emission).is_some() {
                color([1.0, 1.0, 1.0, 1.0])
            } else {
                default
            }
        };
        match shader {
            Shader::XiexeToon | Shader::Poiyomi => {
                let ramp = self.ramp(b);
                let outline = t(Slot::OutlineMask).is_some();
                let metal = t(Slot::Metallic).is_some();
                let mut c = b.tree.component(slot, "XiexeToonMaterial");
                c.value("HighPriorityIntegration", false)
                    .reference("MainTexture", t(Slot::BaseColor))
                    .value("Color", white.clone())
                    .value("UseVertexColors", false)
                    .value("VertexColorInterpolationSpace", "Linear")
                    .value(
                        "BlendMode",
                        match blend {
                            Blend::Opaque => "Opaque",
                            Blend::Cutout => "Cutout",
                            Blend::Transparent => "Alpha",
                        },
                    )
                    .value("ZWrite", "Auto")
                    .value("AlphaClip", 0.5f32)
                    .value("MainTextureScale", Value::floats(&[1.0, 1.0]))
                    .value("MainTextureOffset", Value::floats(&[0.0, 0.0]))
                    .value("Saturation", 1.0f32)
                    .reference("NormalMap", t(Slot::Normal))
                    .value("NormalMapScale", Value::floats(&[1.0, 1.0]))
                    .value("NormalMapOffset", Value::floats(&[0.0, 0.0]))
                    .value("NormalScale", 1.0f32)
                    // Xiexe multiplies the map by these: 1 lets the map through
                    .value("Metallic", if metal { 1.0f32 } else { 0.0 })
                    .value("Glossiness", if metal { 1.0f32 } else { 0.0 })
                    .value("Reflectivity", 1.0f32)
                    .reference("MetallicGlossMap", t(Slot::Metallic))
                    .value("MetallicGlossMapScale", Value::floats(&[1.0, 1.0]))
                    .value("MetallicGlossMapOffset", Value::floats(&[0.0, 0.0]))
                    .reference("EmissionMap", t(Slot::Emission))
                    .value("EmissionColor", emission(linear([0.0; 4])))
                    .value("EmissionMapScale", Value::floats(&[1.0, 1.0]))
                    .value("EmissionMapOffset", Value::floats(&[0.0, 0.0]))
                    .value("RimColor", white.clone())
                    .value("RimAlbedoTint", 0.0f32)
                    .value("RimAttenuationEffect", 1.0f32)
                    .value("RimIntensity", 0.0f32)
                    .value("RimRange", 0.7f32)
                    .value("RimThreshold", 0.1f32)
                    .value("RimSharpness", 0.1f32)
                    .value("SpecularIntensity", 0.0f32)
                    .value("SpecularArea", 0.5f32)
                    .reference("Matcap", None)
                    .value("MatcapTint", white.clone())
                    .reference("OcclusionMap", t(Slot::Occlusion))
                    .value("OcclusionMapScale", Value::floats(&[1.0, 1.0]))
                    .value("OcclusionMapOffset", Value::floats(&[0.0, 0.0]))
                    .value("OcclusionColor", color([0.0, 0.0, 0.0, 1.0]))
                    .value("Outline", if outline { "Lit" } else { "None" })
                    .value("OutlineWidth", if outline { 0.3f32 } else { 1.0 })
                    .value("OutlineColor", color([0.0, 0.0, 0.0, 1.0]))
                    .value("OutlineAlbedoTint", false)
                    .reference("OutlineMask", t(Slot::OutlineMask))
                    .reference("ShadowRamp", Some(&ramp))
                    .reference("ShadowRampMask", t(Slot::ShadowRampMask))
                    .value("ShadowRampMaskScale", Value::floats(&[1.0, 1.0]))
                    .value("ShadowRampMaskOffset", Value::floats(&[0.0, 0.0]))
                    .value("ShadowRim", white.clone())
                    .value("ShadowSharpness", 0.5f32)
                    .value("ShadowRimRange", 0.7f32)
                    .value("ShadowRimThreshold", 0.1f32)
                    .value("ShadowRimSharpness", 0.3f32)
                    .value("ShadowRimAlbedoTint", 0.0f32)
                    .reference("ThicknessMap", None)
                    .value("ThicknessMapScale", Value::floats(&[1.0, 1.0]))
                    .value("ThicknessMapOffset", Value::floats(&[0.0, 0.0]))
                    .value("SubsurfaceColor", color([0.0, 0.0, 0.0, 1.0]))
                    .value("SubsurfaceDistortion", 1.0f32)
                    .value("SubsurfacePower", 1.0f32)
                    .value("SubsurfaceScale", 1.0f32)
                    .value("OffsetFactor", 0.0f32)
                    .value("OffsetUnits", 0.0f32)
                    .value("Culling", if double_sided { "Off" } else { "Back" })
                    .value("ColorMask", "RGBA")
                    .value("AlbedoUV", 0)
                    .value("NormalUV", 0)
                    .value("MetallicUV", 0)
                    .value("ThicknessUV", 0)
                    .value("OcclusionUV", 0)
                    .value("EmissionUV", 0)
                    .value("RenderQueue", -1)
                    .non_persistent("__legacyCutout")
                    .non_persistent("_regular")
                    .non_persistent("_outline");
                c.finish().id
            }
            Shader::PbsMetallic | Shader::PbsSpecular if double_sided => {
                let specular = shader == Shader::PbsSpecular;
                let ty = if specular {
                    "PBS_DualSidedSpecular"
                } else {
                    "PBS_DualSidedMetallic"
                };
                let mut c = b.tree.component(slot, ty);
                c.value("HighPriorityIntegration", false)
                    .value("TextureScale", Value::floats(&[1.0, 1.0]))
                    .value("TextureOffset", Value::floats(&[0.0, 0.0]))
                    .value("AlbedoColor", white.clone())
                    .reference("AlbedoTexture", t(Slot::BaseColor))
                    .value("EmissiveColor", emission(color([0.0, 0.0, 0.0, 1.0])))
                    .reference("EmissiveMap", t(Slot::Emission))
                    .reference("NormalMap", t(Slot::Normal))
                    .value("NormalScale", 1.0f32)
                    .reference("OcclusionMap", t(Slot::Occlusion))
                    .value("Culling", "Off")
                    .value(
                        "AlphaHandling",
                        match blend {
                            Blend::Opaque => "Opaque",
                            Blend::Cutout => "AlphaClip",
                            Blend::Transparent => "AlphaBlend",
                        },
                    )
                    .value(
                        "AlphaClip",
                        if blend == Blend::Cutout { 0.5f32 } else { 0.0 },
                    )
                    .value("OffsetFactor", 0.0f32)
                    .value("OffsetUnits", 0.0f32)
                    .value("RenderQueue", -1);
                if specular {
                    c.value("SpecularColor", specular_color(t(Slot::Metallic).is_some()))
                        .reference("SpecularMap", t(Slot::Metallic));
                } else {
                    c.value("Metallic", 0.0f32)
                        .value("Smoothness", 0.25f32)
                        .reference("MetallicMap", t(Slot::Metallic));
                }
                c.non_persistent("_regular").non_persistent("_transparent");
                c.finish().id
            }
            Shader::PbsMetallic | Shader::PbsSpecular => {
                let specular = shader == Shader::PbsSpecular;
                let mut c = b.tree.component(
                    slot,
                    if specular {
                        "PBS_Specular"
                    } else {
                        "PBS_Metallic"
                    },
                );
                c.value("HighPriorityIntegration", false)
                    .non_persistent("_shader")
                    .value("TextureScale", Value::floats(&[1.0, 1.0]))
                    .value("TextureOffset", Value::floats(&[0.0, 0.0]))
                    .value("DetailTextureScale", Value::floats(&[1.0, 1.0]))
                    .value("DetailTextureOffset", Value::floats(&[0.0, 0.0]))
                    .value("AlbedoColor", white.clone())
                    .reference("AlbedoTexture", t(Slot::BaseColor))
                    .value("EmissiveColor", emission(color([0.0, 0.0, 0.0, 1.0])))
                    .reference("EmissiveMap", t(Slot::Emission))
                    .value("NormalScale", 1.0f32)
                    .reference("NormalMap", t(Slot::Normal))
                    .reference("HeightMap", None)
                    .value("HeightScale", 0.02f32)
                    .reference("OcclusionMap", t(Slot::Occlusion))
                    .reference("DetailAlbedoTexture", None)
                    .reference("DetailNormalMap", None)
                    .value("DetailNormalScale", 1.0f32)
                    .value(
                        "BlendMode",
                        match blend {
                            Blend::Opaque => "Opaque",
                            Blend::Cutout => "Cutout",
                            Blend::Transparent => "Alpha",
                        },
                    )
                    .value("AlphaCutoff", 0.5f32)
                    .value("OffsetFactor", 0.0f32)
                    .value("OffsetUnits", 0.0f32)
                    .value("RenderQueue", -1);
                if specular {
                    c.value("SpecularColor", specular_color(t(Slot::Metallic).is_some()))
                        .reference("SpecularMap", t(Slot::Metallic));
                } else {
                    c.value("Metallic", 0.0f32)
                        .value("Smoothness", 0.25f32)
                        .reference("MetallicMap", t(Slot::Metallic));
                }
                c.finish().id
            }
        }
    }
}

/// `colorX` in linear space.
fn linear(c: [f32; 4]) -> Value {
    let mut v: Vec<Value> = c.iter().map(|f| Value::float(*f)).collect();
    v.push(Value::str("Linear"));
    Value::Array(v)
}

/// PBS Specular's tint: white with a specular map (the map holds the colour, as in the reference), else Unity's
/// default specular colour (0.2 gray).
fn specular_color(map: bool) -> Value {
    if map {
        color([1.0, 1.0, 1.0, 1.0])
    } else {
        color([0.2, 0.2, 0.2, 1.0])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blend_rule() {
        let (blended, dithered) = (RenderMethod::Blended, RenderMethod::Dithered);
        assert_eq!(Blend::of(blended, Alpha::None, None), Blend::Opaque);
        // Blender's default (blended) with holes only: cutout; really see-through: transparent
        assert_eq!(Blend::of(blended, Alpha::Binary, None), Blend::Cutout);
        assert_eq!(Blend::of(blended, Alpha::Partial, None), Blend::Transparent);
        assert_eq!(Blend::of(dithered, Alpha::Partial, None), Blend::Cutout);
        // the Unity project's Poiyomi mode wins
        assert_eq!(Blend::of(blended, Alpha::Partial, Some(0.0)), Blend::Opaque);
        assert_eq!(Blend::of(blended, Alpha::Partial, Some(9.0)), Blend::Cutout);
        assert_eq!(
            Blend::of(dithered, Alpha::Binary, Some(3.0)),
            Blend::Transparent
        );
        assert_eq!(Blend::of(dithered, Alpha::None, Some(3.0)), Blend::Opaque);
    }

    #[test]
    fn alpha_of_file() {
        let dir = tempfile::tempdir().unwrap();
        let save = |name: &str, f: &dyn Fn(u32) -> u8| {
            let p = dir.path().join(name);
            image::RgbaImage::from_fn(10, 10, |x, y| image::Rgba([0, 0, 0, f(y * 10 + x)]))
                .save(&p)
                .unwrap();
            p
        };
        // 5 % in between: holes and edges
        let edges = save("edges.png", &|i| match i {
            0..=4 => 128,
            5..=30 => 0,
            _ => 255,
        });
        assert_eq!(Alpha::of_file(&edges), Alpha::Binary);
        let glass = save("glass.png", &|i| if i < 20 { 100 } else { 255 });
        assert_eq!(Alpha::of_file(&glass), Alpha::Partial);
        let rgb = dir.path().join("rgb.png");
        image::RgbImage::new(2, 2).save(&rgb).unwrap();
        assert_eq!(Alpha::of_file(&rgb), Alpha::None);
    }
}
