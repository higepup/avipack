//! The fake's `dataModelOperationBatch` (task 126): `addComponent`, `updateComponent`, `removeComponent`,
//! `updateSlot`, `addSlot` and `removeSlot` applied to the world tree in order, one response per operation, as doc/resonite_link.md describes
//! Resonite's (to be checked live: doc/testing/resonite.md). An operation that fails changes nothing and the
//! later ones still run. References to what was removed become null, as in Resonite.
//!
//! Lists are written by place: an element sent with an id takes that element's place and the elements not sent
//! between are removed (an id behind the place is refused), one without an id sets the element at the place or
//! is added past the end, and the elements after the last one sent stay.

use serde_json::{Map, Value, json};

use crate::protocol::Response;

/// What the fake needs to apply a batch.
pub(super) struct Apply<'a> {
    pub world: &'a mut Value,
    /// The fake's id counter, for ids Resonite hands out.
    pub next_id: &'a mut u64,
    /// Ids that answer "not found".
    pub gone: &'a [String],
    /// An operation whose JSON contains the text fails with the error.
    pub refuse: &'a [(String, String)],
}

impl Apply<'_> {
    fn fresh(&mut self) -> String {
        *self.next_id += 1;
        format!("Reso_N{:X}", *self.next_id)
    }

    /// Applies every operation; the responses, in order.
    pub fn run(&mut self, operations: &[Value]) -> Vec<Value> {
        operations
            .iter()
            .map(|op| {
                let source = op["messageId"].as_str().unwrap_or("").to_owned();
                let kind = op["$type"].as_str().unwrap_or("");
                let answer_kind = if matches!(kind, "addComponent" | "addSlot") {
                    "newEntityId"
                } else {
                    "response"
                };
                let text = op.to_string();
                let result = match self.refuse.iter().find(|(t, _)| text.contains(t.as_str())) {
                    Some((_, e)) => Err(e.clone()),
                    None => self.one(kind, op),
                };
                let r = match result {
                    Ok(Some(entity)) => {
                        let mut body = Map::new();
                        body.insert("entityId".into(), Value::from(entity));
                        Response::ok(answer_kind, &source, body)
                    }
                    Ok(None) => Response::ok(answer_kind, &source, Map::new()),
                    Err(e) => Response::failed(answer_kind, &source, &e),
                };
                serde_json::from_str(&r.to_json()).expect("a response is JSON")
            })
            .collect()
    }

    /// One operation; `Some(id)` for an add.
    fn one(&mut self, kind: &str, op: &Value) -> Result<Option<String>, String> {
        match kind {
            "addComponent" => {
                let slot_id = op["containerSlotId"].as_str().unwrap_or("").to_owned();
                let data = &op["data"];
                let id = match data["id"].as_str() {
                    Some(id) if id.starts_with("Reso_") => {
                        return Err(format!("The ID '{id}' is reserved."));
                    }
                    Some(id) => id.to_owned(),
                    None => self.fresh(),
                };
                if find_component(self.world, &id).is_some() {
                    return Err(format!("An element with ID '{id}' already exists."));
                }
                let mut members = Map::new();
                members.insert(
                    "persistent".into(),
                    json!({"$type": "bool", "id": self.fresh(), "value": true}),
                );
                for (name, m) in data["members"].as_object().into_iter().flatten() {
                    let built = self.build(m);
                    members.insert(name.clone(), built);
                }
                let component = json!({"id": id, "isReferenceOnly": false,
                    "componentType": data["componentType"], "members": members});
                let gone = self.gone.contains(&slot_id);
                let slot = find_slot_mut(self.world, &slot_id)
                    .filter(|_| !gone)
                    .ok_or_else(|| format!("Slot with ID '{slot_id}' not found."))?;
                slot["components"]
                    .as_array_mut()
                    .ok_or("the slot has no components")?
                    .push(component);
                Ok(Some(id))
            }
            "updateComponent" => {
                let data = &op["data"];
                let id = data["id"].as_str().unwrap_or("").to_owned();
                let not_found = || format!("Component with ID '{id}' not found.");
                if self.gone.contains(&id) {
                    return Err(not_found());
                }
                let mut copy = find_component(self.world, &id)
                    .ok_or_else(not_found)?
                    .clone();
                for (name, m) in data["members"].as_object().into_iter().flatten() {
                    match copy["members"].get_mut(name) {
                        Some(existing) => self.set(existing, m)?,
                        None => {
                            let built = self.build(m);
                            copy["members"][name] = built;
                        }
                    }
                }
                *find_component_mut(self.world, &id).expect("found above") = copy;
                Ok(None)
            }
            "removeComponent" => {
                let id = op["componentId"].as_str().unwrap_or("").to_owned();
                if self.gone.contains(&id) || !remove_component(self.world, &id) {
                    return Err(format!("Component with ID '{id}' not found."));
                }
                clear_references(self.world, &id);
                Ok(None)
            }
            "addSlot" => {
                let data = &op["data"];
                let parent = data["parent"]["targetId"]
                    .as_str()
                    .unwrap_or("Root")
                    .to_owned();
                let id = match data["id"].as_str() {
                    Some(id) if id.starts_with("Reso_") => {
                        return Err(format!("The ID '{id}' is reserved."));
                    }
                    Some(id) => id.to_owned(),
                    None => self.fresh(),
                };
                if find_slot_mut(self.world, &id).is_some() {
                    return Err(format!("An element with ID '{id}' already exists."));
                }
                let or = |f: &str, default: Value| match &data[f]["value"] {
                    Value::Null => default,
                    v => v.clone(),
                };
                let fields = [
                    ("name", or("name", json!("Slot"))),
                    ("isActive", or("isActive", json!(true))),
                    ("isPersistent", or("isPersistent", json!(true))),
                    (
                        "position",
                        or("position", json!({"x": 0.0, "y": 0.0, "z": 0.0})),
                    ),
                    (
                        "rotation",
                        or("rotation", json!({"x": 0.0, "y": 0.0, "z": 0.0, "w": 1.0})),
                    ),
                    ("scale", or("scale", json!({"x": 1.0, "y": 1.0, "z": 1.0}))),
                    ("tag", or("tag", Value::Null)),
                    ("orderOffset", or("orderOffset", json!(0))),
                ];
                let mut slot = json!({"id": id, "isReferenceOnly": false, "components": [], "children": [],
                    "parent": {"id": self.fresh(), "targetId": parent,
                        "targetType": "[FrooxEngine]FrooxEngine.Slot"}});
                for (f, value) in fields {
                    slot[f] = json!({"id": self.fresh(), "value": value});
                }
                let gone = self.gone.contains(&parent);
                find_slot_mut(self.world, &parent)
                    .filter(|_| !gone)
                    .ok_or_else(|| format!("Slot with ID '{parent}' not found."))?["children"]
                    .as_array_mut()
                    .ok_or("the slot has no children")?
                    .push(slot);
                Ok(Some(id))
            }
            "removeSlot" => {
                let id = op["slotId"].as_str().unwrap_or("").to_owned();
                if self.gone.contains(&id) || !remove_slot(self.world, &id) {
                    return Err(format!("Slot with ID '{id}' not found."));
                }
                clear_references(self.world, &id);
                Ok(None)
            }
            "updateSlot" => {
                let data = &op["data"];
                let id = data["id"].as_str().unwrap_or("").to_owned();
                let gone = self.gone.contains(&id);
                let slot = find_slot_mut(self.world, &id)
                    .filter(|_| !gone)
                    .ok_or_else(|| format!("Slot with ID '{id}' not found."))?;
                for f in ["position", "rotation", "scale", "name", "isActive", "tag"] {
                    if let Some(v) = data.get(f).filter(|v| !v.is_null()) {
                        slot[f]["value"] = v["value"].clone();
                    }
                }
                Ok(None)
            }
            other => Err(format!("{other} can't be in a batch here")),
        }
    }

    /// A new member as Resonite would hold it: every member, element and sync object with an id of its own.
    fn build(&mut self, m: &Value) -> Value {
        let id = self.fresh();
        match m["$type"].as_str().unwrap_or("") {
            "list" => {
                let elements: Vec<Value> = m["elements"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|e| self.build(e))
                    .collect();
                json!({"$type": "list", "id": id, "elements": elements})
            }
            "syncObject" => {
                let mut members = Map::new();
                for (k, e) in m["members"].as_object().into_iter().flatten() {
                    let built = self.build(e);
                    members.insert(k.clone(), built);
                }
                json!({"$type": "syncObject", "id": id, "members": members})
            }
            "reference" => json!({"$type": "reference", "id": id, "targetId": m["targetId"],
                "targetType": "[FrooxEngine]FrooxEngine.IWorldElement"}),
            _ => {
                let mut v = m.clone();
                v["id"] = Value::from(id);
                v
            }
        }
    }

    /// Writes `sent` over an existing member.
    fn set(&mut self, existing: &mut Value, sent: &Value) -> Result<(), String> {
        match sent["$type"].as_str().unwrap_or("") {
            "list" => {
                let sent_elements = sent["elements"].as_array().cloned().unwrap_or_default();
                let Some(elements) = existing["elements"].as_array_mut() else {
                    return Err("not a list".into());
                };
                let mut elements = std::mem::take(elements);
                for (place, e) in sent_elements.iter().enumerate() {
                    if let Some(id) = e["id"].as_str() {
                        let Some(j) = elements.iter().position(|x| x["id"] == id) else {
                            return Err(format!("Element with ID '{id}' not found."));
                        };
                        if j < place {
                            return Err("Pre-existing ID in unexpected location in the list. Moving already allocated elements is not supported.".into());
                        }
                        elements.drain(place..j);
                        self.set(&mut elements[place], e)?;
                    } else if place < elements.len() {
                        self.set(&mut elements[place], e)?;
                    } else {
                        let built = self.build(e);
                        elements.push(built);
                    }
                }
                existing["elements"] = Value::Array(elements);
            }
            "syncObject" => {
                for (k, e) in sent["members"].as_object().into_iter().flatten() {
                    match existing["members"].get_mut(k) {
                        Some(x) => self.set(x, e)?,
                        None => {
                            let built = self.build(e);
                            existing["members"][k] = built;
                        }
                    }
                }
            }
            "reference" => existing["targetId"] = sent["targetId"].clone(),
            ty => {
                existing["$type"] = Value::from(ty);
                existing["value"] = sent["value"].clone();
                if let Some(e) = sent.get("enumType") {
                    existing["enumType"] = e.clone();
                }
            }
        }
        Ok(())
    }
}

