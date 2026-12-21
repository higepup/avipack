//! ResoniteLink messages: JSON objects over the WebSocket, each tagged with `$type`.
//!
//! A request carries a `messageId`; its answer carries the same text as `sourceMessageId`, plus `success` and
//! `errorInfo` (a string on failure, `null` on success). A failed answer keeps the request's own response type.
//! Typed here: `requestSessionData` (task 121), `getSlot`, `getComponent` (tasks 122, 123) and the two definition
//! requests the read uses to tell driven fields apart (`getComponentDefinition`, `getSyncObjectDefinition`). A
//! response keeps the rest of its fields as JSON for the layers above; [`Slot`] and [`Component`] read its `data`.

use serde::{Deserialize, Deserializer};
use serde_json::{Map, Value};

/// The world root's fixed slot id.
pub const ROOT: &str = "Root";

/// The ResoniteLink version this code was written and checked against. Another version still connects; the
/// app shows a note that something may not work.
pub const CHECKED_LINK_VERSION: &str = "0.13.1.0";

/// A request to Resonite.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Request {
    /// The Resonite and ResoniteLink versions and the session's unique id; answered with `sessionData`.
    RequestSessionData,
    /// A slot; answered with `slotData`. `depth` 0: the slot and its children as references, -1: everything
    /// below it. Without component data each component comes as its id and type only.
    GetSlot {
        slot_id: String,
        depth: i32,
        include_component_data: bool,
    },
    /// One component by id, with its data; answered with `componentData`.
    GetComponent { component_id: String },
    /// The members of a component type (its closed full name, as component data writes it), base classes
    /// included; answered with `componentDefinitionData`.
    GetComponentDefinition { component_type: String },
    /// The members of a sync object type (`[FrooxEngine]FrooxEngine.DynamicBoneChain+Bone`); answered with
    /// `syncObjectDefinitionData`.
    GetSyncObjectDefinition { sync_object_type: String },
    /// Data model operations (`addComponent`, `updateComponent`, `removeComponent`, `updateSlot`, ...) run in
    /// order without an engine update between them (task 126, the write path); answered with `batchResponse`,
    /// one response per operation in `responses`. Each operation is given here without its `messageId`: operation
    /// `i` is sent with `<messageId>-<i>`.
    DataModelOperationBatch { operations: Vec<Value> },
}

impl Request {
    /// `getSlot`.
    pub fn get_slot(slot_id: &str, depth: i32, include_component_data: bool) -> Request {
        Request::GetSlot {
            slot_id: slot_id.to_owned(),
            depth,
            include_component_data,
        }
    }

