//! One module per area of the comparison (doc/resonite_link.md, modules), each behind [`crate::compare::Module`]:
//! compare now, sync from task 126 on. Modules never call each other; each owns its own fields.

pub mod meshes;
