//! Meshes and materials (task 124; doc/resonite_link/compare_sync.md, modules): which meshes the avatar has, whether each is
//! active, its material slots and each material's shader.
//!
//! A mesh is a slot with a `SkinnedMeshRenderer` or `MeshRenderer`, matched by slot path. Per mesh: the slot's
//! `Active`, the renderer's `Enabled` and type, the number of material slots, and per slot the material (its
//! slot's name, so a material under the package's `Assets/Materials/<name>` lines up) and its shader (the
//! material component's type: `XiexeToonMaterial`, `PBS_Metallic`, …). A field driven in the world (a toggle
//! drives `Active`, a material swap or the avatar standard's material variable drives `Materials[1]`) is not
//! compared; the row lists it as driven. A driven material slot that shows the project's material (by name)
//! still has its shader compared: the avatar standard drives every material slot of a package avipack built.
//!
//! Owns: each mesh slot's `Active`, its renderer's `Enabled`, `Materials` and `Materials[i]`, and each used
//! material component itself (its type: the shader). Not: the material's values (materials) and texture slots
//! (textures), `BlendShapeWeights` (shape key values, toggles), `Bones`, the mesh asset (a new import). The mesh
//! asset is not compared: its URL is the package's `@packdb:///…` on one side and the imported item's on the
//! other.

use avipack_core::resonite::expected::{Key, KeyedComponent, KeyedSlot, KeyedTree, Typed, Val};

use crate::compare::{
    Context, FieldDiff, FieldName, Module, Row, RowKind, Shown, same_value, show,
};
use crate::live::{LiveAvatar, OUTSIDE, OutsideAsset, Target};
use crate::write::Ids;

/// The renderer types that make a slot a mesh.
const RENDERERS: &[&str] = &["SkinnedMeshRenderer", "MeshRenderer"];

/// The Fluent key of a row a material that could not be read leaves not comparable.
pub const NOTE_MATERIAL_UNREADABLE: &str = "link-meshes-material-unreadable";

pub struct Meshes;

/// A mesh slot's renderer.
fn renderer(slot: &KeyedSlot) -> Option<&KeyedComponent> {
    slot.components
        .iter()
        .find(|c| RENDERERS.contains(&c.key.short_type()))
}

/// The mesh slots of a tree: slots with a renderer, in tree order.
fn mesh_slots(tree: &KeyedTree) -> impl Iterator<Item = (&KeyedSlot, &KeyedComponent)> {
    tree.slots
        .iter()
        .filter_map(|s| renderer(s).map(|r| (s, r)))
}

/// What a material slot holds, as compared.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Material {
    /// The material's slot name (`None` for an asset read by id, whose slot is not known) and its shader.
    Some {
        name: Option<String>,
        shader: String,
    },
    /// An empty slot.
    None,
    /// A reference the read could not follow.
    Unknown,
}

/// The last part of a slot path, unescaped and without its `[n]`.
fn last_name(path: &str) -> String {
    let mut parts = vec![String::new()];
    let mut chars = path.chars();
    let mut numbered = false;
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                if let Some(n) = chars.next() {
                    parts.last_mut().unwrap().push(n);
                }
            }
            '/' => {
                parts.push(String::new());
                numbered = false;
            }
            '[' => numbered = true,
            _ if numbered => {}
            _ => parts.last_mut().unwrap().push(c),
        }
    }
    parts.pop().unwrap_or_default()
}

/// The material a material slot's value points at: in `tree` or one of the `outside` assets.
fn material(tree: &KeyedTree, outside: &[OutsideAsset], t: Option<&Typed>) -> Material {
    match t.map(|t| &t.value) {
        None | Some(Val::Null) => Material::None,
        Some(Val::Ref(k)) => {
            let Some(ck) = &k.component else {
                return Material::Unknown;
            };
            let shader = ck.short_type().to_owned();
            if k.slot.starts_with(OUTSIDE) {
                if !outside
                    .iter()
                    .any(|o| o.slot == k.slot && o.component.key == *ck)
                {
                    return Material::Unknown;
                }
                let path = &k.slot[OUTSIDE.len()..];
                let name = (!path.is_empty()).then(|| last_name(path));
                return Material::Some { name, shader };
            }
            match tree.slot(&k.slot) {
                Some(s) if s.components.iter().any(|c| c.key == *ck) => Material::Some {
                    name: Some(s.name.clone()),
                    shader,
                },
                _ => Material::Unknown,
            }
        }
        Some(_) => Material::Unknown,
    }
}

/// The number of material slots of a renderer.
fn slot_count(r: &KeyedComponent) -> usize {
    match r.member("Materials").map(|t| &t.value) {
        Some(Val::Count(n)) => *n,
        _ => 0,
    }
}