    /// The request's `$type`.
    pub fn kind(&self) -> &'static str {
        match self {
            Request::RequestSessionData => "requestSessionData",
            Request::GetSlot { .. } => "getSlot",
            Request::GetComponent { .. } => "getComponent",
            Request::GetComponentDefinition { .. } => "getComponentDefinition",
            Request::GetSyncObjectDefinition { .. } => "getSyncObjectDefinition",
            Request::DataModelOperationBatch { .. } => "dataModelOperationBatch",
        }
    }

    /// The `$type` of the answer (a failed answer keeps it too).
    pub fn response_kind(&self) -> &'static str {
        match self {
            Request::RequestSessionData => "sessionData",
            Request::GetSlot { .. } => "slotData",
            Request::GetComponent { .. } => "componentData",
            Request::GetComponentDefinition { .. } => "componentDefinitionData",
            Request::GetSyncObjectDefinition { .. } => "syncObjectDefinitionData",
            Request::DataModelOperationBatch { .. } => "batchResponse",
        }
    }

    /// The request as JSON.
    pub fn to_value(&self, message_id: &str) -> Value {
        let mut obj = Map::new();
        obj.insert("$type".into(), Value::from(self.kind()));
        obj.insert("messageId".into(), Value::from(message_id));
        match self {
            Request::RequestSessionData => {}
            Request::GetSlot {
                slot_id,
                depth,
                include_component_data,
            } => {
                obj.insert("slotId".into(), Value::from(slot_id.as_str()));
                obj.insert("depth".into(), Value::from(*depth));
                obj.insert(
                    "includeComponentData".into(),
                    Value::from(*include_component_data),
                );
            }
            Request::GetComponent { component_id } => {
                obj.insert("componentId".into(), Value::from(component_id.as_str()));
            }
            Request::GetComponentDefinition { component_type } => {
                obj.insert("componentType".into(), Value::from(component_type.as_str()));
                obj.insert("flattened".into(), Value::from(true));
            }
            Request::GetSyncObjectDefinition { sync_object_type } => {
                obj.insert(
                    "syncObjectType".into(),
                    Value::from(sync_object_type.as_str()),
                );
                obj.insert("flattened".into(), Value::from(true));
            }
            Request::DataModelOperationBatch { operations } => {
                let ops: Vec<Value> = operations
                    .iter()
                    .enumerate()
                    .map(|(i, op)| {
                        let mut op = op.clone();
                        if let Some(o) = op.as_object_mut() {
                            o.insert("messageId".into(), Value::from(format!("{message_id}-{i}")));
                        }
                        op
                    })
                    .collect();
                obj.insert("operations".into(), Value::Array(ops));
            }
        }
        Value::Object(obj)
    }

    /// The request as the JSON text sent on the socket, with `message_id` as its `messageId`.
    pub fn to_json(&self, message_id: &str) -> String {
        self.to_value(message_id).to_string()
    }

    /// Reads a request's JSON (the fake's side).
    pub fn from_value(v: &Value) -> Option<Request> {
        let text = |name: &str| v.get(name)?.as_str().map(str::to_owned);
        Some(match v.get("$type")?.as_str()? {
            "requestSessionData" => Request::RequestSessionData,
            "getSlot" => Request::GetSlot {
                slot_id: text("slotId")?,
                depth: i32::try_from(v.get("depth")?.as_i64()?).ok()?,
                include_component_data: v.get("includeComponentData")?.as_bool()?,
            },
            "getComponent" => Request::GetComponent {
                component_id: text("componentId")?,
            },
            "getComponentDefinition" => Request::GetComponentDefinition {
                component_type: text("componentType")?,
            },
            "getSyncObjectDefinition" => Request::GetSyncObjectDefinition {
                sync_object_type: text("syncObjectType")?,
            },
            "dataModelOperationBatch" => Request::DataModelOperationBatch {
                operations: v
                    .get("operations")?
                    .as_array()?
                    .iter()
                    .map(|op| {
                        let mut op = op.clone();
                        if let Some(o) = op.as_object_mut() {
                            o.remove("messageId");
                        }
                        op
                    })
                    .collect(),
            },
            _ => return None,
        })
    }
}

/// An answer from Resonite: the fields every answer has, the rest kept as JSON.
#[derive(Clone, Debug, PartialEq)]
pub struct Response {
    /// The answer's `$type` (`sessionData`, `slotData`, `response`, ...).
    pub kind: String,
    /// The `messageId` of the request it answers.
    pub source_message_id: Option<String>,
    pub success: bool,
    /// Resonite's own text when it failed.
    pub error_info: Option<String>,
    /// Every other field.
    pub body: Map<String, Value>,
    /// The size of the text it was read from (0 for one made here), for the read's size.
    pub bytes: usize,
}

impl Response {
    /// Reads an answer. A field that is `null` reads as left out (Resonite sends left-out parts as `null`).
    pub fn parse(text: &str) -> Result<Response, String> {
        let value: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let Value::Object(mut body) = value else {
            return Err("not a JSON object".into());
        };
        let kind = match body.remove("$type") {
            Some(Value::String(s)) => s,
            _ => return Err("no $type".into()),
        };
        let source_message_id = match body.remove("sourceMessageId") {
            Some(Value::String(s)) => Some(s),
            _ => None,
        };
        let success = match body.remove("success") {
            Some(Value::Bool(b)) => b,
            Some(Value::Null) | None => false,
            Some(_) => return Err("success is not a boolean".into()),
        };
        let error_info = match body.remove("errorInfo") {
            Some(Value::String(s)) => Some(s),
            _ => None,
        };
        Ok(Response {
            kind,
            source_message_id,
            success,
            error_info,
            body,
            bytes: text.len(),
        })
    }

