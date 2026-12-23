//! One `dataModelOperationBatch` per sync, and reading its `batchResponse` (doc/resonite_link.md, the write
//! path; shapes from the official ResoniteLink library, what is still to be seen live in doc/testing/resonite.md):
//!
//! ```json
//! {"$type":"dataModelOperationBatch","messageId":"<b>","operations":[
//!   {"$type":"removeComponent","messageId":"<b>-0","componentId":"Reso_..."},
//!   {"$type":"updateComponent","messageId":"<b>-1","data":{"id":"Reso_...","members":{...}}},
//!   {"$type":"addComponent","messageId":"<b>-2","containerSlotId":"Reso_...",
//!    "data":{"id":"avipack-...","componentType":"[FrooxEngine]FrooxEngine.DynamicBoneChain","members":{...}}}]}
//! ```
//! answered by `{"$type":"batchResponse","sourceMessageId":"<b>","success":true,"responses":[...]}`, one
//! response per operation. The batch's `success` only says it was processed; each operation's own response says
//! whether it worked.

use avipack_core::resonite::expected::{Ty, Val};
use serde_json::{Map, Value, json};

use super::plan::{Members, Op, W};
use crate::protocol::{Request, Response};
use crate::queue::LinkError;
use crate::step::{Reader, Step};

/// A plain value as ResoniteLink writes it: vectors and quaternions as `x, y, z, w`, a colour as `r, g, b, a` and
/// its profile.
pub fn plain(v: &Val) -> Value {
    let axes = |values: Vec<Value>| {
        Value::Object(
            ["x", "y", "z", "w"]
                .iter()
                .map(|k| k.to_string())
                .zip(values)
                .collect(),
        )
    };
    match v {
        Val::Null | Val::Ref(_) | Val::Dangling(_) => Value::Null,
        Val::Bool(b) => json!(b),
        Val::Int(i) => json!(i),
        Val::Float(f) => json!(f),
        Val::Floats(f) => axes(f.iter().map(|x| json!(x)).collect()),
        Val::Ints(i) => axes(i.iter().map(|x| json!(x)).collect()),
        Val::Color(c, profile) => {
            json!({"r": c[0], "g": c[1], "b": c[2], "a": c[3], "profile": profile})
        }
        Val::Text(s) => json!(s),
        Val::Count(n) => json!(n),
        Val::Struct(parts)
            if parts
                .iter()
                .enumerate()
                .all(|(i, (k, _))| *k == i.to_string()) =>
        {
            Value::Array(parts.iter().map(|(_, x)| plain(x)).collect())
        }
        Val::Struct(parts) => Value::Object(
            parts
                .iter()
                .map(|(k, x)| {
                    let mut name = k.clone();
                    if let Some(c) = name.get_mut(0..1) {
                        c.make_ascii_lowercase();
                    }
                    (name, plain(x))
                })
                .collect(),
        ),
    }
}

/// A member as ResoniteLink JSON.
pub fn member_json(w: &W) -> Value {
    match w {
        W::Value(t) => {
            let mut m = json!({"value": plain(&t.value)});
            if let Some(ty) = &t.ty {
                m["$type"] = json!(ty.name());
                if let Some(e) = ty.enum_type() {
                    m["enumType"] = json!(e);
                }
            } else {
                m["$type"] = json!(Ty::String.name());
            }
            m
        }
        W::Ref(t) => json!({"$type": "reference", "targetId": t}),
        W::List(els) => json!({"$type": "list", "elements": els.iter().map(|(id, w)| {
            let mut e = member_json(w);
            if let (Some(id), Some(o)) = (id, e.as_object_mut()) {
                o.insert("id".into(), json!(id));
            }
            e
        }).collect::<Vec<_>>()}),
        W::Object(m) => json!({"$type": "syncObject", "members": members_json(m)}),
    }
}

pub fn members_json(m: &Members) -> Map<String, Value> {
    m.iter().map(|(k, w)| (k.clone(), member_json(w))).collect()
}

/// One operation's JSON, without its `messageId` (the request adds it).
pub fn op_json(op: &Op) -> Value {
    match op {
        Op::AddComponent {
            slot,
            id,
            component_type,
            members,
        } => json!({
            "$type": "addComponent", "containerSlotId": slot,
            "data": {"id": id, "componentType": component_type, "members": members_json(members)}
        }),
        Op::UpdateComponent { id, members } => json!({
            "$type": "updateComponent", "data": {"id": id, "members": members_json(members)}
        }),
        Op::RemoveComponent { id } => json!({"$type": "removeComponent", "componentId": id}),
        Op::AddSlot {
            parent,
            id,
            name,
            position,
        } => json!({
            "$type": "addSlot",
            "data": {"id": id,
                "parent": member_json(&W::Ref(Some(parent.clone()))),
                "name": {"$type": "string", "value": name},
                "position": member_json(&W::float3(position))}
        }),
        Op::RemoveSlot { id } => json!({"$type": "removeSlot", "slotId": id}),
        Op::UpdateSlot {
            id,
            position,
            rotation,
        } => json!({
            "$type": "updateSlot",
            "data": {"id": id,
                "position": member_json(&W::float3(position)),
                "rotation": member_json(&W::float_q(rotation))}
        }),
    }
}

