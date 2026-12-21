//! An in-memory Resonite for tests: it listens on one port while ResoniteLink is "on" and answers the protocol
//! from one world tree (the `data` of `getSlot("Root", -1, true)`, as in `tests/fixtures/world.json`):
//! `requestSessionData`, `getSlot` with the depth and component data cut, `getComponent` by id anywhere in the
//! world, the definition requests (made up from the world's own components, see [`FakeResonite`]'s
//! definitions), the "not found" answers Resonite gives, and `dataModelOperationBatch` (task 126: adds, updates
//! and removes components, updates slots; see [`batch`]). It can stop answering, fail everything, drop its
//! connections, start a new session, remove a slot or let an id answer "not found". Clones share the same
//! Resonite.

use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard};

use serde_json::{Map, Value, json};

use crate::protocol::{Request, Response, SessionData, is_type};
use crate::socket::{Connector, Socket, SocketEvent, Wake};

mod batch;
mod from_keyed;
pub use from_keyed::{avatar_slot, world_with};

/// The drive members the fake's definitions mark (`[*]`: every element). The real Resonite says this through
/// each member's definition type (`FieldDrive<>`, `RefDrive<>`, `DriveRef<>`); this is what avipack's packages
/// and the Avatar Creator use (doc/resonite_link.md, "driven fields").
const FAKE_DRIVES: &[(&str, &str)] = &[
    ("BooleanValueDriver", "TargetField"),
    ("ValueCopy", "Target"),
    ("DynamicBoneChain", "Bones[*]._posDrive"),
    ("DynamicBoneChain", "Bones[*]._rotDrive"),
    ("ReferenceMultiDriver", "Drives[*]"),
    ("AssetMultiplexer", "Target"),
    ("ValueMultiplexer", "Target"),
    ("ValueEqualityDriver", "Target"),
    ("DynamicValueVariableDriver", "Target"),
    ("DynamicReferenceVariableDriver", "Target"),
    ("DynamicBlendShapeDriver", "BlendShapes[*]._drive"),
];

/// The fixture world: a host wearing an Avatar Creator avatar, a visitor, a standing avatar avipack built, avipack's
/// full writer sample (no avatar setup) and an imported model with only a `BipedRig` (doc/resonite_link.md,
/// "the test world").
pub fn fixture_world() -> Value {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/world.json");
    let text = std::fs::read_to_string(path).expect("tests/fixtures/world.json");
    serde_json::from_str(&text).expect("world.json is JSON")
}

/// A world with nothing in it but `Root`.
pub fn empty_world() -> Value {
    json!({
        "id": "Root", "isReferenceOnly": false, "name": {"id": "Reso_1", "value": "Root"},
        "isActive": {"id": "Reso_2", "value": true}, "components": [], "children": [],
    })
}

struct Inner {
    port: u16,
    on: bool,
    session: SessionData,
    answering: bool,
    /// Resonite's error text for every request, when set.
    failing: Option<String>,
    /// Bumped to drop every open connection.
    generation: u64,
    open_sockets: usize,
    /// Every request received, as sent.
    requests: Vec<Value>,
    world: Value,
    /// The definitions made up from the world, made when first asked for.
    definitions: Option<Definitions>,
    /// Ids that answer "not found" though they are in the world.
    gone: Vec<String>,
    /// Counts the ids the fake hands out for what a batch adds.
    next_id: u64,
    /// A batch operation whose JSON contains the text fails with the error.
    refuse: Vec<(String, String)>,
}