    /// A successful answer to `source` (the fake's side).
    pub fn ok(kind: &str, source: &str, body: Map<String, Value>) -> Response {
        Response {
            kind: kind.into(),
            source_message_id: Some(source.into()),
            success: true,
            error_info: None,
            body,
            bytes: 0,
        }
    }

    /// A failed answer to `source` with Resonite's text (the fake's side).
    pub fn failed(kind: &str, source: &str, error: &str) -> Response {
        Response {
            kind: kind.into(),
            source_message_id: Some(source.into()),
            success: false,
            error_info: Some(error.into()),
            body: Map::new(),
            bytes: 0,
        }
    }

    /// The answer as JSON text, as Resonite sends it.
    pub fn to_json(&self) -> String {
        let mut obj = self.body.clone();
        obj.insert("$type".into(), Value::from(self.kind.as_str()));
        obj.insert(
            "sourceMessageId".into(),
            self.source_message_id
                .as_deref()
                .map_or(Value::Null, Value::from),
        );
        obj.insert("success".into(), Value::from(self.success));
        obj.insert(
            "errorInfo".into(),
            self.error_info.as_deref().map_or(Value::Null, Value::from),
        );
        Value::Object(obj).to_string()
    }

    /// A string field of the body.
    pub fn str_field(&self, name: &str) -> Option<&str> {
        self.body.get(name).and_then(Value::as_str)
    }

    /// Takes the `data` of a `slotData` answer as a slot.
    pub fn take_slot(&mut self) -> Result<Slot, String> {
        self.take_typed("slotData", "data")
    }

    /// Takes the `data` of a `componentData` answer as a component.
    pub fn take_component(&mut self) -> Result<Component, String> {
        self.take_typed("componentData", "data")
    }

    /// Takes the `definition` of a `componentDefinitionData` or `syncObjectDefinitionData` answer.
    pub fn take_definition(&mut self) -> Result<Value, String> {
        if self.kind != "componentDefinitionData" && self.kind != "syncObjectDefinitionData" {
            return Err(format!("expected a definition, got {}", self.kind));
        }
        match self.body.remove("definition") {
            Some(Value::Null) | None => Err("no definition".into()),
            Some(v) => Ok(v),
        }
    }

    fn take_typed<T: for<'de> Deserialize<'de>>(
        &mut self,
        kind: &str,
        field: &str,
    ) -> Result<T, String> {
        if self.kind != kind {
            return Err(format!("expected {kind}, got {}", self.kind));
        }
        match self.body.remove(field) {
            Some(Value::Null) | None => Err(format!("{kind} without {field}")),
            Some(v) => T::deserialize(v).map_err(|e| e.to_string()),
        }
    }
}

/// Reads an explicit `null` like a missing field (Resonite sends left-out parts as `null`).
fn null_as_default<'de, D, T>(d: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Default + Deserialize<'de>,
{
    Option::<T>::deserialize(d).map(Option::unwrap_or_default)
}

/// One of a slot's own fields: `{ "id", "value" }` (no `$type` on them in answers).
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Field<T> {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default = "Option::default")]
    pub value: Option<T>,
}

/// A component as ResoniteLink sends it; its members stay JSON (each tagged with `$type`). Without component
/// data, `members` is empty and `is_reference_only` is set.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Component {
    #[serde(default, deserialize_with = "null_as_default")]
    pub id: String,
    #[serde(default, deserialize_with = "null_as_default")]
    pub component_type: String,
    #[serde(default, deserialize_with = "null_as_default")]
    pub members: Map<String, Value>,
    #[serde(default, deserialize_with = "null_as_default")]
    pub is_reference_only: bool,
}

/// A slot as ResoniteLink sends it. A child below the asked depth is a reference only (id and name).
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Slot {
    #[serde(default, deserialize_with = "null_as_default")]
    pub id: String,
    #[serde(default, deserialize_with = "null_as_default")]
    pub name: Option<Field<String>>,
    #[serde(default, deserialize_with = "null_as_default")]
    pub is_active: Option<Field<bool>>,
    #[serde(default, deserialize_with = "null_as_default")]
    pub components: Vec<Component>,
    #[serde(default, deserialize_with = "null_as_default")]
    pub children: Vec<Slot>,
    #[serde(default, deserialize_with = "null_as_default")]
    pub is_reference_only: bool,
    /// `position`, `rotation`, `scale`, `tag`, `orderOffset`, `isPersistent`, `parent`, as sent.
    #[serde(flatten)]
    pub other: Map<String, Value>,
}

