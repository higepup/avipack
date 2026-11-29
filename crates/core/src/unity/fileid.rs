//! Local file ids Unity gives objects it makes itself (doc/unity_formats.md, file ids), found with the reference
//! avatar of task 036 (Unity 2022.3.22):
//!
//! - objects inside a model imported with `fileIdsGeneration: 1`: [`model_file_id`], xxHash64 of
//!   `"Type:<class>-><name><n>"`; the model's root object is named [`MODEL_ROOT_NAME`]. With the default
//!   `fileIdsGeneration: 2` only Meshes follow it; GameObjects, Transforms and components get ids that could not
//!   be derived, which is why the app writes generation 1 with its own `internalIDToNameTable`
//! - a class inside a DLL (the VRChat SDK's components): [`dll_script_file_id`], from MD4 of
//!   `"s\0\0\0" + namespace + class name`
//! - an object of a prefab instance inside a prefab (its `stripped` stand-in): [`prefab_instance_object_id`]

/// Name Unity uses for the root object of a model in [`model_file_id`] (the FBX SDK's root node), whatever the
/// root GameObject is called.
pub const MODEL_ROOT_NAME: &str = "//RootNode";

/// File id of an object inside a model imported with `fileIdsGeneration: 1` (and of a Mesh with generation 2):
/// xxHash64 (seed 0) of `"Type:<class>-><name><index>"`, as a signed 64-bit id. `class` is Unity's class name
/// (`GameObject`, `Transform`, `SkinnedMeshRenderer`, `MeshRenderer`, `MeshFilter`, `Mesh`, `Animator`); `name` the
/// object's name ([`MODEL_ROOT_NAME`] for the root object and its components); `index` counts earlier objects
/// of the same class and name (0 for a unique name). The Avatar is the fixed `9000000` (`meta::MODEL_AVATAR_FILE_ID`).
pub fn model_file_id(class: &str, name: &str, index: u32) -> i64 {
    xxh64(format!("Type:{class}->{name}{index}").as_bytes(), 0) as i64
}

/// `m_Script` file id of a MonoBehaviour class inside a DLL: the first four bytes of MD4 of
/// `"s\0\0\0" + namespace + name`, as a little-endian `i32`. Classes in a script file use `11500000` instead.
pub fn dll_script_file_id(namespace: &str, name: &str) -> i32 {
    let mut data = b"s\0\0\0".to_vec();
    data.extend_from_slice(namespace.as_bytes());
    data.extend_from_slice(name.as_bytes());
    let d = md4(&data);
    i32::from_le_bytes([d[0], d[1], d[2], d[3]])
}

/// File id of the stand-in (`stripped` object) of source object `source` of the prefab instance `instance` in the
/// same file: `(instance ^ source) & 0x7FFF_FFFF_FFFF_FFFF`. Overrides and removals in a variant of that prefab
/// target these ids.
pub fn prefab_instance_object_id(instance: i64, source: i64) -> i64 {
    (instance ^ source) & i64::MAX
}

const P1: u64 = 11_400_714_785_074_694_791;
const P2: u64 = 14_029_467_366_897_019_727;
const P3: u64 = 1_609_587_929_392_839_161;
const P4: u64 = 9_650_029_242_287_828_579;
const P5: u64 = 2_870_177_450_012_600_261;

fn read_u64(b: &[u8]) -> u64 {
    u64::from_le_bytes(b[..8].try_into().expect("8 bytes"))
}

fn read_u32(b: &[u8]) -> u32 {
    u32::from_le_bytes(b[..4].try_into().expect("4 bytes"))
}

fn round(acc: u64, v: u64) -> u64 {
    acc.wrapping_add(v.wrapping_mul(P2))
        .rotate_left(31)
        .wrapping_mul(P1)
}

fn merge(acc: u64, v: u64) -> u64 {
    (acc ^ round(0, v)).wrapping_mul(P1).wrapping_add(P4)
}

