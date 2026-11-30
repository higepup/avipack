//! The JSON the in-Resonite check (`test/resonite/check.mjs`, task 029) compares a loaded item against; written
//! by the `resonite_package_dump` example and checked by `tests/resonite_check.rs`.

use serde_json::json;

type Error = Box<dyn std::error::Error>;

pub fn dump(package: &std::path::Path) -> Result<String, Error> {
    let pkg = super::read_package(package);
    let main = pkg
        .assets
        .get(&pkg.main_hash)
        .ok_or("main asset missing from the package")?;
    let (_, _, tree) = super::decode_data_tree(main);

    let mut meshes = serde_json::Map::new();
    for (hash, data) in &pkg.assets {
        if !data.starts_with(b"\x05MeshX") {
            continue;
        }
        let m = super::decode_meshx(data);
        meshes.insert(
            hash.clone(),
            json!({
                "vertices": m.positions.len(),
                "submeshes": m.submeshes.len(),
                "bones": m.bones.iter().map(|(n, _)| n).collect::<Vec<_>>(),
                "blendshapes": m.blendshapes.iter().map(|b| &b.name).collect::<Vec<_>>(),
            }),
        );
    }
    let types = tree.at("Types").to_json();
    let version = tree.get("VersionNumber").map(|v| v.to_json());
    Ok(format!(
        "{{\n\"package\": {},\n\"name\": {},\n\"versionNumber\": {},\n\"types\": {},\n\"meshes\": {},\n\"tree\": {}}}\n",
        serde_json::to_string(&package.display().to_string())?,
        serde_json::to_string(&pkg.record["name"])?,
        version.as_deref().map_or("null", str::trim),
        types.trim(),
        serde_json::to_string_pretty(&meshes)?,
        tree.at("Object").to_json().trim(),
    ))
}
