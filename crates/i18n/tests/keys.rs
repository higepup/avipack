//! Checks the `.ftl` files against the code:
//! - every key used in code (`.tr("key")` / `.tr_args("key", ...)` / `.tr_count("key", n)` in any `crates/*/src` file) exists in `en`;
//! - every `.ftl` file parses without errors and has no duplicate keys;
//! - every locale has `language-name` and only keys that `en` also has;
//! - no message types the app's display name (it must come from the `{ $app }` variable).

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use avipack_core::identity::DISPLAY_NAME;
use avipack_i18n::{FALLBACK_LANGUAGE, LANGUAGE_NAME_KEY, locale_sources};
use fluent_bundle::FluentResource;
use fluent_bundle::concurrent::FluentBundle;
use fluent_syntax::ast;

/// Calls whose first argument is a translation key.
const CALLS: &[&str] = &[".tr(\"", ".tr_args(\"", ".tr_count(\""];

/// The keys passed as string literals to [`CALLS`] in `source`.
fn keys_used_in(source: &str) -> BTreeSet<String> {
    let mut keys = BTreeSet::new();
    for call in CALLS {
        let mut rest = source;
        while let Some(i) = rest.find(call) {
            rest = &rest[i + call.len()..];
            if let Some(end) = rest.find('"') {
                keys.insert(rest[..end].to_owned());
            }
        }
    }
    keys
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// Every key used in the workspace's source, with the file it was found in.
fn keys_used_in_workspace() -> Vec<(String, PathBuf)> {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = Vec::new();
    for krate in fs::read_dir(&crates).unwrap() {
        let src = krate.unwrap().path().join("src");
        if src.is_dir() {
            rust_files(&src, &mut files);
        }
    }
    assert!(
        !files.is_empty(),
        "no source files found under {}",
        crates.display()
    );
    let mut used = Vec::new();
    for f in files {
        for key in keys_used_in(&fs::read_to_string(&f).unwrap()) {
            used.push((key, f.clone()));
        }
    }
    used
}

/// Message ids of one locale; panics on syntax errors or duplicate ids.
fn message_ids(lang: &str) -> BTreeSet<String> {
    let (_, files) = locale_sources()
        .iter()
        .find(|(id, _)| *id == lang)
        .expect("locale shipped");
    let mut ids = BTreeSet::new();
    for (name, text) in *files {
        let res = FluentResource::try_new((*text).to_owned())
            .unwrap_or_else(|(_, errs)| panic!("{lang}/{name}: syntax errors: {errs:?}"));
        for entry in res.entries() {
            if let ast::Entry::Message(m) = entry {
                assert!(
                    ids.insert(m.id.name.to_owned()),
                    "{lang}: duplicate key {}",
                    m.id.name
                );
            }
        }
    }
    let mut bundle = FluentBundle::new_concurrent(vec![lang.parse().unwrap()]);
    for (name, text) in *files {
        if let Err(errs) = bundle.add_resource(FluentResource::try_new((*text).to_owned()).unwrap())
        {
            panic!("{lang}/{name}: {errs:?}");
        }
    }
    ids
}

#[test]
fn every_key_used_in_code_exists_in_english() {
    let en = message_ids(FALLBACK_LANGUAGE);
    let used = keys_used_in_workspace();
    assert!(
        !used.is_empty(),
        "the key scan found no keys; did the call names change?"
    );
    let missing: Vec<_> = used
        .iter()
        .filter(|(key, _)| !en.contains(key))
        .map(|(key, file)| format!("{key} (used in {})", file.display()))
        .collect();
    assert!(
        missing.is_empty(),
        "keys missing from locales/{FALLBACK_LANGUAGE}: {missing:#?}"
    );
}

#[test]
fn the_scan_finds_a_missing_key() {
    let en = message_ids(FALLBACK_LANGUAGE);
    let used = keys_used_in(r#"ui.label(l.tr("welcome-heading")); l.tr_args("not-in-en", &a);"#);
    assert_eq!(
        used,
        BTreeSet::from(["not-in-en".to_owned(), "welcome-heading".to_owned()])
    );
    assert!(!en.contains("not-in-en"));
}

#[test]
fn every_locale_is_valid_and_a_subset_of_english() {
    let en = message_ids(FALLBACK_LANGUAGE);
    for (lang, _) in locale_sources() {
        let ids = message_ids(lang);
        assert!(
            ids.contains(LANGUAGE_NAME_KEY),
            "{lang}: missing {LANGUAGE_NAME_KEY}"
        );
        let extra: Vec<_> = ids.difference(&en).collect();
        assert!(
            extra.is_empty(),
            "{lang}: keys not in {FALLBACK_LANGUAGE}: {extra:?}"
        );
    }
}

#[test]
fn no_message_types_the_app_name() {
    for (lang, files) in locale_sources() {
        for (name, text) in *files {
            for (n, line) in text.lines().enumerate() {
                let line = line.trim_start();
                if line.starts_with('#') {
                    continue;
                }
                assert!(
                    !line.contains(DISPLAY_NAME),
                    "{lang}/{name}:{}: use {{ $app }} instead of the app name: {line}",
                    n + 1
                );
            }
        }
    }
}

/// A hint (the text on hover) of more than two lines is split into paragraphs or a list (doc/ui/shell.md, hints).
#[test]
fn long_hints_are_structured() {
    let l = avipack_i18n::Localizer::new(FALLBACK_LANGUAGE);
    let mut long = Vec::new();
    for id in message_ids(FALLBACK_LANGUAGE) {
        let hint = ["hint", "tip", "help"]
            .iter()
            .any(|w| id.split('-').any(|p| p == *w));
        if !hint {
            continue;
        }
        let text = l.tr(&id);
        let lines = text.lines().filter(|l| !l.is_empty()).count();
        let longest = text.lines().map(|l| l.chars().count()).max().unwrap_or(0);
        if (lines == 1 && longest > 130) || longest > 240 {
            long.push(format!("{id}: {longest} letters in one line"));
        }
    }
    assert!(long.is_empty(), "{}", long.join("\n"));
}