/// xxHash64.
pub(crate) fn xxh64(data: &[u8], seed: u64) -> u64 {
    let mut rest = data;
    let mut h = if data.len() >= 32 {
        let mut v = [
            seed.wrapping_add(P1).wrapping_add(P2),
            seed.wrapping_add(P2),
            seed,
            seed.wrapping_sub(P1),
        ];
        while rest.len() >= 32 {
            for (i, acc) in v.iter_mut().enumerate() {
                *acc = round(*acc, read_u64(&rest[i * 8..]));
            }
            rest = &rest[32..];
        }
        let mut h = v[0]
            .rotate_left(1)
            .wrapping_add(v[1].rotate_left(7))
            .wrapping_add(v[2].rotate_left(12))
            .wrapping_add(v[3].rotate_left(18));
        for x in v {
            h = merge(h, x);
        }
        h
    } else {
        seed.wrapping_add(P5)
    };
    h = h.wrapping_add(data.len() as u64);
    while rest.len() >= 8 {
        h = (h ^ round(0, read_u64(rest)))
            .rotate_left(27)
            .wrapping_mul(P1)
            .wrapping_add(P4);
        rest = &rest[8..];
    }
    if rest.len() >= 4 {
        h = (h ^ u64::from(read_u32(rest)).wrapping_mul(P1))
            .rotate_left(23)
            .wrapping_mul(P2)
            .wrapping_add(P3);
        rest = &rest[4..];
    }
    for &b in rest {
        h = (h ^ u64::from(b).wrapping_mul(P5))
            .rotate_left(11)
            .wrapping_mul(P1);
    }
    h ^= h >> 33;
    h = h.wrapping_mul(P2);
    h ^= h >> 29;
    h = h.wrapping_mul(P3);
    h ^ (h >> 32)
}