/// The batch request for `ops`.
pub fn request(ops: &[Op]) -> Request {
    Request::DataModelOperationBatch {
        operations: ops.iter().map(op_json).collect(),
    }
}

/// What happened to one operation.
#[derive(Debug, Clone, PartialEq)]
pub enum OpOutcome {
    Done,
    /// Resonite's `errorInfo` as it is.
    Failed(String),
    /// No response for it (the batch failed as a whole, the answer was short, the connection dropped): written
    /// or not is known only from the read after.
    Unknown,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BatchOutcome {
    /// The batch's own error, if any.
    pub batch_error: Option<String>,
    pub ops: Vec<OpOutcome>,
}

impl BatchOutcome {
    pub fn all_done(&self) -> bool {
        self.batch_error.is_none() && self.ops.iter().all(|o| *o == OpOutcome::Done)
    }

    /// Reads the answer to the batch of `ops`. Responses are matched by their `sourceMessageId` (`<b>-<i>`)
    /// when they carry one, else by position. An add answers `newEntityId`: an `entityId` other than the id sent
    /// counts as failed (later operations named the id sent).
    pub fn read(ops: &[Op], answer: Result<Response, LinkError>) -> BatchOutcome {
        let n = ops.len();
        let mut out = vec![OpOutcome::Unknown; n];
        let response = match answer {
            Ok(r) => r,
            Err(e) => {
                return BatchOutcome {
                    batch_error: Some(e.to_string()),
                    ops: out,
                };
            }
        };
        if response.kind != "batchResponse" {
            return BatchOutcome {
                batch_error: Some(format!("not a batch response: {}", response.kind)),
                ops: out,
            };
        }
        let err = |v: &Value| {
            v.get("errorInfo")
                .and_then(Value::as_str)
                .unwrap_or("failed without a message")
                .to_owned()
        };
        let source = response.source_message_id.clone().unwrap_or_default();
        let prefix = format!("{source}-");
        for (pos, r) in response
            .body
            .get("responses")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .enumerate()
        {
            let i = r
                .get("sourceMessageId")
                .and_then(Value::as_str)
                .and_then(|s| s.strip_prefix(&prefix))
                .and_then(|s| s.parse::<usize>().ok())
                .unwrap_or(pos);
            if i >= n {
                continue;
            }
            out[i] = if r.get("success").and_then(Value::as_bool) != Some(true) {
                OpOutcome::Failed(err(r))
            } else if let Op::AddComponent { id, .. } | Op::AddSlot { id, .. } = &ops[i] {
                match r.get("entityId").and_then(Value::as_str) {
                    Some(e) if e != id => OpOutcome::Failed(format!("added as {e}, not {id}")),
                    _ => OpOutcome::Done,
                }
            } else {
                OpOutcome::Done
            };
        }
        BatchOutcome {
            batch_error: None,
            ops: out,
        }
    }
}

/// Sends one batch over the connection (sans-I/O, like the readers) and keeps its outcome.
#[derive(Debug)]
pub struct BatchSender {
    ops: Vec<Op>,
    sent: bool,
    outcome: Option<BatchOutcome>,
}

impl BatchSender {
    pub fn new(ops: Vec<Op>) -> Self {
        Self {
            ops,
            sent: false,
            outcome: None,
        }
    }

    pub fn outcome(&self) -> Option<&BatchOutcome> {
        self.outcome.as_ref()
    }

    pub fn into_outcome(self) -> Option<BatchOutcome> {
        self.outcome
    }
}

impl Reader for BatchSender {
    fn next_step(&mut self) -> Step {
        if self.outcome.is_some() {
            Step::Done
        } else if self.sent {
            Step::Waiting
        } else {
            self.sent = true;
            Step::Send(request(&self.ops))
        }
    }

