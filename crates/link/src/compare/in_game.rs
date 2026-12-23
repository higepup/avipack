//! Values as the pages show them next to the app's (task 132), shared by the modules that sync: the in-game value of
//! a field, the app's value of it, their comparison and writing the one into the other.

use avipack_core::resonite::expected::{Typed, Val};

use super::same_value;

/// A field of the config to write into.
pub enum FieldMut<'a> {
    Num(&'a mut f32),
    Bool(&'a mut bool),
    Xyz(&'a mut [f32; 3]),
}

/// A value as the app holds it, to compare with the in-game one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AppValue {
    Num(f64),
    Bool(bool),
    Xyz([f64; 3]),
}

impl AppValue {
    /// The in-game value as the app would hold it; `None` for a value of another shape.
    pub fn of(t: &Typed) -> Option<AppValue> {
        match &t.value {
            Val::Float(f) => Some(AppValue::Num(*f)),
            Val::Int(i) => Some(AppValue::Num(*i as f64)),
            Val::Bool(b) => Some(AppValue::Bool(*b)),
            Val::Floats(v) if v.len() == 3 => Some(AppValue::Xyz([v[0], v[1], v[2]])),
            _ => None,
        }
    }

    pub(crate) fn typed(&self) -> Typed {
        Typed {
            ty: None,
            value: match self {
                AppValue::Num(f) => Val::Float(*f),
                AppValue::Bool(b) => Val::Bool(*b),
                AppValue::Xyz(v) => Val::Floats(v.to_vec()),
            },
        }
    }

    /// Writes this value into a core field of the same shape; true when it changed something.
    pub fn write(&self, into: FieldMut<'_>) -> bool {
        match (self, into) {
            (AppValue::Num(f), FieldMut::Num(v)) => set(v, *f as f32),
            (AppValue::Bool(b), FieldMut::Bool(v)) => set(v, *b),
            (AppValue::Xyz(x), FieldMut::Xyz(v)) => set(v, x.map(|f| f as f32)),
            _ => false,
        }
    }

    /// The app's value of a core field.
    pub fn read(from: &FieldMut<'_>) -> AppValue {
        match from {
            FieldMut::Num(v) => AppValue::Num(f64::from(**v)),
            FieldMut::Bool(v) => AppValue::Bool(**v),
            FieldMut::Xyz(v) => AppValue::Xyz(v.map(f64::from)),
        }
    }
}

fn set<T: PartialEq>(v: &mut T, new: T) -> bool {
    let changed = *v != new;
    *v = new;
    changed
}

/// Whether the in-game value is the app's (the comparison's equality: floats within its tolerance).
pub fn same(world: &Typed, app: &AppValue) -> bool {
    same_value(&app.typed(), world)
}

/// One value of a thing (a chain, a collider) as the world has it.
#[derive(Debug, Clone, PartialEq)]
pub enum InGame {
    Value(Typed),
    /// Something in the world drives it (the user's ProtoFlux): not compared, not taken.
    Driven,
    /// The world's thing has no such member.
    Missing,
}
