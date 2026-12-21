//! UI translations with Fluent.
//!
//! Every visible string comes from `locales/<lang>/*.ftl` (embedded at build time, see `build.rs`).
//! English (`en`) is the fallback for strings a language doesn't have. The language can be switched at runtime
//! with [`Localizer::set_language`].
//!
//! Rules (see doc/ui/shell.md, language):
//! - call [`Localizer::tr`] / [`Localizer::tr_args`] with the key as a string literal, so the key test
//!   (`tests/keys.rs`) can find it in the source;
//! - the app's name is never typed into a `.ftl` file: every message gets it as the `{ $app }` variable,
//!   taken from [`avipack_core::identity::DISPLAY_NAME`].

use avipack_core::identity;
use fluent_bundle::concurrent::FluentBundle;
use fluent_bundle::{FluentResource, FluentValue};
use unic_langid::LanguageIdentifier;

pub use fluent_bundle::FluentArgs;

mod embedded {
    include!(concat!(env!("OUT_DIR"), "/locales.rs"));
}

/// Language used when a string or a whole language is missing.
pub const FALLBACK_LANGUAGE: &str = "en";

/// Name of the Fluent variable that holds the app's display name.
pub const APP_NAME_VARIABLE: &str = "app";

/// Key every locale must have: the language's own name, shown in the language picker.
pub const LANGUAGE_NAME_KEY: &str = "language-name";

/// The embedded `.ftl` sources: `(language id, [(file name, file text)])`.
pub fn locale_sources() -> &'static [(&'static str, &'static [(&'static str, &'static str)])] {
    embedded::LOCALES
}

/// A language the app ships.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Language {
    /// Language id, e.g. `en`.
    pub id: String,
    /// The language's name in that language, e.g. `English`.
    pub name: String,
}

/// Every language the app ships, sorted by id.
pub fn available_languages() -> Vec<Language> {
    locale_sources()
        .iter()
        .map(|(id, _)| {
            let bundle = build_bundle(id);
            let name =
                format_in(&bundle, LANGUAGE_NAME_KEY, None).unwrap_or_else(|| (*id).to_owned());
            Language {
                id: (*id).to_owned(),
                name,
            }
        })
        .collect()
}

/// Looks up UI strings in the current language, falling back to English.
pub struct Localizer {
    language: String,
    bundle: FluentBundle<FluentResource>,
    fallback: FluentBundle<FluentResource>,
}

impl Localizer {
    /// A localizer for `language`; an unknown language falls back to English.
    pub fn new(language: &str) -> Self {
        let mut l = Self {
            language: FALLBACK_LANGUAGE.to_owned(),
            bundle: build_bundle(FALLBACK_LANGUAGE),
            fallback: build_bundle(FALLBACK_LANGUAGE),
        };
        l.set_language(language);
        l
    }

    /// The current language id.
    pub fn language(&self) -> &str {
        &self.language
    }

    /// Switches the language at runtime. Returns false (and keeps the current one) if it isn't shipped.
    pub fn set_language(&mut self, language: &str) -> bool {
        if !locale_sources().iter().any(|(id, _)| *id == language) {
            return false;
        }
        if language != self.language {
            self.bundle = build_bundle(language);
            self.language = language.to_owned();
        }
        true
    }

    /// The string for `key`. A key missing from every language returns the key itself.
    pub fn tr(&self, key: &str) -> String {
        self.tr_args(key, &FluentArgs::new())
    }

    /// The string for `key` with Fluent arguments (the `app` variable is always added).
    pub fn tr_args(&self, key: &str, args: &FluentArgs) -> String {
        format_in(&self.bundle, key, Some(args))
            .or_else(|| format_in(&self.fallback, key, Some(args)))
            .unwrap_or_else(|| key.to_owned())
    }

    /// Whether `key` exists in the current language or the fallback.
    pub fn has(&self, key: &str) -> bool {
        self.bundle.has_message(key) || self.fallback.has_message(key)
    }
}

fn build_bundle(language: &str) -> FluentBundle<FluentResource> {
    let id: LanguageIdentifier = language.parse().unwrap_or_default();
    let mut bundle = FluentBundle::new_concurrent(vec![id]);
    // egui renders the Unicode isolation marks Fluent puts around variables as boxes.
    bundle.set_use_isolating(false);
    let files = locale_sources()
        .iter()
        .find(|(id, _)| *id == language)
        .map(|(_, files)| *files)
        .unwrap_or_default();
    for (_, text) in files {
        // A file with syntax errors still yields its valid messages; tests/keys.rs fails on any error.
        let res = FluentResource::try_new((*text).to_owned()).unwrap_or_else(|(res, _)| res);
        bundle.add_resource_overriding(res);
    }
    bundle
}

fn format_in(
    bundle: &FluentBundle<FluentResource>,
    key: &str,
    args: Option<&FluentArgs>,
) -> Option<String> {
    let pattern = bundle.get_message(key)?.value()?;
    let mut all = FluentArgs::new();
    all.set(APP_NAME_VARIABLE, FluentValue::from(identity::DISPLAY_NAME));
    if let Some(args) = args {
        for (k, v) in args.iter() {
            all.set(k.to_owned(), v.clone());
        }
    }
    let mut errors = Vec::new();
    Some(
        bundle
            .format_pattern(pattern, Some(&all), &mut errors)
            .into_owned(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_is_shipped_and_named() {
        let langs = available_languages();
        assert!(
            langs
                .iter()
                .any(|l| l.id == FALLBACK_LANGUAGE && l.name == "English")
        );
    }

    #[test]
    fn app_name_comes_from_identity() {
        let l = Localizer::new(FALLBACK_LANGUAGE);
        assert!(l.tr("welcome-heading").contains(identity::DISPLAY_NAME));
    }

    #[test]
    fn unknown_language_and_key_fall_back() {
        let mut l = Localizer::new("xx-unknown");
        assert_eq!(l.language(), FALLBACK_LANGUAGE);
        assert!(!l.set_language("xx-unknown"));
        assert!(l.set_language(FALLBACK_LANGUAGE));
        // Not a literal, so the key test (tests/keys.rs) doesn't count it as a key used in code.
        let missing = "no-such-key";
        assert_eq!(l.tr(missing), missing);
        assert!(!l.has(missing));
    }
}
