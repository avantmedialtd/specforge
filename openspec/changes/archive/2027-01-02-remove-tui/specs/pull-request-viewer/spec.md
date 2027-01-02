## MODIFIED Requirements

### Requirement: Review Skip Patterns

SpecForge SHALL keep one list of **skip patterns** as an application setting. The list is shared by every pull request of both providers and names the files a reader does not intend to review (see *Review Progress* for the state it gives them).

**Syntax.** Each pattern SHALL be one of the following:
- **A regular expression**, written between slashes: a pattern of at least three characters that starts and ends with `/`. What lies between the slashes SHALL be read in the syntax of the Rust `regex` crate. It SHALL match a path when it matches anywhere in it, and `^` anchors it at the repository root.
- **A glob**: any other pattern.
  - `*` matches any run of characters within one path segment, and `?` one such character.
  - `**` matches any number of whole segments, none included.
  - `[…]` matches one character of a class, and `{a,b}` either alternative.
  - A glob containing `/` SHALL match a path when it matches the whole path, from the repository root.
  - A glob without `/` SHALL match when it matches the path's last segment, the file's name, wherever the file is.

Matching SHALL be case-sensitive. A path is the file's path in the pull request as its provider gives it, with `/` between segments and no leading `/`. A file SHALL be matched by its new path and, when it was renamed or deleted, by its old path too, so moving a test file does not bring it into the review:

$$\text{match}(f) = \text{the first } p \in P \text{ such that } \exists\, q \in \text{paths}(f):\ \text{matches}(p, q)$$

where $$P$$ is the list in its order. The pattern a file's progress names is $$\text{match}(f)$$, as written in the list.

**Accepted values.** A list SHALL be accepted only when all of these hold:
- it holds at most 64 patterns;
- each pattern, once surrounding whitespace is removed, is non-empty and at most 256 bytes long;
- each pattern compiles;
- no glob starts with `/`, since paths are relative to the repository root.

The empty list SHALL be accepted, and skips nothing. A list that is not accepted SHALL NOT be stored, and the refusal SHALL name every refused pattern and why. Each pattern SHALL be stored without its surrounding whitespace.

$$\text{accepted}(P) \iff |P| \le 64 \;\wedge\; \forall p \in P:\ 1 \le |\text{trim}(p)| \le 256 \;\wedge\; \text{compiles}(p)$$

**Empty by default.** Until the reader stores a list, the list SHALL be empty and no file SHALL be skipped. A settings file written before skip patterns existed SHALL read as holding the empty list, so upgrading changes no pull request's view.

**Patterns that would not be accepted.** A settings file edited by hand may hold a pattern that would not be accepted. Matching SHALL ignore that pattern and apply the others, and the Settings view SHALL report it on its field.

**Commands.**
- `get_review_skip_patterns` SHALL answer the stored list, and each stored pattern that does not compile, with why.
- `set_review_skip_patterns(patterns)` SHALL store a list, the empty one included.
- Both SHALL be served on both transports, since the patterns are local state of the person using SpecForge.

**Notifying.** Each stored list SHALL raise `review-skip-patterns-changed` carrying the list now stored. It SHALL be emitted directly by the setting command on both transports, as `commit-history-enabled-changed` is. The desktop application SHALL send it to every window and the web transport's event stream to every tab. Every pull-request view SHALL read its review progress again on it, and an open Settings view SHALL show the new list without being reopened.

**In Settings.** The Integrations group SHALL present the patterns as one settings row, "Skip in review", after the pull-request cards. The row SHALL be shown while at least one pull-request integration is on, and nothing SHALL stand in for it while both are off. Its description SHALL say that files whose path matches are collapsed in a pull request and left out of its viewed count, that a pattern without `/` matches the file's name, and that `/…/` is a regular expression. The row's controls:
- **One field per pattern**, single-line, each with a control that removes that pattern.
- **An empty field** after them, which adds a pattern. While the list is empty, this field alone SHALL be shown, and its placeholder SHALL suggest `**/tests/**`.