impl Inner {
    /// The answer to a `getSlot` or `getComponent` with message id `id` (on its own or inside a batch).
    fn read(&self, request: &Request, id: &str) -> Response {
        let i = self;
        let kind = request.response_kind();
        match request {
            Request::GetSlot {
                slot_id,
                depth,
                include_component_data,
            } => match find_slot(&i.world, slot_id).filter(|_| !i.gone.contains(slot_id)) {
                Some(slot) => {
                    let mut body = Map::new();
                    body.insert("depth".into(), Value::from(*depth));
                    body.insert("data".into(), cut(slot, *depth, *include_component_data));
                    Response::ok(kind, id, body)
                }
                None => {
                    let mut r =
                        Response::failed(kind, id, &format!("Slot with ID '{slot_id}' not found."));
                    r.body.insert("depth".into(), Value::from(*depth));
                    r.body.insert("data".into(), Value::Null);
                    r
                }
            },
            Request::GetComponent { component_id } => {
                match find_component(&i.world, component_id)
                    .filter(|_| !i.gone.contains(component_id))
                {
                    Some(c) => {
                        let mut body = Map::new();
                        body.insert("data".into(), c.clone());
                        Response::ok(kind, id, body)
                    }
                    None => Response::failed(
                        kind,
                        id,
                        &format!("Component with ID '{component_id}' not found."),
                    ),
                }
            }
            _ => Response::failed(kind, id, "not a read"),
        }
    }
}

/// Component and sync object definitions by type.
type Definitions = (BTreeMap<String, Value>, BTreeMap<String, Value>);

/// See the module docs.
#[derive(Clone)]
pub struct FakeResonite {
    inner: Arc<Mutex<Inner>>,
}