impl Slot {
    /// The name; a missing or `null` name reads as empty.
    pub fn name(&self) -> &str {
        self.name
            .as_ref()
            .and_then(|f| f.value.as_deref())
            .unwrap_or("")
    }

    /// Whether it is active; unknown reads as active.
    pub fn active(&self) -> bool {
        self.is_active
            .as_ref()
            .and_then(|f| f.value)
            .unwrap_or(true)
    }
}

/// Whether the full type name `full` (`[Assembly]Namespace.Type`, maybe generic) is the type `short`:
/// `AvatarRoot`, `CommonAvatar.AvatarRoot` and the full name all match the avatar root; generic arguments are
/// ignored.
pub fn is_type(full: &str, short: &str) -> bool {
    let base = full.split('<').next().unwrap_or(full);
    let base = base.rsplit_once(']').map_or(base, |(_, rest)| rest);
    base == short || base.ends_with(&format!(".{short}"))
}

/// What `requestSessionData` answers: which Resonite and ResoniteLink the app is connected to, and the session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionData {
    pub resonite_version: String,
    pub resonite_link_version: String,
    /// Changes with every new session (a new world session, Resonite started again); the same id after a
    /// reconnect means the same session, so what was read from it still holds.
    pub unique_session_id: String,
}

impl SessionData {
    /// Reads a `sessionData` answer.
    pub fn from_response(r: &Response) -> Result<SessionData, String> {
        if r.kind != "sessionData" {
            return Err(format!("expected sessionData, got {}", r.kind));
        }
        let field = |name: &str| {
            r.str_field(name)
                .map(str::to_owned)
                .ok_or_else(|| format!("sessionData without {name}"))
        };
        Ok(SessionData {
            resonite_version: field("resoniteVersion")?,
            resonite_link_version: field("resoniteLinkVersion")?,
            unique_session_id: field("uniqueSessionId")?,
        })
    }

    /// The fields of a `sessionData` answer (the fake's side).
    pub fn to_body(&self) -> Map<String, Value> {
        let mut m = Map::new();
        m.insert(
            "resoniteVersion".into(),
            Value::from(self.resonite_version.as_str()),
        );
        m.insert(
            "resoniteLinkVersion".into(),
            Value::from(self.resonite_link_version.as_str()),
        );
        m.insert(
            "uniqueSessionId".into(),
            Value::from(self.unique_session_id.as_str()),
        );
        m
    }

    /// Whether the ResoniteLink version is the one this code was checked against.
    pub fn link_version_checked(&self) -> bool {
        self.resonite_link_version == CHECKED_LINK_VERSION
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_carries_its_type_and_message_id() {
        let v: Value =
            serde_json::from_str(&Request::RequestSessionData.to_json("avipack-1")).unwrap();
        assert_eq!(v["$type"], "requestSessionData");
        assert_eq!(v["messageId"], "avipack-1");
        assert_eq!(v.as_object().unwrap().len(), 2);
    }

    #[test]
    fn session_data_is_read_as_resonite_sends_it() {
        let json = r#"{"$type":"sessionData","sourceMessageId":"m2","success":true,"errorInfo":null,
            "resoniteVersion":"2026.11.30.1384","resoniteLinkVersion":"0.13.1.0","uniqueSessionId":"s"}"#;
        let r = Response::parse(json).unwrap();
        assert_eq!(r.kind, "sessionData");
        assert_eq!(r.source_message_id.as_deref(), Some("m2"));
        assert!(r.success);
        assert_eq!(r.error_info, None);
        let s = SessionData::from_response(&r).unwrap();
        assert_eq!(s.resonite_version, "2026.11.30.1384");
        assert_eq!(s.resonite_link_version, "0.13.1.0");
        assert_eq!(s.unique_session_id, "s");
        assert!(s.link_version_checked());
    }

