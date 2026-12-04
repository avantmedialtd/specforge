## MODIFIED Requirements

### Requirement: GitHub Pull Requests in the Workspace Tree

When the feature is enabled, the desktop application and the browser skin SHALL list every row of both lists of the GitHub snapshot, the authored rows and the review-requested rows, as pull-request rows of the workspace tree. Where a row sits, how rows are grouped and ordered, how one is opened and which one is selected are specified by the `spec-browser` capability (see its *Pull-Request Rows in the Workspace Tree*, *Branch Groups in a Repo Group* and *Other Repositories Section* requirements). The tree SHALL be the only place these rows are listed: there SHALL be no GitHub panel, no header carrying counts of them, and no position to choose for one. Neither the `set_github_panel_position` command nor the `pull-request-panel-moved` event SHALL be served on any transport, and a `github.panelPosition` that an earlier version stored SHALL have no effect (see the *A Damaged Settings File Is Never Overwritten by Defaults* requirement in the `settings-view` capability).

The two lists SHALL NOT be rendered as sections. An authored row and a review-requested row of one repository sit in the same Repo group, placed by their branches, and are told apart by the "Review" tag. A URL listed as authored is never repeated as review-requested (see *One Constant Read-Only Query*), so a pull request has at most one GitHub row under each repository it sits under.

**The row.** A GitHub row SHALL show the pull request's title on its first line and, on its second line:

- `#` followed by the pull request's number;
- the base branch, when it is not the default branch of the repository the row is listed under (see *Pull-Request Rows in the Workspace Tree* in the `spec-browser` capability);
- a draft marker when the pull request is a draft;
- a conflict marker when the row is conflicting;
- on a review-requested row, a "Review" tag, and the author's login when GitHub reports one;
- the review cell: the counts of approvals, changes requested and pending, in that order, each a glyph set a little apart from its number. A count of zero SHALL be left out, and a row whose three counts are all zero SHALL show no review cell. A row whose review summary is absent SHALL show the "unknown" treatment, which is not the absence of a cell;
- a checks indicator when the row has a checks state, distinguishing passing, failing and pending, with the state in words in its tooltip and its accessible label;
- the number of unresolved conversations when it is non-zero;
- the updated time relative to now.

An authored row SHALL show neither the "Review" tag nor its author. The row's tooltip SHALL name GitHub and the pull request as `owner/repo#number`. The repository and the head branch are named by the tree around the row, on its top-level row and its branch heading, and SHALL NOT be repeated on the row's lines.

**Stale.** While the snapshot is stale the rows of both lists SHALL remain listed and operable, and SHALL be rendered de-emphasised.

**Notices.** What the snapshot has to say besides its rows SHALL be shown as provider notices beneath the tree, each naming GitHub (see the *Provider Notices Beneath the Tree* requirement in the `spec-browser` capability):

- an **unauthenticated** snapshot SHALL show one line saying that the token needs attention, with a control that opens the Integrations group of the Settings view;
- an **unavailable** snapshot SHALL show one line saying that GitHub is unavailable;
- a **stale** snapshot SHALL show one line saying that the pull requests shown are the last lists read, because GitHub could not be reached;
- a non-zero **withheld** count SHALL show one line stating how many results GitHub withheld. Its tooltip SHALL say that an organisation may require the token to be authorised for single sign-on, and that a fine-grained token sees only the one account or organisation it was created for. That line SHALL NOT be rendered as an error.

An ok snapshot whose lists are both empty and whose withheld count is zero SHALL render nothing: no row, no notice, and no line saying that there is nothing open and nothing to review. While the feature is disabled, and before its first snapshot has been read, the tree SHALL hold no GitHub row and no GitHub notice SHALL be shown.

#### Scenario: Authored and review-requested rows are both listed

- **WHEN** the snapshot holds two authored rows and one review-requested row, all into a registered repository
- **THEN** that repository's Repo group holds three GitHub pull-request rows
- **AND** no "Yours" or "To review" section is rendered

#### Scenario: A review-requested row carries the tag and its author

- **WHEN** a review-requested row's author is `ada`
- **THEN** its second line shows a "Review" tag and `ada`
- **AND** an authored row shows neither

#### Scenario: Rows render the GitHub signals

- **WHEN** a row has failing checks, is conflicting, and has two unresolved conversations
- **THEN** it shows a failing checks indicator whose tooltip says the checks are failing, a conflict marker, and the count two for conversations

#### Scenario: No checks renders no indicator

- **WHEN** a row has no checks state
- **THEN** no checks indicator is rendered for it

#### Scenario: A pull request listed as authored has one row

- **WHEN** a team the account belongs to is requested on the account's own pull request
- **THEN** the pull request has one row under its repository, without the "Review" tag

#### Scenario: Nothing open and nothing to review renders nothing

- **WHEN** the snapshot is ok, both lists are empty and nothing was withheld
- **THEN** the tree holds no GitHub row and no GitHub notice is shown
- **AND** no line states that there is nothing open and nothing to review

#### Scenario: Withheld results are a notice whose tooltip explains them

- **WHEN** the snapshot's withheld count is three
- **THEN** one notice beneath the tree states that GitHub withheld three results
- **AND** its tooltip mentions single-sign-on authorisation and what a fine-grained token sees
- **AND** no error treatment is rendered

#### Scenario: A stale snapshot is de-emphasised

- **WHEN** the snapshot is marked stale
- **THEN** the rows of both lists remain in the tree, rendered in their de-emphasised treatment
- **AND** one notice beneath the tree says that the GitHub pull requests shown are the last lists read

#### Scenario: The unauthenticated state points to Settings

- **WHEN** the snapshot is unauthenticated
- **THEN** the tree holds no GitHub row
- **AND** one notice beneath the tree says that GitHub's token needs attention, with a control that opens Settings at the Integrations group

#### Scenario: A disabled feature renders nothing

- **WHEN** the feature is disabled
- **THEN** the tree holds no GitHub row and no GitHub notice is shown
- **AND** BitBucket's rows and notices, if any, are unchanged

#### Scenario: The position command is retired

- **WHEN** `set_github_panel_position` is sent to the web transport's dispatch surface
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