impl FakeResonite {
    /// A Resonite with ResoniteLink on at `port`, in the session `session`, in an empty world.
    pub fn new(port: u16, session: SessionData) -> Self {
        Self {
            inner: Arc::new(Mutex::new(Inner {
                port,
                on: true,
                session,
                answering: true,
                failing: None,
                generation: 0,
                open_sockets: 0,
                requests: Vec::new(),
                world: empty_world(),
                definitions: None,
                gone: Vec::new(),
                next_id: 0,
                refuse: Vec::new(),
            })),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// A connector that opens connections to this Resonite.
    pub fn connector(&self) -> Box<dyn Connector> {
        Box::new(self.clone())
    }

    /// Switches ResoniteLink on or off; off drops the open connections and refuses new ones.
    pub fn set_on(&self, on: bool) {
        let mut i = self.lock();
        i.on = on;
        if !on {
            i.generation += 1;
        }
    }

    /// Whether requests are answered (off: they go unanswered, so they time out).
    pub fn set_answering(&self, answering: bool) {
        self.lock().answering = answering;
    }

    /// Every request fails with this text, or none does.
    pub fn set_failing(&self, error: Option<&str>) {
        self.lock().failing = error.map(str::to_owned);
    }

    /// The session the next answers describe.
    pub fn set_session(&self, session: SessionData) {
        self.lock().session = session;
    }

    /// Drops every open connection, as when the network or Resonite drops it.
    pub fn drop_connections(&self) {
        self.lock().generation += 1;
    }

    /// The `$type` of every request received so far.
    pub fn requests(&self) -> Vec<String> {
        self.lock()
            .requests
            .iter()
            .map(|r| r["$type"].as_str().unwrap_or("").to_owned())
            .collect()
    }

    /// Every request received so far.
    pub fn request_log(&self) -> Vec<Request> {
        self.lock()
            .requests
            .iter()
            .filter_map(Request::from_value)
            .collect()
    }

    /// How many connections are open (not yet dropped by the app).
    pub fn open_sockets(&self) -> usize {
        self.lock().open_sockets
    }

    /// Replaces the world (the `data` of `getSlot("Root", -1, true)`).
    pub fn set_world(&self, world: Value) {
        let mut i = self.lock();
        i.world = world;
        i.definitions = None;
    }

    /// Changes the world in place (tests change a value between two reads).
    pub fn edit_world<R>(&self, edit: impl FnOnce(&mut Value) -> R) -> R {
        let mut i = self.lock();
        i.definitions = None;
        edit(&mut i.world)
    }

    /// The id of the slot at `path` (names from below `Root`, joined by `/`).
    pub fn slot_id(&self, path: &str) -> Option<String> {
        let i = self.lock();
        let mut s = &i.world;
        for name in path.split('/') {
            s = s["children"]
                .as_array()?
                .iter()
                .find(|c| c["name"]["value"] == name)?;
        }
        s["id"].as_str().map(str::to_owned)
    }

    /// Removes the slot `id` with everything below it; false when it is not there.
    pub fn remove_slot(&self, id: &str) -> bool {
        fn remove(s: &mut Value, id: &str) -> bool {
            let Some(children) = s["children"].as_array_mut() else {
                return false;
            };
            if let Some(i) = children.iter().position(|c| c["id"] == id) {
                children.remove(i);
                return true;
            }
            children.iter_mut().any(|c| remove(c, id))
        }
        remove(&mut self.lock().world, id)
    }

    /// Lets `id` answer "not found" though it is in the world (removed between two requests).
    pub fn set_gone(&self, id: &str) {
        self.lock().gone.push(id.to_owned());
    }

    /// From now on a batch operation whose JSON contains `text` fails with `error` (Resonite refusing it).
    pub fn refuse_operations_with(&self, text: &str, error: &str) {
        self.lock().refuse.push((text.to_owned(), error.to_owned()));
    }

    /// The world as it is now (the `data` of `getSlot("Root", -1, true)`).
    pub fn world(&self) -> Value {
        self.lock().world.clone()
    }

    /// The answer to one request's text, or none when it goes unanswered.
    fn answer(&self, text: &str) -> Option<String> {
        let mut guard = self.lock();
        let i = &mut *guard;
        let value: Value = serde_json::from_str(text).ok()?;
        let id = value.get("messageId")?.as_str()?.to_owned();
        i.requests.push(value.clone());
        if !i.answering {
            return None;
        }
        let Some(request) = Request::from_value(&value) else {
            let kind = value.get("$type")?.as_str()?;
            return Some(
                Response::failed("response", &id, &format!("the fake does not answer {kind}"))
                    .to_json(),
            );
        };
        let kind = request.response_kind();
        if let Some(e) = &i.failing {
            return Some(Response::failed(kind, &id, e).to_json());
        }
        if let Request::DataModelOperationBatch { .. } = &request {
            // the operations as sent, with their message ids
            let ops = value["operations"].as_array().cloned().unwrap_or_default();
            // reads inside a batch (task 136) answer as on their own; the rest is applied in order
            let responses = ops
                .iter()
                .map(|op| {
                    let source = op["messageId"].as_str().unwrap_or("");
                    match Request::from_value(op) {
                        Some(r @ (Request::GetSlot { .. } | Request::GetComponent { .. })) => {
                            serde_json::from_str(&i.read(&r, source).to_json())
                                .expect("a response is JSON")
                        }
                        _ => batch::Apply {
                            world: &mut i.world,
                            next_id: &mut i.next_id,
                            gone: &i.gone,
                            refuse: &i.refuse,
                        }
                        .run(std::slice::from_ref(op))
                        .remove(0),
                    }
                })
                .collect();
            i.definitions = None;
            let mut body = Map::new();
            body.insert("responses".into(), Value::Array(responses));
            return Some(Response::ok(kind, &id, body).to_json());
        }
        let r = match &request {
            Request::GetSlot { .. } | Request::GetComponent { .. } => i.read(&request, &id),
            Request::RequestSessionData => Response::ok(kind, &id, i.session.to_body()),
            Request::GetComponentDefinition { component_type } => {
                let defs = i.definitions.get_or_insert_with(|| definitions(&i.world));
                match defs.0.get(component_type).cloned() {
                    Some(d) => {
                        let mut body = Map::new();
                        body.insert("definition".into(), d);
                        Response::ok(kind, &id, body)
                    }
                    None => Response::failed(kind, &id, "Provided type is not a component type"),
                }
            }
            Request::DataModelOperationBatch { .. } => unreachable!("answered above"),
            Request::GetSyncObjectDefinition { sync_object_type } => {
                let defs = i.definitions.get_or_insert_with(|| definitions(&i.world));
                match defs.1.get(sync_object_type).cloned() {
                    Some(d) => {
                        let mut body = Map::new();
                        body.insert("definition".into(), d);
                        Response::ok(kind, &id, body)
                    }
                    None => Response::failed(kind, &id, "Provided type is not a sync object type"),
                }
            }
        };
        Some(r.to_json())
    }
}

fn find_slot<'a>(s: &'a Value, id: &str) -> Option<&'a Value> {
    if s["id"] == id {
        return Some(s);
    }
    s["children"]
        .as_array()?
        .iter()
        .find_map(|c| find_slot(c, id))
}

