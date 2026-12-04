## MODIFIED Requirements

### Requirement: BitBucket Pull Requests in the Workspace Tree

When the feature is enabled, the desktop application and the browser skin SHALL list every row of the BitBucket snapshot as a pull-request row of the workspace tree. Where a row sits, how rows are grouped and ordered, how one is opened and which one is selected are specified by the `spec-browser` capability (see its *Pull-Request Rows in the Workspace Tree*, *Branch Groups in a Repo Group* and *Other Repositories Section* requirements). The tree SHALL be the only place these rows are listed: there SHALL be no BitBucket panel, no header carrying a count of them, and no position to choose for one. Neither the `set_bitbucket_panel_position` command nor the `pull-request-panel-moved` event SHALL be served on any transport, and a `bitbucket.panelPosition` that an earlier version stored SHALL have no effect (see the *A Damaged Settings File Is Never Overwritten by Defaults* requirement in the `settings-view` capability).

**The row.** A BitBucket row SHALL show the pull request's title on its first line and, on its second line:

- `#` followed by the pull request's id;
- the destination branch, when it is not the default branch of the repository the row is listed under (see *Pull-Request Rows in the Workspace Tree* in the `spec-browser` capability);
- a draft marker when the pull request is a draft;
- the review cell: the counts of approvals, changes requested and pending, in that order, each a glyph set a little apart from its number. A count of zero SHALL be left out, and a row whose three counts are all zero SHALL show no review cell. A row whose review summary is absent SHALL show the "unknown" treatment, which is not the absence of a cell;
- the open-task count when it is non-zero;
- the updated time relative to now.

The BitBucket snapshot carries no checks state, no conflict flag and no review-requested rows, so a BitBucket row SHALL show no checks indicator, no conflict marker, no "Review" tag and no author. The row's tooltip SHALL name BitBucket and the pull request as `workspace/repo#id`. The repository's full name and the source branch are named by the tree around the row, on its top-level row and its branch heading, and SHALL NOT be repeated on the row's lines.

**Stale.** While the snapshot is stale its rows SHALL remain listed and operable, and SHALL be rendered de-emphasised.

**Notices.** What the snapshot has to say besides its rows SHALL be shown as provider notices beneath the tree, each naming BitBucket (see the *Provider Notices Beneath the Tree* requirement in the `spec-browser` capability):

- an **unauthenticated** snapshot SHALL show one line saying that the credentials need attention, with a control that opens the Integrations group of the Settings view;
- an **unavailable** snapshot SHALL show one line saying that BitBucket is unavailable, stating the reason in words when the snapshot carries one (see *Unavailable and Stale Snapshots Carry a Reason*);
- a **stale** snapshot SHALL show one line saying that the pull requests shown are the last list read, and why;
- **skipped workspaces** SHALL show one line stating how many workspaces were skipped, whose tooltip names them by slug. That line SHALL NOT be rendered as an error.

An ok snapshot that holds no rows SHALL render nothing: no row, no notice, and no line saying that there are no open pull requests. While the feature is disabled, and before its first snapshot has been read, the tree SHALL hold no BitBucket row and no BitBucket notice SHALL be shown.

#### Scenario: Rows render the summary

- **WHEN** the snapshot is ok and holds pull request 7 into `release`, listed under a registered repository whose default branch is `main`, with two approvals, no change requests, one pending reviewer and three open tasks
- **THEN** its row shows the title on its first line
- **AND** its second line shows `#7`, the destination branch `release`, a review cell reading two approvals and one pending, with no count for change requests, the count three for tasks, and a relative updated time

#### Scenario: An unknown review state is shown as unknown

- **WHEN** a row's review summary is absent
- **THEN** its review cell shows the "unknown" treatment rather than no cell

#### Scenario: A stale snapshot is de-emphasised

- **WHEN** the snapshot is marked stale
- **THEN** its rows remain in the tree, rendered in their de-emphasised treatment
- **AND** one notice beneath the tree says that the BitBucket pull requests shown are the last list read, and why

#### Scenario: The unauthenticated state points to Settings

- **WHEN** the snapshot is unauthenticated
- **THEN** the tree holds no BitBucket row
- **AND** one notice beneath the tree says that BitBucket's credentials need attention, with a control that opens Settings at the Integrations group

#### Scenario: No open pull requests renders nothing

- **WHEN** the snapshot is ok and holds no rows
- **THEN** the tree holds no BitBucket row and no BitBucket notice is shown
- **AND** no line states that there are no open pull requests

#### Scenario: Skipped workspaces are a notice, not an error

- **WHEN** the snapshot names the skipped workspaces `w2` and `w3`
- **THEN** one notice beneath the tree states that BitBucket skipped two workspaces, and its tooltip names `w2` and `w3`
- **AND** the notice carries no error treatment, and the rows from the other workspaces are listed

#### Scenario: A disabled feature renders nothing

- **WHEN** the feature is disabled
- **THEN** the tree holds no BitBucket row and no BitBucket notice is shown

#### Scenario: The position command is retired

- **WHEN** `set_bitbucket_panel_position` is sent to the web transport's dispatch surface
- **THEN** it is reported as an unknown command
- **AND** no `pull-request-panel-moved` event is emitted on either transport

#### Scenario: A review count of zero is left out

- **WHEN** a row's review summary holds two approvals, no change requests and one pending reviewer
- **THEN** its review cell shows the approval count and the pending count, in that order
- **AND** it shows no count for change requests

#### Scenario: No reviews renders no review cell

- **WHEN** a row's review summary holds no approvals, no change requests and no pending reviewer
- **THEN** the row shows no review cell
- **AND** it does not show the "unknown" treatment