fn find_slot_mut<'a>(s: &'a mut Value, id: &str) -> Option<&'a mut Value> {
    if s["id"] == id {
        return Some(s);
    }
    s["children"]
        .as_array_mut()?
        .iter_mut()
        .find_map(|c| find_slot_mut(c, id))
}

fn find_component<'a>(s: &'a Value, id: &str) -> Option<&'a Value> {
    super::find_component(s, id)
}

fn find_component_mut<'a>(s: &'a mut Value, id: &str) -> Option<&'a mut Value> {
    let here = s["components"]
        .as_array()
        .is_some_and(|cs| cs.iter().any(|c| c["id"] == id));
    if here {
        return s["components"]
            .as_array_mut()?
            .iter_mut()
            .find(|c| c["id"] == id);
    }
    s["children"]
        .as_array_mut()?
        .iter_mut()
        .find_map(|c| find_component_mut(c, id))
}

fn remove_component(s: &mut Value, id: &str) -> bool {
    if let Some(cs) = s["components"].as_array_mut()
        && let Some(i) = cs.iter().position(|c| c["id"] == id)
    {
        cs.remove(i);
        return true;
    }
    s["children"]
        .as_array_mut()
        .is_some_and(|children| children.iter_mut().any(|c| remove_component(c, id)))
}

