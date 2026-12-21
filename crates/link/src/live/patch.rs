//! The targeted re-read (task 136; doc/resonite_link/read.md): when a page starts showing an item with in-game
//! values, only the world components and slots behind it are read again, in one `dataModelOperationBatch` of
//! `getComponent` / `getSlot` (depth 0, no component data) operations ([`PatchReader`], sans-I/O), and replaced in
//! the last read by their ids ([`LiveAvatar::patched`]). The matching (the ids) stays; what no longer fits the read
//! (an id gone, a renamed slot, a reference to something the read does not hold, the wearer away) asks for a full
//! read instead ([`PatchError::Gone`], [`PatchError::Changed`]).

use std::collections::{BTreeSet, HashMap};

use avipack_core::resonite::expected::{Key, Val};
use serde_json::Value;

use super::{
    LiveAvatar, OUTSIDE, Placed, driven_of, keyed_component, member_ids, slot_field_ids,
    slot_fields,
};
use crate::protocol::{Component, Request, Response, Slot};
use crate::queue::LinkError;
use crate::step::{Reader, Step};

/// What a targeted re-read reads: a ResoniteLink id of the last read.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Target {
    /// A slot's own fields (`getSlot` depth 0, no component data).
    Slot(String),
    /// A component with its members (`getComponent`).
    Component(String),
}

impl Target {
    fn operation(&self) -> Value {
        let request = match self {
            Target::Slot(id) => Request::get_slot(id, 0, false),
            Target::Component(id) => Request::GetComponent {
                component_id: id.clone(),
            },
        };
        let mut v = request.to_value("");
        if let Some(o) = v.as_object_mut() {
            o.remove("messageId");
        }
        v
    }
}

/// What a targeted re-read brought back.
#[derive(Clone, Debug, PartialEq)]
pub enum Patch {
    Slot(Slot),
    Component(Component),
}

/// Why a targeted re-read did not update the read.
#[derive(Clone, Debug, PartialEq)]
pub enum PatchError {
    /// An id is gone ("not found"): a full read finds out what changed.
    Gone,
    /// What came back no longer fits the read (a renamed slot, a reference to something it does not hold, the
    /// wearer away): a full read.
    Changed,
    /// The request failed (Resonite's words, a timeout, the connection dropped): the old values stay.
    Failed(String),
}

impl std::fmt::Display for PatchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PatchError::Gone => f.write_str("something the read holds is gone"),
            PatchError::Changed => f.write_str("the avatar changed"),
            PatchError::Failed(e) => f.write_str(e),
        }
    }
}

/// One batch of reads (see the module docs).
#[derive(Debug)]
pub struct PatchReader {
    targets: Vec<Target>,
    sent: bool,
    result: Option<Result<Vec<Patch>, PatchError>>,
}

impl PatchReader {
    /// Reads `targets` (duplicates dropped, the order kept).
    pub fn new(targets: Vec<Target>) -> Self {
        let mut seen = BTreeSet::new();
        let targets = targets
            .into_iter()
            .filter(|t| seen.insert(t.clone()))
            .collect();
        Self {
            targets,
            sent: false,
            result: None,
        }
    }

    pub fn targets(&self) -> &[Target] {
        &self.targets
    }

    pub fn result(&self) -> Option<&Result<Vec<Patch>, PatchError>> {
        self.result.as_ref()
    }

    pub fn into_result(self) -> Option<Result<Vec<Patch>, PatchError>> {
        self.result
    }

    /// Reads the batch's answer: every operation must have answered; one "not found" is [`PatchError::Gone`].
    fn read(&self, answer: Result<Response, LinkError>) -> Result<Vec<Patch>, PatchError> {
        let failed = |e: String| PatchError::Failed(e);
        let response = answer.map_err(|e| failed(e.to_string()))?;
        if !response.success {
            return Err(failed(
                response
                    .error_info
                    .unwrap_or_else(|| "the batch failed".into()),
            ));
        }
        if response.kind != "batchResponse" {
            return Err(failed(format!("not a batch response: {}", response.kind)));
        }
        let prefix = format!("{}-", response.source_message_id.unwrap_or_default());
        let mut out: Vec<Option<Patch>> = vec![None; self.targets.len()];
        let mut gone = false;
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
            let Some(target) = self.targets.get(i) else {
                continue;
            };
            let mut one = Response::parse(&r.to_string()).map_err(failed)?;
            if !one.success {
                let e = LinkError::Failed(one.error_info.clone());
                if e.is_not_found() {
                    gone = true;
                    continue;
                }
                return Err(failed(e.to_string()));
            }
            out[i] = Some(match target {
                Target::Slot(_) => Patch::Slot(one.take_slot().map_err(failed)?),
                Target::Component(_) => Patch::Component(one.take_component().map_err(failed)?),
            });
        }
        if gone {
            return Err(PatchError::Gone);
        }
        out.into_iter()
            .map(|p| p.ok_or_else(|| failed("an operation went unanswered".into())))
            .collect()
    }
}

