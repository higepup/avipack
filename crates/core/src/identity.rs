//! The app's identity: the one place that holds the app's name.
//!
//! Everything name-related (window title, storage folders, Unity folder, Resonite slot names, package file
//! names, the `app` variable in the `.ftl` strings, the updater's GitHub repo) is derived from these values.
//! To rename the app, change the constants here and add the old identifier to [`PREVIOUS_IDENTIFIERS`].
//!
//! Never derived from the name (see doc/distribution.md): Unity GUIDs, project ids, config keys.
//! Otherwise a rename would make reimports duplicate assets instead of overwriting them.
//!
//! Cargo package / binary names live in `Cargo.toml` and can't read these constants; they are renamed by hand.

/// Name shown to the user (window title, Unity folder, Resonite slot names, translations).
pub const DISPLAY_NAME: &str = "Avipack";

/// Lowercase machine name (storage folder names, file names). ASCII letters, digits and `-` only.
pub const IDENTIFIER: &str = "avipack";

/// Organisation part of the bundle id (`<org>.<identifier>`), also the `directories` crate organisation.
///
/// PLACEHOLDER: the organisation is not decided yet (see doc/storage.md). Decide it before the first public
/// release, since changing it later moves the macOS storage folders.
pub const ORGANIZATION: &str = "org-undecided";

/// Link to the GitHub repository the updater reads releases from. The owner and repo are taken from it
/// ([`github_owner`], [`github_repo`]).
pub const GITHUB_URL: &str = "https://github.com/higepup/avipack";

/// Identifiers the app had before a rename, newest first. Their storage folders are moved once on start.
pub const PREVIOUS_IDENTIFIERS: &[&str] = &[];

/// Reverse-DNS bundle id, `<org>.<identifier>` (macOS bundle, storage folders).
pub fn bundle_id() -> String {
    format!("{ORGANIZATION}.{IDENTIFIER}")
}

/// `owner/repo` of the GitHub repository, from [`GITHUB_URL`].
pub fn github_repo_slug() -> &'static str {
    GITHUB_URL
        .strip_prefix("https://github.com/")
        .expect("GITHUB_URL starts with https://github.com/")
        .trim_end_matches('/')
}

/// Owner of the GitHub repository, from [`GITHUB_URL`].
pub fn github_owner() -> &'static str {
    github_repo_slug()
        .split_once('/')
        .expect("GITHUB_URL names owner/repo")
        .0
}

/// Name of the GitHub repository, from [`GITHUB_URL`].
pub fn github_repo() -> &'static str {
    github_repo_slug()
        .split_once('/')
        .expect("GITHUB_URL names owner/repo")
        .1
}

/// Title of the main window.
pub fn window_title() -> String {
    DISPLAY_NAME.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifier_is_a_safe_file_name() {
        assert!(!IDENTIFIER.is_empty());
        assert!(
            IDENTIFIER
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'),
            "identifier must be lowercase ASCII, digits or '-': {IDENTIFIER}"
        );
        assert!(!PREVIOUS_IDENTIFIERS.contains(&IDENTIFIER));
    }

    #[test]
    fn derived_values_follow_the_constants() {
        assert_eq!(bundle_id(), format!("{ORGANIZATION}.{IDENTIFIER}"));
        assert_eq!(
            github_repo_slug(),
            format!("{}/{}", github_owner(), github_repo())
        );
        assert_eq!(github_repo(), IDENTIFIER);
        assert!(!github_owner().is_empty() && !github_owner().contains('/'));
        assert!(window_title().contains(DISPLAY_NAME));
    }
}
