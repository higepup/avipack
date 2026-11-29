//! The BSON subset Resonite's data trees use (doc/resonite_package.md, main asset): documents keep their key
//! order, numbers are `int32`, `int64` or doubles (every `float` is widened).

/// A BSON value.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Int32(i32),
    Int64(i64),
    Double(f64),
    String(String),
    Array(Vec<Value>),
    Document(Doc),
}

/// A document: keys in the order they are written.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Doc(pub Vec<(String, Value)>);

impl Doc {
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends a key (keys are not checked for duplicates).
    pub fn push(&mut self, key: impl Into<String>, value: impl Into<Value>) {
        self.0.push((key.into(), value.into()));
    }

    /// `push` for chaining.
    pub fn with(mut self, key: impl Into<String>, value: impl Into<Value>) -> Self {
        self.push(key, value);
        self
    }

    pub fn get(&self, key: &str) -> Option<&Value> {
        self.0.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(|(k, _)| k.as_str())
    }
}

impl Value {
    pub fn str(s: impl Into<String>) -> Self {
        Value::String(s.into())
    }

    /// A `float` field: widened to a double, as Resonite writes it.
    pub fn float(f: f32) -> Self {
        Value::Double(f64::from(f))
    }

    /// `float2` / `float3` / `float4` / `floatQ`.
    pub fn floats(v: &[f32]) -> Self {
        Value::Array(v.iter().map(|f| Value::float(*f)).collect())
    }

    /// A reference: the target's ID, or null.
    pub fn reference(id: Option<&str>) -> Self {
        id.map_or(Value::Null, Value::str)
    }
}

impl From<bool> for Value {
    fn from(v: bool) -> Self {
        Value::Bool(v)
    }
}
impl From<i32> for Value {
    fn from(v: i32) -> Self {
        Value::Int32(v)
    }
}
impl From<f32> for Value {
    fn from(v: f32) -> Self {
        Value::float(v)
    }
}
impl From<&str> for Value {
    fn from(v: &str) -> Self {
        Value::str(v)
    }
}
impl From<String> for Value {
    fn from(v: String) -> Self {
        Value::String(v)
    }
}
impl From<Doc> for Value {
    fn from(v: Doc) -> Self {
        Value::Document(v)
    }
}
impl From<Vec<Value>> for Value {
    fn from(v: Vec<Value>) -> Self {
        Value::Array(v)
    }
}

/// Encodes a top-level document.
pub fn encode(doc: &Doc) -> Vec<u8> {
    let mut out = Vec::with_capacity(1 << 16);
    write_doc(&mut out, doc.0.iter().map(|(k, v)| (k.as_str(), v)));
    out
}

fn write_doc<'a>(out: &mut Vec<u8>, fields: impl Iterator<Item = (&'a str, &'a Value)>) {
    let start = out.len();
    out.extend_from_slice(&[0; 4]);
    for (key, value) in fields {
        out.push(type_byte(value));
        out.extend_from_slice(key.as_bytes());
        out.push(0);
        write_value(out, value);
    }
    out.push(0);
    let len = (out.len() - start) as i32;
    out[start..start + 4].copy_from_slice(&len.to_le_bytes());
}

fn type_byte(v: &Value) -> u8 {
    match v {
        Value::Double(_) => 0x01,
        Value::String(_) => 0x02,
        Value::Document(_) => 0x03,
        Value::Array(_) => 0x04,
        Value::Bool(_) => 0x08,
        Value::Null => 0x0a,
        Value::Int32(_) => 0x10,
        Value::Int64(_) => 0x12,
    }
}

fn write_value(out: &mut Vec<u8>, v: &Value) {
    match v {
        Value::Null => {}
        Value::Bool(b) => out.push(u8::from(*b)),
        Value::Int32(i) => out.extend_from_slice(&i.to_le_bytes()),
        Value::Int64(i) => out.extend_from_slice(&i.to_le_bytes()),
        Value::Double(f) => out.extend_from_slice(&f.to_le_bytes()),
        Value::String(s) => {
            out.extend_from_slice(&((s.len() + 1) as i32).to_le_bytes());
            out.extend_from_slice(s.as_bytes());
            out.push(0);
        }
        Value::Document(d) => write_doc(out, d.0.iter().map(|(k, v)| (k.as_str(), v))),
        Value::Array(a) => {
            let keys: Vec<String> = (0..a.len()).map(|i| i.to_string()).collect();
            write_doc(out, keys.iter().map(String::as_str).zip(a.iter()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_the_bson_spec_example() {
        // {"hello": "world"} from bsonspec.org
        let doc = Doc::new().with("hello", "world");
        assert_eq!(
            encode(&doc),
            b"\x16\x00\x00\x00\x02hello\x00\x06\x00\x00\x00world\x00\x00"
        );
    }

    #[test]
    fn arrays_are_documents_with_index_keys() {
        let doc = Doc::new().with("a", Value::Array(vec![Value::Int32(7), Value::Null]));
        let bytes = encode(&doc);
        assert_eq!(&bytes[4..7], b"\x04a\x00");
        assert_eq!(&bytes[11..18], b"\x100\x00\x07\x00\x00\x00");
        assert_eq!(&bytes[18..21], b"\x0a1\x00");
    }
}
