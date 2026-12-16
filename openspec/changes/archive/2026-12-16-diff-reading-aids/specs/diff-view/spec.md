## MODIFIED Requirements

### Requirement: Host-Selected File Visibility

A host SHALL be able to select one visible file without replacing the diff model. Other file sections SHALL be hidden from layout, focus and assistive technology while retaining their state. A file's section SHALL be built the first time the file is selected or revealed, and SHALL then stay built for as long as the model holds that file, a new model included, so a file never shown costs nothing and a file shown once keeps its state, unsent text included, across a re-read. Navigator activation and explicit reveals SHALL select their target before positioning it. Hidden files SHALL start no automatic preview work. Without host selection, all sections and scroll-driven navigation SHALL behave as before.

#### Scenario: Visibility does not reset the model
- **WHEN** the host selects another file of the same model and then returns
- **THEN** loaded diffs, image reads, collapse, shown hunks and mounted editor content are retained
- **AND** hidden file sections cannot be tabbed into and start no automatic reads

#### Scenario: Non-selected automatic results arrive
- **WHEN** a read started on the formerly selected file finishes after selection moves
- **THEN** its result is retained for that model without moving the current file or its reading position

#### Scenario: Host selection is absent
- **WHEN** commit detail renders the shared diff without a selected file
- **THEN** every section remains visible and scrolling updates the navigator's current-file marker

#### Scenario: Unopened files are not built
- **WHEN** a pull request of 300 files opens on its first file
- **THEN** only that file's section is built
- **AND** selecting a second file builds it, and returning to the first shows it with its state intact

## ADDED Requirements

### Requirement: Changed Words Are Emphasised

Within a hunk, a removed line and an added line that side by side shows on one row SHALL be compared word by word, in both layouts. A word is a run of letters, digits and underscores; each run of whitespace and each other character counts as one token. The tokens that differ SHALL carry an emphasis tint stronger than the line's own added or removed tint, over the syntax highlighting, which SHALL stay. A pair SHALL be left without emphasis when either line passes 500 characters or 200 tokens, or when more than 60% of the longer line's characters differ:

$$\text{emphasise} \iff \max(|a|,|b|) \le 500 \;\wedge\; \max(t_a,t_b) \le 200 \;\wedge\; \frac{d}{\max(|a|,|b|)} \le 0.6$$

Emphasis SHALL change no text, number, pairing or copied content, SHALL meet the contrast floors of *Syntax Highlighting* in both schemes, and SHALL be announced to no one: it is presentation only.

#### Scenario: A one-word edit
- **WHEN** a hunk removes `const limit = 10;` and adds `const limit = 20;` on the following line
- **THEN** `10` is emphasised on the removed line and `20` on the added line, in unified and in side by side
- **AND** copying either line copies it unchanged

#### Scenario: A rewritten line is left alone
- **WHEN** a removed line and its paired added line share less than 40% of their characters
- **THEN** neither line carries word emphasis

### Requirement: Lines Can Wrap

The diff view SHALL offer a "Wrap lines" switch beside the layout choice, in every host, visible at rest. While on, code SHALL wrap within its column, breaking anywhere when a word is longer than the column, with each line's numbers and marker on its first visual line. Side by side, each half SHALL wrap within its own column. While off, lines SHALL render unwrapped, as before.

The choice SHALL be per-surface view state stored under `specforge.diffWrap` in the surface's own `localStorage`, exactly `on` for on and anything else for off, the default, with the same timing, best-effort and Address rules as the layout choice (see *The Layout Choice Is Per Surface*). No keyboard shortcut, menu item or Settings row SHALL choose it. Wrapping SHALL change no copied content, line identity or slot.

#### Scenario: A long line wraps
- **WHEN** the reader turns on Wrap lines while reading a Markdown file with a 400-character line
- **THEN** the line wraps within the code column, its number and marker on its first visual line
- **AND** another diff opened afterwards on the same surface starts wrapped

#### Scenario: The default is unwrapped
- **WHEN** a surface that has never stored the choice opens a diff
- **THEN** lines render unwrapped and Wrap lines is off