fn find_component<'a>(s: &'a Value, id: &str) -> Option<&'a Value> {
    s["components"]
        .as_array()
        .and_then(|cs| cs.iter().find(|c| c["id"] == id))
        .or_else(|| {
            s["children"]
                .as_array()?
                .iter()
                .find_map(|c| find_component(c, id))
        })
}

/// A child below the asked depth: id and name only, the rest `null`.
fn reference_slot(s: &Value) -> Value {
    json!({
        "id": s["id"], "isReferenceOnly": true, "parent": null, "position": null, "rotation": null,
        "scale": null, "isActive": null, "isPersistent": null, "name": s["name"], "tag": null,
        "orderOffset": null, "components": null, "children": null,
    })
}

/// The slot as `getSlot` with `depth` and `data` (component data or not) sends it.
fn cut(s: &Value, depth: i32, data: bool) -> Value {
    let mut out = s.clone();
    let Some(obj) = out.as_object_mut() else {
        return out;
    };
    let components: Vec<Value> = s["components"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| {
            if data {
                c.clone()
            } else {
                json!({"id": c["id"], "isReferenceOnly": true, "componentType": c["componentType"],
                    "members": null})
            }
        })
        .collect();
    obj.insert("components".into(), Value::Array(components));
    let children: Vec<Value> = s["children"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| {
            if depth == 0 {
                reference_slot(c)
            } else {
                cut(c, if depth < 0 { -1 } else { depth - 1 }, data)
            }
        })
        .collect();
    obj.insert("children".into(), Value::Array(children));
    out
}

/// A type reference as Resonite writes it in a definition.
fn type_ref(name: &str) -> Value {
    json!({"type": name, "isGenericParameter": false, "genericArguments": null})
}

/// The definitions of every component type in the world, made up from the components' own members (the drive
/// members from [`FAKE_DRIVES`]), and of the sync objects they hold (named `<component type>+<member>`).
fn definitions(world: &Value) -> Definitions {
    let mut components: BTreeMap<String, Map<String, Value>> = BTreeMap::new();
    let mut sync_objects: BTreeMap<String, Map<String, Value>> = BTreeMap::new();
    fn walk(
        s: &Value,
        components: &mut BTreeMap<String, Map<String, Value>>,
        sync_objects: &mut BTreeMap<String, Map<String, Value>>,
    ) {
        for c in s["components"].as_array().into_iter().flatten() {
            let ty = c["componentType"].as_str().unwrap_or("").to_owned();
            let drives: Vec<&str> = FAKE_DRIVES
                .iter()
                .filter(|(t, _)| is_type(&ty, t))
                .map(|(_, p)| *p)
                .collect();
            let mut members = components.remove(&ty).unwrap_or_default();
            for (name, m) in c["members"].as_object().into_iter().flatten() {
                let d = member_definition(&ty, name, name, m, &drives, sync_objects);
                merge(&mut members, name, d);
            }
            components.insert(ty, members);
        }
        for child in s["children"].as_array().into_iter().flatten() {
            walk(child, components, sync_objects);
        }
    }
    walk(world, &mut components, &mut sync_objects);
    let wrap = |m: BTreeMap<String, Map<String, Value>>| {
        m.into_iter()
            .map(|(ty, members)| {
                let d = json!({"type": {"fullTypeName": ty}, "members": members});
                (ty, d)
            })
            .collect()
    };
    (wrap(components), wrap(sync_objects))
}