    #[test]
    fn a_failed_answer_keeps_resonites_text() {
        let json = r#"{"$type":"slotData","depth":0,"data":null,"sourceMessageId":"raw-4","success":false,"errorInfo":"Slot with ID 'Reso_1' not found."}"#;
        let r = Response::parse(json).unwrap();
        assert!(!r.success);
        assert_eq!(
            r.error_info.as_deref(),
            Some("Slot with ID 'Reso_1' not found.")
        );
        assert_eq!(r.body["depth"], 0);
    }

    #[test]
    fn an_answer_round_trips() {
        let s = SessionData {
            resonite_version: "a".into(),
            resonite_link_version: "b".into(),
            unique_session_id: "c".into(),
        };
        let r = Response::ok("sessionData", "m1", s.to_body());
        let mut back = Response::parse(&r.to_json()).unwrap();
        assert_eq!(back.bytes, r.to_json().len());
        back.bytes = 0;
        assert_eq!(back, r);
        assert_eq!(SessionData::from_response(&back).unwrap(), s);
    }

    #[test]
    fn requests_round_trip_through_json() {
        for r in [
            Request::RequestSessionData,
            Request::get_slot(ROOT, -1, true),
            Request::GetComponent {
                component_id: "Reso_1".into(),
            },
            Request::GetComponentDefinition {
                component_type: "[FrooxEngine]FrooxEngine.ValueCopy<bool>".into(),
            },
            Request::GetSyncObjectDefinition {
                sync_object_type: "[FrooxEngine]FrooxEngine.DynamicBoneChain+Bone".into(),
            },
        ] {
            let v = r.to_value("m");
            assert_eq!(Request::from_value(&v), Some(r));
        }
        let v = Request::get_slot(ROOT, 0, false).to_value("m-1");
        assert_eq!(
            v,
            serde_json::json!({"$type": "getSlot", "messageId": "m-1", "slotId": "Root", "depth": 0,
                "includeComponentData": false})
        );
    }

    #[test]
    fn slots_read_null_as_left_out() {
        let json = r#"{"$type":"slotData","depth":0,"sourceMessageId":"m","success":true,"errorInfo":null,
            "data":{"id":"Root","isReferenceOnly":false,"name":{"id":"Reso_1","value":"Root"},
            "tag":{"id":"Reso_2","value":null},"isActive":{"id":"Reso_3","value":true},
            "components":[{"id":"Reso_4","isReferenceOnly":true,"componentType":"[FrooxEngine]FrooxEngine.UserRoot","members":null}],
            "children":[{"id":"Reso_5","isReferenceOnly":true,"name":{"id":"Reso_6","value":null},
                "components":null,"children":null,"isActive":null}]}}"#;
        let mut r = Response::parse(json).unwrap();
        let root = r.take_slot().unwrap();
        assert_eq!(root.name(), "Root");
        assert!(root.active());
        assert!(is_type(&root.components[0].component_type, "UserRoot"));
        assert!(root.components[0].members.is_empty());
        let child = &root.children[0];
        assert!(child.is_reference_only);
        assert_eq!(child.name(), "");
        assert!(child.children.is_empty() && child.components.is_empty());
    }

    #[test]
    fn type_names_match_by_their_short_name() {
        assert!(is_type(
            "[FrooxEngine]FrooxEngine.CommonAvatar.AvatarRoot",
            "AvatarRoot"
        ));
        assert!(is_type("[FrooxEngine]FrooxEngine.BipedRig", "BipedRig"));
        assert!(!is_type("[FrooxEngine]FrooxEngine.Rig", "BipedRig"));
        assert!(!is_type("[FrooxEngine]FrooxEngine.BipedRig", "Rig"));
        assert!(is_type(
            "[FrooxEngine]FrooxEngine.ValueField<bool>",
            "ValueField"
        ));
    }

    #[test]
    fn broken_answers_are_errors() {
        assert!(Response::parse("not json").is_err());
        assert!(Response::parse("[1]").is_err());
        assert!(Response::parse(r#"{"success":true}"#).is_err());
        let r = Response::parse(r#"{"$type":"response","sourceMessageId":"m"}"#).unwrap();
        assert!(SessionData::from_response(&r).is_err());
    }
}
