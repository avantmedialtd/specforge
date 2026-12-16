## MODIFIED Requirements

### Requirement: Actionable PR Status

The detail header SHALL show readable review and check summaries with explicit unknown states and no inferred merge-readiness claim. Loaded check counts SHALL derive from the displayed detail and identify their last-read nature by how long ago that detail was read ("read just now" under a minute, then "read 4 min ago", "read 3 h ago", "read 2 d ago"), kept current at least once a minute while shown, with the exact read time in the tooltip; before detail loads, row signals SHALL remain the fallback. Clicking checks SHALL reveal Overview checks; clicking reviews SHALL reveal the Overview review-count summary. The Discussion tab SHALL carry the unresolved count instead of a duplicate header link.

Checks SHALL retain all states and safe provider links, order failure and pending groups before other non-passing states and passing checks, preserve original order within groups, and collapse the passing group by default. Existing stale/deferred notices SHALL remain visible independently of the selected tab.

#### Scenario: Inspecting a failed check
- **WHEN** the reviewer activates the failing-check summary from Files
- **THEN** Overview opens at checks with failed checks visible and passing checks collapsed
- **AND** each safe Details link retains the existing provider-link behavior

#### Scenario: Unknown review counts
- **WHEN** the provider row has no review summary
- **THEN** the header and Overview state that review status is unknown rather than showing zero approvals

#### Scenario: The status says how old it is
- **WHEN** the view shows a detail read four minutes ago
- **THEN** the checks status reads "read 4 min ago", and its tooltip gives the exact time
- **AND** a minute later it reads "read 5 min ago" without a new read

### Requirement: Compact Header Controls

Refresh and the provider's page SHALL be icon controls that keep their accessible names and tooltips, "Refresh" (or "Refreshing…" while a read is in flight) and "Open on GitHub" or "Open on BitBucket", and stay visible at rest. The provider's page control SHALL show that provider's mark, drawn in the control's text colour, so it is never mistaken for the pop-out control beside it. The head and base branches SHALL be one chip reading head, then base; activating it by pointer or keyboard SHALL copy the head branch's name and confirm the copy visibly and to assistive technology. The linked change or worktree SHALL be a chip of the same shape. Branch names SHALL keep their hidden-character escapes.

#### Scenario: Copying the branch to check out
- **WHEN** the reviewer activates the branch chip
- **THEN** the head branch's name is on the clipboard and the chip confirms the copy

#### Scenario: The provider control shows its mark
- **WHEN** a GitHub pull request's header shows its provider control beside the pop-out control
- **THEN** the provider control shows the GitHub mark, and its accessible name is "Open on GitHub"

## ADDED Requirements

### Requirement: Narrow Panes Keep the Diff in View

Below a pane width of 640 pixels, in both presentations and both hosts:

- the header's meta line and status strip SHALL render as one line that scrolls sideways within itself, never wrapping, keeping every item, its name and its control;
- in Files, Previous, the count of files left, Next and the selected file's Viewed control (see *Bidirectional Unreviewed File Controls*) SHALL sit in a bar pinned to the bottom of the pane, above the device's safe-area inset, with the coarse-pointer target sizes they already have, and SHALL NOT also show at the top of Files;
- the bar SHALL not cover the diff's last line: Files SHALL end with room for it.

The width SHALL be the pane's, never the window's. At 640 pixels and wider the layout SHALL be unchanged. The controls SHALL keep their names, tooltips, keys and focus order (the bar after the diff in reading order).

#### Scenario: Reading a diff on a phone
- **WHEN** a reviewer opens Files on a 390 × 844 phone
- **THEN** the header's meta and status take one line, and Previous, Next and Viewed sit in a bar at the bottom
- **AND** the first diff line starts in the upper half of the screen

#### Scenario: A wide pane is unchanged
- **WHEN** the pane is 1024 pixels wide
- **THEN** the meta and status rows and the Files toolbar show as before, with no bottom bar
