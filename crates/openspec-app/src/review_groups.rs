//! The review file groups (`pull-request-viewer`: *Review File Groups*): per
//! repository, an ordered list of named groups, each a list of patterns,
//! that the Files navigator of that repository's pull requests sets apart
//! from the rest of its tree, tests above all. A repository is the one a
//! pull request targets, named `provider/owner/repo` in lower case
//! ([`repository_key`]), whether or not a workspace of it is registered. A
//! repository has no groups until the reader stores some, and no list ships
//! with SpecForge.
//!
//! A group's patterns are skip patterns in everything but what they do: the
//! same globs and regular expressions, matched against the same paths
//! ([`crate::review_skip`]). A file belongs to the first group of the list
//! with a pattern that matches it:
//!
//! group(f) = the first g ∈ G such that ∃ p ∈ patterns(g): matches(p, f)
//!
//! Grouping is presentation alone: it changes no review state and no count.
//!
//! [`validate`] is the setter's rule. [`GroupRule::compile`] is the reader's:
//! it leaves out each group whose name a list would not be accepted with, and
//! each such pattern of the others, so a hand-edited settings file degrades
//! rather than failing.

use serde::{Deserialize, Serialize};

use crate::events::{PullRequestProvider, ReviewFileGroupsChangedPayload};
use crate::pull_request_detail::PullRequestReference;
use crate::review_skip::SkipRule;

/// The most groups a list holds.
pub const MAX_GROUPS: usize = 16;

/// The longest a group's name is once its surrounding whitespace is removed,
/// in characters.
pub const MAX_NAME_CHARS: usize = 40;

/// The name the navigator gives the files the skip patterns match, which no
/// group may take, in any case.
const RESERVED_NAME: &str = "skipped";

// ---- the wire ----
//
// Camel case on the wire and hand-mirrored in `src/types.ts`;
// `tests/wire_shape.rs` pins the keys.

/// One group: its name and the patterns that put a file in it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewFileGroup {
    pub name: String,
    #[serde(default)]
    pub patterns: Vec<String>,
}

/// What a list of groups would not be accepted with, and why: a group's
/// name, or one of its patterns.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupError {
    /// The group's place in the list, counted from zero.
    pub group: usize,
    /// The pattern's place in the group, counted from zero; `None` when the
    /// group's name is what is refused.
    pub pattern: Option<usize>,
    /// Why, in the words the Settings view shows on its field.
    pub reason: String,
}

/// One repository's groups, as `get_review_file_groups` answers them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepositoryFileGroups {
    /// The repository, as the settings file names it.
    pub repository: String,
    /// Its stored list.
    pub groups: Vec<ReviewFileGroup>,
    /// Each name and pattern of the stored list that a list would not be
    /// accepted with, and why. Only a hand-edited settings file holds one.
    pub errors: Vec<GroupError>,
}

/// What `get_review_file_groups` answers: every repository with stored
/// groups, by its name; none until the reader stores some.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewFileGroups {
    pub repositories: Vec<RepositoryFileGroups>,
}

/// What `set_review_file_groups` answers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum FileGroupsOutcome {
    /// The list was stored, the empty one included: the list now stored,
    /// which the command also emits as `review-file-groups-changed`.
    Stored(ReviewFileGroupsChangedPayload),
    /// The list was not accepted, so nothing was stored: everything refused,
    /// and why.
    Refused { refused: Vec<GroupError> },
}

// ---- repositories ----

/// The longest a repository's name is, in bytes.
const MAX_REPOSITORY_BYTES: usize = 300;

/// The name of the repository `reference`'s pull request targets:
/// `provider/owner/repo`, in lower case, as [`PullRequestReference::key`]
/// folds it.
pub fn repository_key(reference: &PullRequestReference) -> String {
    let provider = match reference.provider {
        PullRequestProvider::Bitbucket => "bitbucket",
        PullRequestProvider::Github => "github",
    };
    format!(
        "{provider}/{}/{}",
        reference.owner.to_ascii_lowercase(),
        reference.repo.to_ascii_lowercase()
    )
}