/// Keeps the definition with more in it (a list with an element definition over one without).
fn merge(members: &mut Map<String, Value>, name: &str, d: Value) {
    let richer = |v: &Value| v.to_string().len();
    if members.get(name).is_none_or(|old| richer(&d) > richer(old)) {
        members.insert(name.to_owned(), d);
    }
}

/// The definition of one member at `path` (`[*]` for elements) of type `owner`.
fn member_definition(
    owner: &str,
    name: &str,
    path: &str,
    m: &Value,
    drives: &[&str],
    sync_objects: &mut BTreeMap<String, Map<String, Value>>,
) -> Value {
    let tag = m["$type"].as_str().unwrap_or("");
    if drives.contains(&path) {
        return json!({"$type": "reference", "type": type_ref("[FrooxEngine]FrooxEngine.FieldDrive<>")});
    }
    match tag {
        "list" => {
            let element = m["elements"].as_array().and_then(|e| e.first()).map(|e| {
                member_definition(owner, name, &format!("{path}[*]"), e, drives, sync_objects)
            });
            let mut d =
                json!({"$type": "list", "type": type_ref("[FrooxEngine]FrooxEngine.SyncList<>")});
            if let Some(e) = element {
                d["elementDefinition"] = e;
            }
            d
        }
        "syncObject" => {
            let ty = format!("{owner}+{}", name.trim_start_matches('_'));
            let mut members = sync_objects.remove(&ty).unwrap_or_default();
            for (n, inner) in m["members"].as_object().into_iter().flatten() {
                let d =
                    member_definition(&ty, n, &format!("{path}.{n}"), inner, drives, sync_objects);
                merge(&mut members, n, d);
            }
            sync_objects.insert(ty.clone(), members);
            json!({"$type": "syncObject", "type": type_ref(&ty)})
        }
        "reference" => {
            json!({"$type": "reference", "type": type_ref("[FrooxEngine]FrooxEngine.SyncRef<>")})
        }
        "empty" => json!({"$type": "empty", "type": type_ref("[FrooxEngine]FrooxEngine.Impulse")}),
        _ => json!({"$type": "field", "type": type_ref("[FrooxEngine]FrooxEngine.Sync<>")}),
    }
}

impl Connector for FakeResonite {
    fn open(&mut self, port: u16, wake: Wake) -> Box<dyn Socket> {
        let mut events = VecDeque::new();
        let (generation, open) = {
            let mut i = self.lock();
            let open = i.on && i.port == port;
            if open {
                i.open_sockets += 1;
                events.push_back(SocketEvent::Opened);
            } else {
                events.push_back(SocketEvent::Closed(Some("connection refused".into())));
            }
            (i.generation, open)
        };
        wake();
        Box::new(FakeSocket {
            fake: self.clone(),
            generation,
            open,
            events,
        })
    }
}

struct FakeSocket {
    fake: FakeResonite,
    generation: u64,
    open: bool,
    events: VecDeque<SocketEvent>,
}

impl FakeSocket {
    /// Closes it when the fake dropped its connections.
    fn check_dropped(&mut self) {
        if self.open && self.fake.lock().generation != self.generation {
            self.close();
            self.events
                .push_back(SocketEvent::Closed(Some("connection reset".into())));
        }
    }

    fn close(&mut self) {
        if self.open {
            self.open = false;
            self.fake.lock().open_sockets -= 1;
        }
    }
}

impl Socket for FakeSocket {
    fn send(&mut self, text: String) {
        self.check_dropped();
        if !self.open {
            return;
        }
        if let Some(answer) = self.fake.answer(&text) {
            self.events.push_back(SocketEvent::Text(answer));
        }
    }

