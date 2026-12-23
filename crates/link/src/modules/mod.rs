//! One module per area of the comparison (doc/resonite_link.md, modules), each behind [`crate::compare::Module`]:
//! its own compare and, from task 126 on, its own sync. Modules never call each other; each owns its own fields.

pub mod colliders;
pub mod dynamic_bones;
pub mod meshes;