/// `written` as a repository's name, in lower case and without its
/// surrounding whitespace: a provider, an owner and a repository, none
/// empty and none holding whitespace. Else why it names none.
pub fn parse_repository(written: &str) -> Result<String, String> {
    let name = written.trim().to_ascii_lowercase();
    let parts: Vec<&str> = name.split('/').collect();
    let named = parts.len() == 3
        && matches!(parts[0], "bitbucket" | "github")
        && parts
            .iter()
            .all(|part| !part.is_empty() && !part.contains(char::is_whitespace));
    if !named || name.len() > MAX_REPOSITORY_BYTES {
        return Err(format!(
            "{written:?} names no repository: expected github/owner/repo or bitbucket/owner/repo"
        ));
    }
    Ok(name)
}

// ---- matching ----

/// Why a list would not be accepted with `written` as the name of its
/// `index`th group, counted from zero, given the names `taken` before it,
/// each lowercased: past the 16th group, empty, longer than 40 characters,
/// the navigator's own "Skipped", or a name an earlier group has, in any
/// case.
fn name_error(index: usize, written: &str, taken: &[String]) -> Option<String> {
    if index >= MAX_GROUPS {
        return Some(format!("a list holds at most {MAX_GROUPS} groups"));
    }
    let name = written.trim();
    if name.is_empty() {
        return Some("the name is empty".to_string());
    }
    if name.chars().count() > MAX_NAME_CHARS {
        return Some(format!(
            "a name is at most {MAX_NAME_CHARS} characters long"
        ));
    }
    let folded = name.to_lowercase();
    if folded == RESERVED_NAME {
        return Some("this name belongs to the files the skip patterns match".to_string());
    }
    if taken.contains(&folded) {
        return Some("another group has this name".to_string());
    }
    None
}

/// The compiled groups, in list order.
#[derive(Debug, Clone, Default)]
pub struct GroupRule {
    /// Each accepted group's name, without its surrounding whitespace,
    /// beside the rule of its accepted patterns.
    groups: Vec<(String, SkipRule)>,
}

impl GroupRule {
    /// Compiles `groups`: the rule of every group whose name a list would be
    /// accepted with, holding each of its patterns a list would be accepted
    /// with, and why each other name and pattern would not be.
    pub fn compile(groups: &[ReviewFileGroup]) -> (Self, Vec<GroupError>) {
        let mut compiled = Vec::new();
        let mut errors = Vec::new();
        let mut taken: Vec<String> = Vec::new();
        for (index, group) in groups.iter().enumerate() {
            let (rule, refused) = SkipRule::compile(&group.patterns);
            let named = name_error(index, &group.name, &taken);
            if let Some(reason) = named {
                errors.push(GroupError {
                    group: index,
                    pattern: None,
                    reason,
                });
            } else {
                let name = group.name.trim().to_string();
                taken.push(name.to_lowercase());
                compiled.push((name, rule));
            }
            errors.extend(refused.into_iter().map(|error| GroupError {
                group: index,
                pattern: Some(error.index),
                reason: error.reason,
            }));
        }
        (Self { groups: compiled }, errors)
    }

    /// The name of the first group with a pattern that matches any of
    /// `paths`.
    pub fn first_match(&self, paths: &[&str]) -> Option<&str> {
        self.groups
            .iter()
            .find(|(_, rule)| rule.first_match(paths).is_some())
            .map(|(name, _)| name.as_str())
    }

    /// The accepted groups' names, in list order.
    pub fn names(&self) -> Vec<String> {
        self.groups.iter().map(|(name, _)| name.clone()).collect()
    }
}