    fn poll(&mut self) -> Option<SocketEvent> {
        self.check_dropped();
        self.events.pop_front()
    }
}

impl Drop for FakeSocket {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::ROOT;

    fn example(name: &str) -> Response {
        let path = format!(
            "{}/tests/fixtures/responses/{name}",
            env!("CARGO_MANIFEST_DIR")
        );
        Response::parse(&std::fs::read_to_string(path).unwrap()).unwrap()
    }

    fn session() -> SessionData {
        SessionData {
            resonite_version: "r".into(),
            resonite_link_version: "l".into(),
            unique_session_id: "s".into(),
        }
    }

    fn ask(fake: &FakeResonite, r: &Request) -> Response {
        Response::parse(&fake.answer(&r.to_json("m")).unwrap()).unwrap()
    }

    #[test]
    fn the_fake_answers_like_the_example_responses() {
        let fake = FakeResonite::new(1, session());
        fake.set_world(fixture_world());
        let mut ours = ask(&fake, &Request::get_slot(ROOT, 0, false));
        let mut root_example = example("getSlot-root-depth0.json");
        assert_eq!(ours.body["data"], root_example.body["data"]);
        let root = root_example.take_slot().unwrap();
        assert!(
            root.children
                .iter()
                .all(|c| c.is_reference_only && !c.name().is_empty())
        );
        assert!(
            root.components
                .iter()
                .all(|c| c.is_reference_only && c.members.is_empty())
        );
        assert_eq!(ours.take_slot().unwrap(), root);
        let user = fake.slot_id("User <noparse=7>Visitor (ID2C00)").unwrap();
        let ours = ask(&fake, &Request::get_slot(&user, -1, false));
        assert_eq!(
            ours.body["data"],
            example("getSlot-user-depth-1-nodata.json").body["data"]
        );
        let ours = ask(
            &fake,
            &Request::GetComponent {
                component_id: "Reso_105".into(),
            },
        );
        assert_eq!(
            ours.body["data"],
            example("getComponent-ramp.json").body["data"]
        );
    }

    #[test]
    fn not_found_answers_have_resonites_shape() {
        let fake = FakeResonite::new(1, session());
        for (r, file) in [
            (
                Request::get_slot("Reso_DEADBEEF00", 0, false),
                "error-slot-not-found.json",
            ),
            (
                Request::GetComponent {
                    component_id: "Reso_DEADBEEF01".into(),
                },
                "error-component-not-found.json",
            ),
        ] {
            let ours = ask(&fake, &r);
            let expected = example(file);
            assert_eq!(
                (&ours.kind, ours.success, &ours.error_info),
                (&expected.kind, expected.success, &expected.error_info)
            );
            assert!(
                crate::queue::LinkError::Failed(ours.error_info.clone()).is_not_found(),
                "{file}"
            );
        }
    }

    #[test]
    fn definitions_mark_the_drive_members() {
        let fake = FakeResonite::new(1, session());
        fake.set_world(fixture_world());
        let mut chain = ask(
            &fake,
            &Request::GetComponentDefinition {
                component_type: "[FrooxEngine]FrooxEngine.DynamicBoneChain".into(),
            },
        );
        let d = chain.take_definition().unwrap();
        let bones = &d["members"]["Bones"];
        assert_eq!(bones["$type"], "list");
        let bone_type = bones["elementDefinition"]["type"]["type"].as_str().unwrap();
        let mut bone = ask(
            &fake,
            &Request::GetSyncObjectDefinition {
                sync_object_type: bone_type.into(),
            },
        );
        let d = bone.take_definition().unwrap();
        assert_eq!(
            d["members"]["_posDrive"]["type"]["type"],
            "[FrooxEngine]FrooxEngine.FieldDrive<>"
        );
        let unknown = ask(
            &fake,
            &Request::GetComponentDefinition {
                component_type: "Nope".into(),
            },
        );
        assert!(!unknown.success);
    }
}