/// MD4 (RFC 1320).
pub(crate) fn md4(data: &[u8]) -> [u8; 16] {
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&((data.len() as u64).wrapping_mul(8)).to_le_bytes());
    let (mut a, mut b, mut c, mut d) = (
        0x6745_2301u32,
        0xefcd_ab89u32,
        0x98ba_dcfeu32,
        0x1032_5476u32,
    );
    let f = |x: u32, y: u32, z: u32| (x & y) | (!x & z);
    let g = |x: u32, y: u32, z: u32| (x & y) | (x & z) | (y & z);
    let h = |x: u32, y: u32, z: u32| x ^ y ^ z;
    for block in msg.chunks(64) {
        let x: Vec<u32> = block.chunks(4).map(read_u32).collect();
        let (aa, bb, cc, dd) = (a, b, c, d);
        for i in [0, 4, 8, 12] {
            a = a.wrapping_add(f(b, c, d)).wrapping_add(x[i]).rotate_left(3);
            d = d
                .wrapping_add(f(a, b, c))
                .wrapping_add(x[i + 1])
                .rotate_left(7);
            c = c
                .wrapping_add(f(d, a, b))
                .wrapping_add(x[i + 2])
                .rotate_left(11);
            b = b
                .wrapping_add(f(c, d, a))
                .wrapping_add(x[i + 3])
                .rotate_left(19);
        }
        const K2: u32 = 0x5a82_7999;
        for i in [0, 1, 2, 3] {
            a = a
                .wrapping_add(g(b, c, d))
                .wrapping_add(x[i])
                .wrapping_add(K2)
                .rotate_left(3);
            d = d
                .wrapping_add(g(a, b, c))
                .wrapping_add(x[i + 4])
                .wrapping_add(K2)
                .rotate_left(5);
            c = c
                .wrapping_add(g(d, a, b))
                .wrapping_add(x[i + 8])
                .wrapping_add(K2)
                .rotate_left(9);
            b = b
                .wrapping_add(g(c, d, a))
                .wrapping_add(x[i + 12])
                .wrapping_add(K2)
                .rotate_left(13);
        }
        const K3: u32 = 0x6ed9_eba1;
        for i in [0, 2, 1, 3] {
            a = a
                .wrapping_add(h(b, c, d))
                .wrapping_add(x[i])
                .wrapping_add(K3)
                .rotate_left(3);
            d = d
                .wrapping_add(h(a, b, c))
                .wrapping_add(x[i + 8])
                .wrapping_add(K3)
                .rotate_left(9);
            c = c
                .wrapping_add(h(d, a, b))
                .wrapping_add(x[i + 4])
                .wrapping_add(K3)
                .rotate_left(11);
            b = b
                .wrapping_add(h(c, d, a))
                .wrapping_add(x[i + 12])
                .wrapping_add(K3)
                .rotate_left(15);
        }
        a = a.wrapping_add(aa);
        b = b.wrapping_add(bb);
        c = c.wrapping_add(cc);
        d = d.wrapping_add(dd);
    }
    let mut out = [0u8; 16];
    for (i, v) in [a, b, c, d].into_iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&v.to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(b: &[u8]) -> String {
        b.iter().map(|x| format!("{x:02x}")).collect()
    }

    #[test]
    fn hashes_match_their_reference_values() {
        // RFC 1320 test suite
        assert_eq!(hex(&md4(b"")), "31d6cfe0d16ae931b73c59d7e0c089c0");
        assert_eq!(hex(&md4(b"abc")), "a448017aaf21d8525fc10ae87aa6729d");
        assert_eq!(
            hex(&md4(
                b"12345678901234567890123456789012345678901234567890123456789012345678901234567890"
            )),
            "e33b4ddc9c38f2199c3e7b164fcc0536"
        );
        // xxHash64 reference values (seed 0)
        assert_eq!(xxh64(b"", 0), 0xef46_db37_51d8_e999);
        assert_eq!(xxh64(b"a", 0), 0xd24e_c4f1_a98c_6e5b);
        assert_eq!(
            xxh64(b"Nobody inspects the spammish repetition", 0),
            0xfbcea83c8a378bf1
        );
    }

    /// Ids Unity 2022.3.22 wrote for the reference avatar (tests/fixtures/unity2022-reference).
    #[test]
    fn unity_ids() {
        // generation 1, from NameTable/Gen1 (no name table)
        assert_eq!(
            model_file_id("GameObject", MODEL_ROOT_NAME, 0),
            -927_199_367_670_048_503
        );
        assert_eq!(
            model_file_id("Transform", MODEL_ROOT_NAME, 0),
            -4_216_859_302_048_453_862
        );
        assert_eq!(
            model_file_id("Animator", MODEL_ROOT_NAME, 0),
            -6_057_140_222_963_153_312
        );
        assert_eq!(
            model_file_id("GameObject", "Hips", 0),
            -3_491_872_099_148_682_982
        );
        // Meshes: the same in both generations
        assert_eq!(model_file_id("Mesh", "Body", 0), 2_959_467_708_922_500_008);
        assert_eq!(model_file_id("Mesh", "Hat", 0), 6_657_998_009_922_166_292);
        // VRChat SDK 3.10.6 components
        assert_eq!(
            dll_script_file_id("VRC.SDK3.Avatars.Components", "VRCAvatarDescriptor"),
            542_108_242
        );
        assert_eq!(
            dll_script_file_id("VRC.SDK3.Dynamics.PhysBone.Components", "VRCPhysBone"),
            1_661_641_543
        );
        assert_eq!(
            dll_script_file_id(
                "VRC.SDK3.Dynamics.PhysBone.Components",
                "VRCPhysBoneCollider"
            ),
            -1_631_200_402
        );
        // stand-in of the FBX's Hat GameObject in AvipackReference.prefab
        assert_eq!(
            prefab_instance_object_id(5_210_268_895_844_263_465, 8_699_652_204_047_898_494),
            3_527_946_208_941_732_183
        );
        // stand-in of the FBX's Glasses GameObject (a negative id)
        assert_eq!(
            prefab_instance_object_id(5_210_268_895_844_263_465, -7_730_075_261_853_647_636),
            6_699_058_772_683_119_301
        );
    }
}