impl Meshes {
    fn compare_mesh(
        &self,
        world: &LiveAvatar,
        project: &KeyedTree,
        (ps, pr): (&KeyedSlot, &KeyedComponent),
        (ws, wr): (&KeyedSlot, &KeyedComponent),
    ) -> Row {
        let mut row = Row::new(RowKind::Same, &ps.name, &ps.path);
        let key = |component: Option<&KeyedComponent>, member: &str| Key {
            slot: ws.path.clone(),
            component: component.map(|c| c.key.clone()),
            member: member.to_owned(),
        };
        let project_key = |member: &str| Key {
            slot: ps.path.clone(),
            component: Some(pr.key.clone()),
            member: member.to_owned(),
        };
        let mut unknown = false;
        for (field, p, w, k, pk) in [
            (
                FieldName::new("link-field-active"),
                ps.field("Active"),
                ws.field("Active"),
                key(None, "Active"),
                Key {
                    slot: ps.path.clone(),
                    component: None,
                    member: "Active".into(),
                },
            ),
            (
                FieldName::new("link-field-enabled"),
                pr.member("Enabled"),
                wr.member("Enabled"),
                key(Some(wr), "Enabled"),
                project_key("Enabled"),
            ),
        ] {
            if world.is_driven(&k) {
                row.driven.push(field);
            } else if !matches!((p, w), (Some(a), Some(b)) if same_value(a, b)) {
                row.fields.push(FieldDiff {
                    field,
                    key: Some(pk),
                    project: show(p),
                    world: show(w),
                });
            }
        }
        if pr.key.short_type() != wr.key.short_type() {
            row.fields.push(FieldDiff {
                field: FieldName::new("link-field-renderer"),
                key: None,
                project: Shown::Text(pr.key.short_type().into()),
                world: Shown::Text(wr.key.short_type().into()),
            });
        }
        let (pn, wn) = (slot_count(pr), slot_count(wr));
        if world.is_driven(&key(Some(wr), "Materials")) {
            row.driven.push(FieldName::new("link-field-material-slots"));
        } else if pn != wn {
            row.fields.push(FieldDiff {
                field: FieldName::new("link-field-material-slots"),
                key: Some(project_key("Materials")),
                project: Shown::Text(pn.to_string()),
                world: Shown::Text(wn.to_string()),
            });
        }
        for i in 0..pn.min(wn) {
            let member = format!("Materials[{i}]");
            let driven = world.is_driven(&key(Some(wr), &member));
            if driven {
                row.driven.push(FieldName::nth("link-field-material", i));
            }
            let a = material(project, &[], pr.member(&member));
            let b = material(&world.tree, &world.outside, wr.member(&member));
            let shown = |m: &Material| match m {
                Material::Some { name, shader } => (
                    name.clone().map_or(Shown::Unknown, Shown::Text),
                    Shown::Text(shader.clone()),
                ),
                Material::None => (Shown::Empty, Shown::Empty),
                Material::Unknown => (Shown::Unknown, Shown::Unknown),
            };
            if a == Material::Unknown || b == Material::Unknown {
                // a driven slot is listed as driven; there is nothing more to say
                unknown |= !driven;
                continue;
            }
            let ((an, ash), (bn, bsh)) = (shown(&a), shown(&b));
            let names_known = an != Shown::Unknown && bn != Shown::Unknown;
            if driven && !(names_known && an == bn) {
                // which material shows is up to the driver (a toggle's swap); its shader only counts when it is
                // the project's material
                continue;
            }
            if !driven && names_known && an != bn {
                row.fields.push(FieldDiff {
                    field: FieldName::nth("link-field-material", i),
                    key: Some(project_key(&member)),
                    project: an,
                    world: bn,
                });
            }
            if ash != bsh {
                row.fields.push(FieldDiff {
                    field: FieldName::nth("link-field-shader", i),
                    key: Some(project_key(&member)),
                    project: ash,
                    world: bsh,
                });
            }
        }
        if !row.fields.is_empty() {
            row.kind = RowKind::Differs;
        } else if unknown {
            row.kind = RowKind::NotComparable;
            row.note = Some(NOTE_MATERIAL_UNREADABLE);
        }
        row
    }
}