Each field SHALL persist as the *Settings Persist by One Rule* requirement in the `settings-view` capability says for a free-text field. Committing an edited or added pattern SHALL store the whole list with it. Committing a field emptied of its pattern SHALL remove that pattern. A pattern that is not accepted SHALL be reported on its own field, and nothing SHALL be stored. Removing a pattern SHALL persist when activated.

#### Scenario: The list starts empty

- **WHEN** the settings file was written before skip patterns existed
- **THEN** `get_review_skip_patterns` answers the empty list
- **AND** no file of any pull request is skipped
- **AND** the "Skip in review" row shows only the empty field, suggesting `**/tests/**`

#### Scenario: A glob without a slash matches the file's name anywhere

- **WHEN** the list holds `*_test.go` and a pull request changes `pkg/api/server_test.go`
- **THEN** that file matches `*_test.go`

#### Scenario: A glob with a slash matches from the root

- **WHEN** the list holds only `tests/**` and a pull request changes `tests/parse.rs` and `crates/core/tests/parse.rs`
- **THEN** `tests/parse.rs` matches and `crates/core/tests/parse.rs` does not

#### Scenario: A star stays within its segment

- **WHEN** the list holds only `src/*.test.ts` and a pull request changes `src/ui/button.test.ts`
- **THEN** that file does not match

#### Scenario: A regular expression is searched in the path

- **WHEN** the list holds `/(^|/)fixtures?//` and a pull request changes `spec/fixtures/user.json`
- **THEN** that file matches the pattern `/(^|/)fixtures?//`

#### Scenario: The first matching pattern is named

- **WHEN** the list holds `**/tests/**` and then `*.rs`, and a pull request changes `crates/core/tests/parse.rs`
- **THEN** the file's progress names `**/tests/**`

#### Scenario: A renamed test file is still matched

- **WHEN** the list holds `**/tests/**` and a pull request renames `tests/parse.rs` to `checks/parse.rs`
- **THEN** that file matches `**/tests/**`

#### Scenario: Matching is case-sensitive

- **WHEN** the list holds `**/tests/**` and a pull request changes `Tests/Parse.rs`
- **THEN** that file does not match

#### Scenario: A pattern that does not compile is refused on its field

- **WHEN** the reader commits `/(unclosed/` as a new pattern
- **THEN** nothing is stored
- **AND** that field reports that the regular expression does not compile
- **AND** the stored list remains in effect

#### Scenario: A glob with a leading slash is refused

- **WHEN** `set_review_skip_patterns` is sent a list holding `/build/**`
- **THEN** it is refused, naming `/build/**`, and nothing is stored

#### Scenario: Too many patterns are refused

- **WHEN** `set_review_skip_patterns` is sent a list of 65 patterns
- **THEN** it is refused and nothing is stored

#### Scenario: An empty list skips nothing

- **WHEN** the reader removes every pattern
- **THEN** the empty list is stored
- **AND** no file of any pull request is skipped

#### Scenario: A change reaches every open pull request

- **WHEN** a pull request that changes `docs/guide.md` is open in a pull-request window and the reader adds `docs/**` in the Settings view of the main window
- **THEN** the window receives `review-skip-patterns-changed`, reads its review progress again, and shows `docs/guide.md` skipped with its section collapsed

#### Scenario: A hand-edited pattern that does not compile is ignored

- **WHEN** the settings file holds the list `/(unclosed/` and `**/tests/**`
- **THEN** files under a `tests` directory are skipped
- **AND** the Settings view reports `/(unclosed/` on its field

#### Scenario: No row while both integrations are off

- **WHEN** both pull-request integrations are off and the reader opens the Integrations group
- **THEN** no "Skip in review" row is shown and nothing stands in for it

#### Scenario: The browser skin edits the patterns

- **WHEN** the browser skin sends `set_review_skip_patterns` with an accepted list
- **THEN** the web transport dispatches it, the list is stored, and every tab receives `review-skip-patterns-changed`

## REMOVED Requirements

### Requirement: The Terminal Frontend Has No Pull-Request View

**Reason**: The terminal UI is removed.

**Migration**: None. Desktop and browser behaviour does not change.
