//! Unity's text YAML (force-text serialization): a `%YAML 1.1` / `%TAG !u!` header, then one document per object,
//! started by `--- !u!<class id> &<file id>` (plus ` stripped` for an object that comes from a prefab instance).
//! The `stripped` marker is not valid YAML, so the file is split into documents here and each body is parsed on
//! its own.

use std::collections::HashMap;

use yaml_rust2::{Yaml, YamlLoader};

/// One object of a Unity YAML file.
#[derive(Debug, Clone)]
pub(crate) struct Doc {
    /// Unity class id (1 GameObject, 4 Transform, 114 MonoBehaviour, 1001 PrefabInstance, ...).
    pub class_id: u32,
    /// The object's local file id.
    pub file_id: i64,
    /// Only a stand-in for an object of a prefab instance (`m_CorrespondingSourceObject`, `m_PrefabInstance`).
    pub stripped: bool,
    /// The object's fields (the value under the type name, e.g. `MonoBehaviour:`).
    pub body: Yaml,
}

/// A parsed Unity YAML file.
#[derive(Debug, Clone, Default)]
pub(crate) struct UnityFile {
    pub docs: Vec<Doc>,
    by_id: HashMap<i64, usize>,
}

/// The file is not Unity text YAML (binary serialization, or broken).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NotYaml(pub String);

impl UnityFile {
    pub fn parse(text: &str) -> Result<Self, NotYaml> {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        if !text.starts_with("%YAML") {
            return Err(NotYaml("not a Unity text YAML file".into()));
        }
        let mut file = UnityFile::default();
        let mut header: Option<(u32, i64, bool)> = None;
        let mut body = String::new();
        for line in text.lines() {
            if let Some(rest) = line.strip_prefix("--- ") {
                if let Some(h) = header.take() {
                    file.push(h, &body)?;
                }
                header = Some(
                    parse_header(rest)
                        .ok_or_else(|| NotYaml(format!("bad document header: {line}")))?,
                );
                body.clear();
            } else if header.is_some() {
                body.push_str(line);
                body.push('\n');
            }
        }
        if let Some(h) = header {
            file.push(h, &body)?;
        }
        Ok(file)
    }

    fn push(
        &mut self,
        (class_id, file_id, stripped): (u32, i64, bool),
        body: &str,
    ) -> Result<(), NotYaml> {
        let docs = YamlLoader::load_from_str(body)
            .map_err(|e| NotYaml(format!("document &{file_id}: {e}")))?;
        // `Type:\n  field: ...` -> the value of the single key.
        let body = match docs.into_iter().next() {
            Some(Yaml::Hash(h)) => h.into_iter().next().map(|(_, v)| v).unwrap_or(Yaml::Null),
            _ => Yaml::Null,
        };
        self.by_id.insert(file_id, self.docs.len());
        self.docs.push(Doc {
            class_id,
            file_id,
            stripped,
            body,
        });
        Ok(())
    }

    pub fn get(&self, file_id: i64) -> Option<&Doc> {
        self.by_id.get(&file_id).map(|&i| &self.docs[i])
    }
}

/// `!u!114 &123456 stripped` -> (114, 123456, true).
fn parse_header(rest: &str) -> Option<(u32, i64, bool)> {
    let mut parts = rest.split_whitespace();
    let class_id = parts.next()?.strip_prefix("!u!")?.parse().ok()?;
    let file_id = parts.next()?.strip_prefix('&')?.parse().ok()?;
    let stripped = parts.any(|p| p == "stripped");
    Some((class_id, file_id, stripped))
}

/// A reference to an object: `{fileID: 123, guid: abc..., type: 3}`; no guid for an object in the same file.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct ObjRef {
    pub file_id: i64,
    pub guid: Option<String>,
}

impl ObjRef {
    pub fn from_yaml(y: &Yaml) -> Option<Self> {
        let file_id = y["fileID"].as_i64()?;
        let guid = text(&y["guid"]).filter(|g| !g.is_empty());
        Some(Self { file_id, guid })
    }

    /// `{fileID: 0}`: no object.
    pub fn is_none(&self) -> bool {
        self.file_id == 0 && self.guid.is_none()
    }
}

/// A scalar as text, whatever YAML made of it. Floats keep their source text, so a GUID of only digits survives.
pub(crate) fn text(y: &Yaml) -> Option<String> {
    match y {
        Yaml::String(s) | Yaml::Real(s) => Some(s.clone()),
        Yaml::Integer(i) => Some(i.to_string()),
        Yaml::Boolean(b) => Some(b.to_string()),
        Yaml::Null => Some(String::new()),
        _ => None,
    }
}

/// A number field (Unity writes bools as 0 / 1).
pub(crate) fn num(y: &Yaml) -> Option<f64> {
    match y {
        Yaml::Integer(i) => Some(*i as f64),
        Yaml::Real(_) => y.as_f64(),
        Yaml::Boolean(b) => Some(if *b { 1.0 } else { 0.0 }),
        Yaml::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

/// A list of object references (`- {fileID: 1}` or `- component: {fileID: 1}` items).
pub(crate) fn refs(y: &Yaml) -> Vec<ObjRef> {
    let Some(items) = y.as_vec() else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|i| ObjRef::from_yaml(i).or_else(|| ObjRef::from_yaml(&i["component"])))
        .collect()
}

/// Whether a mapping has every one of `keys`.
pub(crate) fn has_keys(y: &Yaml, keys: &[&str]) -> bool {
    y.as_hash().is_some_and(|h| {
        keys.iter()
            .all(|k| h.contains_key(&Yaml::String((*k).into())))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const PREFAB: &str = "%YAML 1.1\n%TAG !u! tag:unity3d.com,2011:\n--- !u!1 &100\nGameObject:\n  m_Name: Hair.001\n  m_Component:\n  - component: {fileID: 101}\n--- !u!4 &101\nTransform:\n  m_GameObject: {fileID: 100}\n  m_Father: {fileID: 0}\n--- !u!4 &-202 stripped\nTransform:\n  m_CorrespondingSourceObject: {fileID: 400000, guid: 12345678901234567890123456789012, type: 3}\n  m_PrefabInstance: {fileID: 300}\n";

    #[test]
    fn splits_documents_and_reads_stripped() {
        let f = UnityFile::parse(PREFAB).unwrap();
        assert_eq!(f.docs.len(), 3);
        assert_eq!(
            text(&f.get(100).unwrap().body["m_Name"]).unwrap(),
            "Hair.001"
        );
        assert_eq!(
            refs(&f.get(100).unwrap().body["m_Component"]),
            vec![ObjRef {
                file_id: 101,
                guid: None
            }]
        );
        let s = f.get(-202).unwrap();
        assert!(s.stripped);
        assert_eq!(s.class_id, 4);
        let src = ObjRef::from_yaml(&s.body["m_CorrespondingSourceObject"]).unwrap();
        assert_eq!(
            src.guid.as_deref(),
            Some("12345678901234567890123456789012")
        );
    }

    #[test]
    fn refuses_binary_files() {
        assert!(UnityFile::parse("\0\0\0binary").is_err());
    }
}