impl Module for Meshes {
    fn id(&self) -> &'static str {
        "meshes"
    }

    fn owns(&self, key: &Key, tree: &KeyedTree) -> bool {
        let Some(slot) = tree.slot(&key.slot) else {
            return false;
        };
        match &key.component {
            // a mesh slot's Active
            None => key.member == "Active" && renderer(slot).is_some(),
            Some(ck) if RENDERERS.contains(&ck.short_type()) => {
                key.member == "Enabled"
                    || key.member == "Materials"
                    || key.member.starts_with("Materials[")
            }
            // a used material's component itself (its type: the shader), not its members
            Some(_) => {
                key.member.is_empty()
                    && mesh_slots(tree).any(|(_, r)| {
                        r.members.iter().any(|(m, t)| {
                            m.starts_with("Materials[")
                                && matches!(&t.value, Val::Ref(k) if k == key)
                        })
                    })
            }
        }
    }

    /// A mesh's slot, its renderer and the materials it uses (task 136), as the read has them.
    fn ids_for(&self, cx: &Context<'_>, row: usize) -> Vec<Target> {
        let rows = self.compare(cx);
        let Some(r) = rows.get(row).filter(|r| r.kind != RowKind::OnlyInProject) else {
            return Vec::new();
        };
        let Some(slot) = cx.world.tree.slot(&r.slot) else {
            return Vec::new();
        };
        let ids = Ids::of(cx.world);
        let mut out = Vec::new();
        let key = |component: Option<&KeyedComponent>| Key {
            slot: slot.path.clone(),
            component: component.map(|c| c.key.clone()),
            member: String::new(),
        };
        out.extend(ids.id(&key(None)).map(|i| Target::Slot(i.to_owned())));
        if let Some(rc) = renderer(slot) {
            out.extend(
                ids.id(&key(Some(rc)))
                    .map(|i| Target::Component(i.to_owned())),
            );
            for (m, t) in &rc.members {
                if m.starts_with("Materials[")
                    && let Val::Ref(k) = &t.value
                    && let Some(i) = ids.id(k)
                {
                    out.push(Target::Component(i.to_owned()));
                }
            }
        }
        out
    }

    /// A mesh's material names and renderer (task 135): they survive a renamed path.
    fn evidence(&self, slot: &KeyedSlot, _tree: &KeyedTree) -> Vec<String> {
        let Some(r) = renderer(slot) else {
            return Vec::new();
        };
        let mut out = vec![r.key.short_type().to_owned()];
        for (m, t) in &r.members {
            if m.starts_with("Materials[")
                && let Val::Ref(k) = &t.value
            {
                let path = k.slot.strip_prefix(OUTSIDE).unwrap_or(&k.slot);
                if !path.is_empty() {
                    out.push(format!("material:{}", last_name(path)));
                }
            }
        }
        out
    }

    fn compare(&self, cx: &Context<'_>) -> Vec<Row> {
        let world = &cx.world.tree;
        let mut rows = Vec::new();
        for (ps, pr) in mesh_slots(cx.project) {
            match world
                .slot(&ps.path)
                .and_then(|ws| renderer(ws).map(|wr| (ws, wr)))
            {
                Some(w) => {
                    let mut row = self.compare_mesh(cx.world, cx.project, (ps, pr), w);
                    row.score = cx.matching.score(&ps.path);
                    rows.push(row);
                }
                None => rows.push(Row::new(RowKind::OnlyInProject, &ps.name, &ps.path)),
            }
        }
        for (ws, _) in mesh_slots(world) {
            if cx.project.slot(&ws.path).and_then(renderer).is_none() {
                rows.push(Row::new(RowKind::OnlyInWorld, &ws.name, &ws.path));
            }
        }
        rows
    }
}

/// A mesh as the Meshes & variants page shows it (task 132; doc/resonite_link/compare_sync.md, the module API): read
/// only, the meshes module has no sync.
#[derive(Debug, Clone, PartialEq)]
pub struct InGameMesh {
    /// The mesh's name (its slot's name).
    pub name: String,
    pub kind: RowKind,
    /// Whether the world has the mesh.
    pub in_world: bool,
    /// Whether the project's package has it.
    pub in_project: bool,
    /// Whether it shows in the world: the slot active and its renderer enabled. `None` while the world lacks it.
    pub visible: Option<bool>,
    /// Something in the world drives whether it shows (a toggle drives `Active`).
    pub visible_driven: bool,
    /// What else differs: material slots, materials, shaders, the renderer's type (the row's other fields).
    pub details: Vec<FieldDiff>,
    /// How well the world's mesh matched (task 135); `None` unless both have it.
    pub score: Option<crate::compare::Score>,
    /// Its row in the module's rows.
    pub row: usize,
}

/// Every mesh of the comparison, by name, in the rows' order.
pub fn in_game(cx: &Context<'_>) -> Vec<InGameMesh> {
    let world = &cx.world.tree;
    Meshes
        .compare(cx)
        .into_iter()
        .enumerate()
        .map(|(i, row)| {
            let ws = world
                .slot(&row.slot)
                .and_then(|s| renderer(s).map(|r| (s, r)));
            let visible = ws.map(|(s, r)| {
                let on = |t: Option<&Typed>| !matches!(t.map(|t| &t.value), Some(Val::Bool(false)));
                on(s.field("Active")) && on(r.member("Enabled"))
            });
            let visible_driven = row
                .driven
                .iter()
                .any(|f| matches!(f.key, "link-field-active" | "link-field-enabled"));
            let details = row
                .fields
                .iter()
                .filter(|f| !matches!(f.field.key, "link-field-active" | "link-field-enabled"))
                .cloned()
                .collect();
            InGameMesh {
                name: row.subject.clone(),
                kind: row.kind,
                in_world: ws.is_some(),
                in_project: row.kind != RowKind::OnlyInWorld,
                visible,
                visible_driven,
                details,
                score: row.score,
                row: i,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests;