    fn complete(&mut self, answer: Result<Response, LinkError>) {
        self.outcome = Some(BatchOutcome::read(&self.ops, answer));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn ops() -> Vec<Op> {
        let mut bone = BTreeMap::new();
        bone.insert("BoneSlot".to_owned(), W::Ref(Some("Reso_b1".into())));
        bone.insert("RadiusModifier".to_owned(), W::float(0.5));
        let mut add = Members::new();
        add.insert("Elasticity".into(), W::float(120.0));
        add.insert("Bones".into(), W::List(vec![(None, W::Object(bone))]));
        let mut upd = Members::new();
        upd.insert("Gravity".into(), W::float3(&[0.0, -9.81, 0.0]));
        upd.insert(
            "StaticColliders".into(),
            W::List(vec![(
                Some("Reso_e1".into()),
                W::Ref(Some("Reso_c1".into())),
            )]),
        );
        vec![
            Op::RemoveComponent {
                id: "Reso_old".into(),
            },
            Op::UpdateComponent {
                id: "Reso_chain".into(),
                members: upd,
            },
            Op::AddComponent {
                slot: "Reso_s".into(),
                id: "avipack-t-0".into(),
                component_type: "[FrooxEngine]FrooxEngine.DynamicBoneChain".into(),
                members: add,
            },
        ]
    }

    #[test]
    fn batch_json_shape() {
        let j = request(&ops()).to_value("b7");
        assert_eq!(j["$type"], "dataModelOperationBatch");
        assert_eq!(j["messageId"], "b7");
        let o = j["operations"].as_array().unwrap();
        assert_eq!(
            o[0],
            json!({"$type":"removeComponent","messageId":"b7-0","componentId":"Reso_old"})
        );
        assert_eq!(
            o[1]["data"]["members"]["Gravity"],
            json!({"$type":"float3","value":{"x":0.0,"y":-9.81,"z":0.0}})
        );
        assert_eq!(
            o[1]["data"]["members"]["StaticColliders"],
            json!({"$type":"list","elements":[{"$type":"reference","targetId":"Reso_c1","id":"Reso_e1"}]})
        );
        assert_eq!(o[2]["containerSlotId"], "Reso_s");
        assert_eq!(o[2]["data"]["id"], "avipack-t-0");
        let el = &o[2]["data"]["members"]["Bones"]["elements"][0];
        assert_eq!(el["$type"], "syncObject");
        assert!(el.get("id").is_none());
        assert_eq!(
            el["members"]["BoneSlot"],
            json!({"$type":"reference","targetId":"Reso_b1"})
        );
        // read back as the fake does
        assert_eq!(Request::from_value(&j), Some(request(&ops())));
    }

    #[test]
    fn enums_carry_their_type_and_null_references_are_null() {
        let e = W::Value(avipack_core::resonite::expected::Typed {
            ty: Some(Ty::Enum("VibratePreset".into())),
            value: Val::Text("None".into()),
        });
        assert_eq!(
            member_json(&e),
            json!({"$type":"enum","value":"None","enumType":"VibratePreset"})
        );
        assert_eq!(
            member_json(&W::Ref(None)),
            json!({"$type":"reference","targetId":null})
        );
    }

    fn answer(text: Value) -> Result<Response, LinkError> {
        Ok(Response::parse(&text.to_string()).unwrap())
    }

    #[test]
    fn responses_per_operation() {
        let r = json!({"$type":"batchResponse","sourceMessageId":"b7","success":true,"errorInfo":null,"responses":[
            {"$type":"response","sourceMessageId":"b7-0","success":true,"errorInfo":null},
            {"$type":"response","sourceMessageId":"b7-1","success":true,"errorInfo":null},
            {"$type":"newEntityId","sourceMessageId":"b7-2","success":true,"errorInfo":null,"entityId":"avipack-t-0"}]});
        assert!(BatchOutcome::read(&ops(), answer(r)).all_done());
        // one failed, one missing, out of order
        let r = json!({"$type":"batchResponse","sourceMessageId":"b7","success":true,"responses":[
            {"$type":"response","sourceMessageId":"b7-1","success":false,"errorInfo":"Component with ID 'Reso_chain' not found."},
            {"$type":"response","sourceMessageId":"b7-0","success":true}]});
        let o = BatchOutcome::read(&ops(), answer(r));
        assert_eq!(o.ops[0], OpOutcome::Done);
        assert_eq!(
            o.ops[1],
            OpOutcome::Failed("Component with ID 'Reso_chain' not found.".into())
        );
        assert_eq!(o.ops[2], OpOutcome::Unknown);
        assert!(!o.all_done());
    }

    #[test]
    fn a_failed_batch_and_a_wrong_entity() {
        let o = BatchOutcome::read(&ops(), Err(LinkError::Failed(Some("boom".into()))));
        assert!(o.batch_error.is_some());
        assert!(o.ops.iter().all(|x| *x == OpOutcome::Unknown));
        let r = json!({"$type":"batchResponse","sourceMessageId":"b7","success":true,"responses":[{"success":true},{"success":true},
            {"$type":"newEntityId","success":true,"entityId":"Reso_77"}]});
        let o = BatchOutcome::read(&ops(), answer(r));
        assert!(matches!(&o.ops[2], OpOutcome::Failed(m) if m.contains("Reso_77")));
    }
}