impl Reader for PatchReader {
    fn next_step(&mut self) -> Step {
        if self.result.is_some() {
            Step::Done
        } else if self.targets.is_empty() {
            self.result = Some(Ok(Vec::new()));
            Step::Done
        } else if self.sent {
            Step::Waiting
        } else {
            self.sent = true;
            Step::Send(Request::DataModelOperationBatch {
                operations: self.targets.iter().map(Target::operation).collect(),
            })
        }
    }

    fn complete(&mut self, answer: Result<Response, LinkError>) {
        self.result = Some(self.read(answer));
    }
}

impl LiveAvatar {
    /// The read with what a targeted re-read brought back put in by id: a slot's own fields, a component's
    /// members (inside the avatar or an outside asset); the driven values marked again. Keys, the matching and
    /// everything else stay.
    pub fn patched(&self, patches: &[Patch]) -> Result<LiveAvatar, PatchError> {
        if self.hints.away {
            // the renderers' materials were put back from the away indicators: only a full read does that
            return Err(PatchError::Changed);
        }
        let mut out = self.clone();
        for p in patches {
            match p {
                Patch::Slot(slot) => out.patch_slot(slot)?,
                Patch::Component(c) => out.patch_component(c)?,
            }
        }
        out.hints.without_drive_info.clear();
        out.driven = driven_of(
            &out.tree,
            &out.drive_paths,
            &mut out.hints.without_drive_info,
        );
        Ok(out)
    }

    fn patch_slot(&mut self, slot: &Slot) -> Result<(), PatchError> {
        let key = self.ids.get(&slot.id).ok_or(PatchError::Changed)?.clone();
        if key.component.is_some() || !key.member.is_empty() {
            return Err(PatchError::Changed);
        }
        let fields = slot_fields(slot);
        let s = self
            .tree
            .slots
            .iter_mut()
            .find(|s| s.path == key.slot)
            .ok_or(PatchError::Changed)?;
        let name = |f: &[(String, avipack_core::resonite::expected::Typed)]| {
            f.iter().find(|(n, _)| n == "Name").map(|(_, t)| t.clone())
        };
        if name(&fields) != name(&s.fields) {
            return Err(PatchError::Changed);
        }
        s.fields = fields;
        slot_field_ids(slot, &key.slot, &mut self.ids);
        Ok(())
    }

    fn patch_component(&mut self, c: &Component) -> Result<(), PatchError> {
        let key = self.ids.get(&c.id).ok_or(PatchError::Changed)?.clone();
        let Some(ck) = key.component.clone().filter(|_| key.member.is_empty()) else {
            return Err(PatchError::Changed);
        };
        if ck.ty != c.component_type {
            return Err(PatchError::Changed);
        }
        let mine = |k: &Key| k.slot == key.slot && k.component.as_ref() == Some(&ck);
        let old = if key.slot.starts_with(OUTSIDE) {
            self.outside
                .iter()
                .find(|o| o.slot == key.slot && o.component.key == ck)
                .map(|o| &o.component)
        } else {
            self.tree
                .slot(&key.slot)
                .and_then(|s| s.components.iter().find(|x| x.key == ck))
        }
        .ok_or(PatchError::Changed)?;
        let dangling_before: BTreeSet<String> = old
            .members
            .iter()
            .filter_map(|(_, t)| match &t.value {
                Val::Dangling(id) => Some(id.clone()),
                _ => None,
            })
            .collect();

        // the member ids anew (a list may have grown or shrunk)
        self.ids.retain(|_, k| !(mine(k) && !k.member.is_empty()));
        let at = |member: &str| Key {
            slot: key.slot.clone(),
            component: Some(ck.clone()),
            member: member.to_owned(),
        };
        let mut new_ids: HashMap<String, Key> = HashMap::new();
        for (name, m) in &c.members {
            member_ids(name, m, &at, &mut new_ids);
        }
        self.ids.extend(new_ids);
        let placed = Placed {
            slot: key.slot.clone(),
            key: ck.clone(),
            component: c,
        };
        let mut unresolved = Vec::new();
        let keyed = keyed_component(&placed, &self.ids, &mut unresolved);
        // a reference to something the read does not hold (a material swapped for one not read): a full read
        if unresolved
            .iter()
            .any(|(_, id)| !dangling_before.contains(id) && !self.hints.not_read.contains(id))
        {
            return Err(PatchError::Changed);
        }
        self.hints.unfollowed.retain(|(k, _)| !mine(k));
        self.hints.unfollowed.extend(
            unresolved
                .into_iter()
                .filter(|(_, id)| !self.hints.not_read.contains(id)),
        );
        if key.slot.starts_with(OUTSIDE) {
            if let Some(o) = self
                .outside
                .iter_mut()
                .find(|o| o.slot == key.slot && o.component.key == ck)
            {
                o.component = keyed;
            }
        } else if let Some(x) = self
            .tree
            .slots
            .iter_mut()
            .find(|s| s.path == key.slot)
            .and_then(|s| s.components.iter_mut().find(|x| x.key == ck))
        {
            *x = keyed;
        }
        Ok(())
    }
}