/// The list as it is stored, each name and pattern without its surrounding
/// whitespace, when a list is accepted with every one of them; else
/// everything it is not accepted with, and why. A group without patterns is
/// accepted, and holds no file; the empty list is accepted, and groups
/// nothing.
pub fn validate(groups: &[ReviewFileGroup]) -> Result<Vec<ReviewFileGroup>, Vec<GroupError>> {
    let (_, errors) = GroupRule::compile(groups);
    if errors.is_empty() {
        Ok(groups
            .iter()
            .map(|group| ReviewFileGroup {
                name: group.name.trim().to_string(),
                patterns: group
                    .patterns
                    .iter()
                    .map(|pattern| pattern.trim().to_string())
                    .collect(),
            })
            .collect())
    } else {
        Err(errors)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn group(name: &str, patterns: &[&str]) -> ReviewFileGroup {
        ReviewFileGroup {
            name: name.to_string(),
            patterns: patterns.iter().map(|pattern| pattern.to_string()).collect(),
        }
    }

    fn name_refused(index: usize, reason: &str) -> GroupError {
        GroupError {
            group: index,
            pattern: None,
            reason: reason.to_string(),
        }
    }

    #[test]
    fn a_file_belongs_to_the_first_group_that_matches_it() {
        let (rule, errors) = GroupRule::compile(&[
            group(" Tests ", &["**/tests/**", "*.test.ts"]),
            group("Docs", &["*.md", "**/tests/README.md"]),
            group("Empty", &[]),
        ]);
        assert_eq!(errors, []);
        assert_eq!(rule.names(), ["Tests", "Docs", "Empty"]);
        assert_eq!(rule.first_match(&["src/tests/a.rs"]), Some("Tests"));
        assert_eq!(rule.first_match(&["src/app.test.ts"]), Some("Tests"));
        assert_eq!(rule.first_match(&["src/tests/README.md"]), Some("Tests"));
        assert_eq!(rule.first_match(&["README.md"]), Some("Docs"));
        assert_eq!(rule.first_match(&["src/app.ts"]), None);
        // A moved file is matched by either of its paths.
        assert_eq!(rule.first_match(&["src/app.ts", "old.md"]), Some("Docs"));
        assert_eq!(GroupRule::default().first_match(&["README.md"]), None);
        assert_eq!(GroupRule::default().names(), Vec::<String>::new());
    }

    #[test]
    fn a_name_is_refused_when_empty_too_long_reserved_or_taken() {
        let long = "n".repeat(MAX_NAME_CHARS + 1);
        // Forty characters of more than one byte each are still forty.
        let longest = "é".repeat(MAX_NAME_CHARS);
        let listed = [
            group("Tests", &["*.test.ts"]),
            group("  ", &[]),
            group(&long, &[]),
            group(&longest, &[]),
            group(" SKIPPED ", &[]),
            group("tests", &["*.spec.ts"]),
        ];
        let (rule, errors) = GroupRule::compile(&listed);
        assert_eq!(
            errors,
            [
                name_refused(1, "the name is empty"),
                name_refused(2, "a name is at most 40 characters long"),
                name_refused(4, "this name belongs to the files the skip patterns match"),
                name_refused(5, "another group has this name"),
            ]
        );
        // A refused group matches nothing, and takes no name.
        assert_eq!(rule.names(), ["Tests".to_string(), longest]);
        assert_eq!(rule.first_match(&["a.spec.ts"]), None);
        assert_eq!(validate(&listed), Err(errors));
    }

    #[test]
    fn a_refused_name_is_not_taken_by_it() {
        // The second "Skipped" is refused as reserved, never as taken.
        let (_, errors) = GroupRule::compile(&[group("Skipped", &[]), group("skipped", &[])]);
        let reserved = "this name belongs to the files the skip patterns match";
        assert_eq!(
            errors,
            [name_refused(0, reserved), name_refused(1, reserved)]
        );
    }

    #[test]
    fn a_list_holds_at_most_sixteen_groups() {
        let named = |count: usize| -> Vec<ReviewFileGroup> {
            (0..count).map(|n| group(&format!("g{n}"), &[])).collect()
        };
        assert_eq!(GroupRule::compile(&named(MAX_GROUPS)).1, []);
        let (rule, errors) = GroupRule::compile(&named(MAX_GROUPS + 1));
        assert_eq!(
            errors,
            [name_refused(MAX_GROUPS, "a list holds at most 16 groups")]
        );
        assert_eq!(rule.names().len(), MAX_GROUPS);
    }

    #[test]
    fn a_refused_pattern_is_named_by_its_group_and_place_and_the_rest_still_match() {
        let listed = [
            group("Tests", &["*.test.ts"]),
            group("Docs", &["*.md", "/(unclosed/", "/docs/**"]),
        ];
        let (rule, errors) = GroupRule::compile(&listed);
        assert_eq!(
            errors,
            [
                GroupError {
                    group: 1,
                    pattern: Some(1),
                    reason: "the regular expression does not compile: unclosed group".to_string(),
                },
                GroupError {
                    group: 1,
                    pattern: Some(2),
                    reason: "a glob cannot start with a slash, since paths are relative to the \
                             repository root"
                        .to_string(),
                },
            ]
        );
        assert_eq!(rule.first_match(&["README.md"]), Some("Docs"));
        assert_eq!(validate(&listed), Err(errors));
        // A refused name's patterns are reported as well.
        let (_, both) = GroupRule::compile(&[group("", &["/(x/"])]);
        assert_eq!(both.len(), 2);
        assert_eq!((both[0].pattern, both[1].pattern), (None, Some(0)));
    }

    #[test]
    fn an_accepted_list_is_stored_trimmed() {
        assert_eq!(
            validate(&[
                group(" Tests ", &[" *.test.ts ", "**/tests/**"]),
                group("Docs", &[])
            ]),
            Ok(vec![
                group("Tests", &["*.test.ts", "**/tests/**"]),
                group("Docs", &[]),
            ])
        );
        assert_eq!(validate(&[]), Ok(Vec::new()));
    }

    #[test]
    fn a_repository_is_named_by_its_provider_owner_and_name_in_lower_case() {
        let reference = |provider| PullRequestReference {
            provider,
            owner: "Acme".to_string(),
            repo: "API".to_string(),
            number: 7,
        };
        assert_eq!(
            repository_key(&reference(PullRequestProvider::Github)),
            "github/acme/api"
        );
        assert_eq!(
            repository_key(&reference(PullRequestProvider::Bitbucket)),
            "bitbucket/acme/api"
        );
        assert_eq!(
            parse_repository("  GitHub/Acme/API "),
            Ok("github/acme/api".to_string())
        );
        assert_eq!(
            parse_repository("bitbucket/acme/api"),
            Ok("bitbucket/acme/api".to_string())
        );
        for refused in [
            "",
            "acme/api",
            "gitlab/acme/api",
            "github/acme",
            "github//api",
            "github/acme/",
            "github/acme/api/extra",
            "github/ac me/api",
        ] {
            let error = parse_repository(refused).unwrap_err();
            assert!(error.contains("names no repository"), "{refused}: {error}");
        }
        // A name is at most 300 bytes long.
        let fits = format!("github/acme/{}", "r".repeat(MAX_REPOSITORY_BYTES - 12));
        assert_eq!(fits.len(), MAX_REPOSITORY_BYTES);
        assert_eq!(parse_repository(&fits), Ok(fits.clone()));
        assert!(parse_repository(&format!("{fits}r")).is_err());
    }

    #[test]
    fn a_group_reads_from_a_settings_file_without_its_patterns() {
        let read: ReviewFileGroup = serde_json::from_str(r#"{"name":"Tests"}"#).unwrap();
        assert_eq!(read, group("Tests", &[]));
    }
}
