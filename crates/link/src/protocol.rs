//! ResoniteLink messages: JSON objects over the WebSocket, each tagged with `$type`.
//!
//! A request carries a `messageId`; its answer carries the same text as `sourceMessageId`, plus `success` and
//! `errorInfo` (a string on failure, `null` on success). A failed answer keeps the request's own response type.
//! Only what the live link uses so far is typed here (task 121: `requestSessionData`); a response keeps the rest
//! of its fields as JSON for the layers above.

use serde_json::{Map, Value};

/// The ResoniteLink version this code was written and checked against. Another version still connects; the
/// app shows a note that something may not work.
pub const CHECKED_LINK_VERSION: &str = "0.13.1.0";

/// A request to Resonite.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Request {
    /// The Resonite and ResoniteLink versions and the session's unique id; answered with `sessionData`.
    RequestSessionData,
}

impl Request {
    /// The request's `$type`.
    pub fn kind(&self) -> &'static str {
        match self {
            Request::RequestSessionData => "requestSessionData",
        }
    }

    /// The request as the JSON text sent on the socket, with `message_id` as its `messageId`.
    pub fn to_json(&self, message_id: &str) -> String {
        let mut obj = Map::new();
        obj.insert("$type".into(), Value::from(self.kind()));
        obj.insert("messageId".into(), Value::from(message_id));
        Value::Object(obj).to_string()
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
        let back = Response::parse(&r.to_json()).unwrap();
        assert_eq!(back, r);
        assert_eq!(SessionData::from_response(&back).unwrap(), s);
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