fn remove_slot(s: &mut Value, id: &str) -> bool {
    let Some(children) = s["children"].as_array_mut() else {
        return false;
    };
    if let Some(i) = children.iter().position(|c| c["id"] == id) {
        children.remove(i);
        return true;
    }
    children.iter_mut().any(|c| remove_slot(c, id))
}

/// Every reference to `id` becomes null.
fn clear_references(v: &mut Value, id: &str) {
    match v {
        Value::Object(o) => {
            if o.get("targetId").is_some_and(|t| t == id) {
                o.insert("targetId".into(), Value::Null);
            }
            o.values_mut().for_each(|x| clear_references(x, id));
        }
        Value::Array(a) => a.iter_mut().for_each(|x| clear_references(x, id)),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world() -> Value {
        json!({"id": "Root", "components": [], "children": [{
            "id": "S", "position": {"id": "SP", "value": {"x": 1, "y": 2, "z": 3}}, "children": [],
            "components": [{"id": "C", "componentType": "T", "members": {
                "L": {"$type": "list", "id": "L", "elements": [
                    {"$type": "reference", "id": "E0", "targetId": "a"},
                    {"$type": "reference", "id": "E1", "targetId": "b"},
                    {"$type": "reference", "id": "E2", "targetId": "c"}]},
                "V": {"$type": "float", "id": "V", "value": 1.0}}}]}]})
    }

    fn apply(w: &mut Value, ops: Value, refuse: &[(String, String)]) -> Vec<Value> {
        let mut n = 0;
        Apply {
            world: w,
            next_id: &mut n,
            gone: &[],
            refuse,
        }
        .run(ops.as_array().unwrap())
    }

    fn targets(w: &Value) -> Vec<String> {
        w["children"][0]["components"][0]["members"]["L"]["elements"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| format!("{}={}", e["id"].as_str().unwrap(), e["targetId"]))
            .collect()
    }

    #[test]
    fn lists_are_written_by_place() {
        // the last one by id: the two before go
        let mut w = world();
        let r = apply(
            &mut w,
            json!([{"$type": "updateComponent", "messageId": "m-0", "data": {"id": "C", "members": {
                "L": {"$type": "list", "elements": [{"$type": "reference", "id": "E2", "targetId": "z"}]}}}}]),
            &[],
        );
        assert_eq!(r[0]["success"], true, "{r:?}");
        assert_eq!(targets(&w), ["E2=\"z\""]);
        // without ids: in place, then added
        let mut w = world();
        apply(
            &mut w,
            json!([{"$type": "updateComponent", "messageId": "m-0", "data": {"id": "C", "members": {"L": {"$type": "list", "elements": [
                {"$type": "reference", "targetId": "x"}, {"$type": "reference", "targetId": "y"},
                {"$type": "reference", "targetId": "y2"}, {"$type": "reference", "targetId": "w"}]}}}}]),
            &[],
        );
        let t = targets(&w);
        assert_eq!(t[..3], ["E0=\"x\"", "E1=\"y\"", "E2=\"y2\""]);
        assert!(t[3].ends_with("=\"w\""));
        // an id behind the place is refused, and the operation changes nothing
        let mut w = world();
        let r = apply(
            &mut w,
            json!([{"$type": "updateComponent", "messageId": "m-0", "data": {"id": "C", "members": {"L": {"$type": "list", "elements": [
                {"$type": "reference", "id": "E1", "targetId": "x"}, {"$type": "reference", "id": "E0", "targetId": "y"}]}}}}]),
            &[],
        );
        assert_eq!(r[0]["success"], false);
        assert_eq!(targets(&world()), targets(&w));
    }

    #[test]
    fn a_failed_operation_changes_nothing_and_the_rest_run() {
        let mut w = world();
        let refuse = [("\"V\"".to_owned(), "refused".to_owned())];
        let r = apply(
            &mut w,
            json!([
                {"$type": "removeComponent", "messageId": "m-0", "componentId": "nope"},
                {"$type": "updateComponent", "messageId": "m-1", "data": {"id": "C", "members": {"V": {"$type": "float", "value": 2}}}},
                {"$type": "updateSlot", "messageId": "m-2", "data": {"id": "S", "position": {"$type": "float3", "value": {"x": 0, "y": 0, "z": 0}}}},
                {"$type": "addComponent", "messageId": "m-3", "containerSlotId": "S", "data": {"id": "avipack-1", "componentType": "T2", "members": {}}}
            ]),
            &refuse,
        );
        let ok: Vec<bool> = r.iter().map(|x| x["success"] == true).collect();
        assert_eq!(ok, [false, false, true, true]);
        assert_eq!(r[0]["errorInfo"], "Component with ID 'nope' not found.");
        assert_eq!(r[3]["$type"], "newEntityId");
        assert_eq!(r[3]["entityId"], "avipack-1");
        assert_eq!(w["children"][0]["position"]["value"]["x"], 0);
        assert_eq!(w["children"][0]["components"][1]["id"], "avipack-1");
    }
}
