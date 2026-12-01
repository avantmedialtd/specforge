## MODIFIED Requirements

### Requirement: Stale Commit Recovery Never Remaps an Inline Comment

When either current cached commit differs from a draft's head/base basis, the draft SHALL be stale and SHALL NOT be edited, frozen or submitted in place. Recovery SHALL occur only after an explicit reviewer action, or as *An Empty Draft Follows the Commits* provides for a draft that holds nothing; either way it SHALL move the draft onto a current authorised detail, SHALL create a new revision and basis, and SHALL:

- preserve the summary;
- preserve the selected decision only when that decision remains available, otherwise select Comment;
- preserve a reply as placed only when its exact stable provider target still exists and is replyable, otherwise retain its body and former target as an unplaced item;
- turn every inline item into an unplaced item retaining its body, former path, side, line and commit basis; and
- perform no automatic placement, even when the same path, side, line number, hunk text or surrounding text exists in the new diff.

Every unplaced item SHALL be ineligible for submission until the reviewer explicitly chooses either one current line, converting it to an inline item, or one current replyable thread, converting it to a reply. Its former anchor or reply target SHALL be reference text only and SHALL never select the new target automatically. A confirmed operation SHALL never be rewritten onto new commits; it SHALL pause as stale and retain its frozen receipt.

#### Scenario: A push preserves summary and unplaces comments

- **WHEN** a draft with a summary and two inline comments was based on head `abc`, and the current detail has head `def`
- **THEN** recovery keeps the summary and both comment bodies
- **AND** both inline comments are unplaced until the reviewer anchors them again

#### Scenario: An equal-looking line is not an automatic match

- **WHEN** the former path and line number exist in the new diff with identical surrounding text
- **THEN** recovery still leaves the inline comment unplaced

#### Scenario: A valid reply survives recovery

- **WHEN** the current detail still contains the exact reply target and reports it replyable
- **THEN** recovery retains that reply's target
- **AND** a reply whose target disappeared is retained only as unplaced prose

#### Scenario: An orphaned reply requires a new explicit target

- **WHEN** recovery retains a reply whose former thread is gone
- **THEN** its body and former target remain visible but ineligible for submission
- **AND** it becomes eligible only after the reviewer explicitly chooses a current line or replyable thread

## ADDED Requirements

### Requirement: An Empty Draft Follows the Commits

A stale draft that holds no summary and no item SHALL be recovered onto the current commits by the application service when the pull request's review-action state is next read, with no reviewer action. This SHALL be the recovery of *Stale Commit Recovery Never Remaps an Inline Comment* and nothing else: it SHALL pass the same authorisation, with the draft's recorded credential fingerprint and actor still current; it SHALL create one new revision of the same draft on the current basis; it SHALL keep the selected decision only while that decision remains available and select Comment otherwise; it SHALL raise the review-action invalidation any draft write raises; and it SHALL send no provider request. When that authorisation refuses, the draft SHALL stay as stored and the state SHALL report the reason its boundaries are blocked for.

A draft that holds a summary or any item, placed or unplaced, SHALL NOT move this way. A state read of a draft already on the current commits SHALL write nothing.

A review surface that holds an unsaved summary or decision edit when the draft moves to a newer revision SHALL save that edit onto the newer revision when that revision still holds the stored summary and decision the edit started from, and SHALL treat it as a revision conflict otherwise.

#### Scenario: A review round after a push starts unblocked

- **WHEN** a review was submitted, leaving its draft empty, the branch then receives a push, and a view reads the pull request and its review-action state
- **THEN** the draft keeps its UUID, takes the next revision and is on the current commits
- **AND** the state reports no blocking reason and no stale basis, so every commentable line offers its comment action

#### Scenario: A draft holding a summary waits for its reviewer

- **WHEN** a draft whose only content is a summary is stale and its state is read
- **THEN** its basis and revision are unchanged
- **AND** the state reports stale commits and a stale basis

#### Scenario: A refused recovery moves nothing

- **WHEN** an empty draft is stale and the pull request has left the provider's list when its state is read
- **THEN** the draft is unchanged and no invalidation is raised
- **AND** the state reports that the pull request is no longer listed

#### Scenario: A second read writes nothing

- **WHEN** the state of a draft that the previous read moved is read again
- **THEN** the draft keeps the revision that read gave it
- **AND** no invalidation is raised

#### Scenario: A summary being typed survives the move

- **WHEN** a reviewer has typed a summary that is not yet saved, the service moves the empty draft to its next revision, and the reviewer then leaves the field
- **THEN** the summary is saved as an edit of the moved revision
- **AND** the field still shows what was typed, with no conflict notice

### Requirement: A Blocked Review Says So Where the Reviewer Comments

While a pull request's review-action state reports a blocking reason, the pull-request view SHALL state above its Overview and Files content, outside the Finish-review sheet, that commenting is off and why, in the wording the review composer uses for that reason, as a status region. The statement SHALL appear in the native main window, the native pull-request window and the browser skin alike.

When the reason is stale commits and the state reports a stale draft, the statement SHALL offer that draft's explicit recovery in place, as the same action the sheet offers, disabled while another review action or a submission is running. For every other reason it SHALL offer no control.

The statement SHALL NOT appear while the state has not been read, while it reports no blocking reason, or while its reason is that a current read of the pull request is required, which is the state a view reads before its own read of the pull request lands.

#### Scenario: A stale draft with comments explains the missing comment actions

- **WHEN** a draft holding an inline comment is stale and its pull request's Files tab is shown
- **THEN** the view states above the files that commenting is off because the branch has new commits since the review was started
- **AND** it offers the recovery onto the current commits there

#### Scenario: A reason recovery cannot answer offers no control

- **WHEN** the review is blocked because the credential changed since the review was started
- **THEN** the view states that reason above its content
- **AND** the statement holds no control

#### Scenario: Opening a pull request shows no statement

- **WHEN** a view's state read answers that a current read of the pull request is required, before the view's own read lands
- **THEN** no statement is shown
