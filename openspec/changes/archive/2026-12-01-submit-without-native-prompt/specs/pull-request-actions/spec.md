## RENAMED Requirements

- FROM: `### Requirement: Native Confirmation Freezes One Exact Draft Revision`
- TO: `### Requirement: A Submission Freezes One Exact Draft Revision`

## MODIFIED Requirements

### Requirement: A Submission Freezes One Exact Draft Revision

In the desktop app the initial submission path SHALL exist only as a native Tauri command. It SHALL validate and freeze the caller's expected draft revision as a private native value and SHALL then accept that freeze at once: the reviewer's Submit in the Finish-review sheet is the decision, and the desktop SHALL show no operating-system dialog or other prompt between it and the acceptance below.

In the browser skin the initial submission path SHALL be three commands that exist on the web transport alone. `prepare_review_submission` SHALL validate and freeze the caller's expected draft revision as the native command does, hold the frozen value in the web server's memory under a fresh random id, and answer that id and the confirmation's text and nothing else. The text SHALL name the provider, repository, pull-request number, decision, whether a summary is present, the number of inline comments and replies, and that edits made to the draft after it was frozen will not be included, and SHALL NOT show the revision number, which belongs to the operation journal rather than the reviewer; one function in the application layer SHALL produce it. The page SHALL show that text in place of its Submit control, with a Submit review action and a Cancel action, and SHALL keep the draft form locked until the reviewer answers. `confirm_review_submission` SHALL take the freeze held under its id out of the server, so that an id is accepted at most once, and SHALL run the acceptance below on it; an unknown, used or expired id SHALL be refused with a plain error and SHALL send nothing. `cancel_review_submission` SHALL drop the freeze held under its id and SHALL succeed whether or not one was held. The frozen draft and its prose SHALL NOT cross the wire in either direction.

The web server SHALL hold at most one freeze per canonical pull request, a later prepare for the same pull request replacing the earlier one; at most 32 freezes in all, the oldest being dropped for a new one; and each freeze for at most 10 minutes. A held freeze is transport state: it SHALL NOT be persisted and SHALL NOT outlive the server process.

Closing the Finish-review sheet without Submit, cancelling the browser confirmation, or letting it expire or be replaced, SHALL create no operation journal and send no provider mutation. Accepting a freeze, natively or through `confirm_review_submission`, SHALL allocate the operation id and acquire that operation's execution lock first. While holding it, acceptance SHALL repeat current authorisation, releasing any settings lock before it takes the action-store lock. It SHALL then atomically verify that the current draft still has the frozen draft's UUID, that the frozen revision has not already been confirmed, and that the canonical pull request has no other unfinished operation. A later revision of that same draft UUID SHALL not invalidate the frozen value, but a Start over replacement SHALL. Acceptance SHALL durably persist an operation in its `running` phase containing the complete frozen revision before the first provider mutation; the mandatory pre-request gate SHALL catch a credential or provider-state change that occurs after acceptance's authorisation read. At most one unfinished operation SHALL exist for a canonical pull request, and a draft revision SHALL belong to at most one operation. Every mutation in that operation SHALL use the frozen content and order; a later draft revision SHALL NOT alter it. Draft edits MAY continue while the frozen operation runs, but submitting their newer revision SHALL wait until the older operation is submitted or abandoned and SHALL require a new freeze and confirmation.

An interrupted operation that was already confirmed SHALL require an explicit Resume action, in the desktop app or the browser skin, before another mutation. Resume SHALL re-authorise the unchanged frozen operation but SHALL NOT silently substitute the current draft or create a new confirmation for different content.

#### Scenario: Cancelling writes nothing

- **WHEN** the reviewer closes the Finish-review sheet without pressing Submit
- **THEN** no operation journal is created
- **AND** no provider mutation is sent

#### Scenario: A later edit cannot change confirmed content

- **WHEN** revision 12 is frozen and confirmed, and another window then creates revision 13
- **THEN** the operation submits exactly revision 12
- **AND** revision 13 can be submitted only as a separately confirmed operation

#### Scenario: Journal precedes the first mutation

- **WHEN** the reviewer confirms a review and the process exits immediately before the first provider request
- **THEN** the next session finds the confirmed frozen operation
- **AND** no provider content was posted without a recoverable journal

#### Scenario: Two confirmations cannot submit the same revision

- **WHEN** two native windows both submit revision 12
- **THEN** exactly one acceptance persists an operation and may begin provider work
- **AND** the other is refused before any second journal or provider mutation is created

#### Scenario: Start over invalidates an older open confirmation

- **WHEN** one draft UUID is frozen and another window replaces that draft through Start over before acceptance
- **THEN** accepting the old confirmation is refused before an operation is persisted
- **AND** only the fresh empty draft remains current

#### Scenario: One unfinished operation fences the next revision

- **WHEN** revision 12 has an unfinished operation and another window edits the draft to revision 13
- **THEN** revision 13 remains editable but cannot start another operation yet
- **AND** it can be confirmed only after the revision-12 operation is submitted or abandoned

#### Scenario: Accepting in the browser posts exactly the frozen revision

- **WHEN** a browser prepares revision 12, the page shows the confirmation's text, and the reviewer chooses Submit review
- **THEN** `confirm_review_submission` persists and runs an operation holding exactly revision 12
- **AND** the acceptance ran the same authorisation, draft-UUID, unclaimed-revision and unfinished-operation checks as a native acceptance

#### Scenario: Preparing answers an id and the confirmation's words only

- **WHEN** `prepare_review_submission` freezes a draft holding a summary and two inline comments
- **THEN** its answer holds the confirmation id and the text the page shows as its question
- **AND** it holds no summary, comment or reply body, and no revision number

#### Scenario: Cancelling or letting a browser confirmation expire writes nothing

- **WHEN** the reviewer chooses Cancel in the page, or ten minutes pass without an answer
- **THEN** no operation journal is created and no provider mutation is sent
- **AND** confirming that id afterwards is refused

#### Scenario: A confirmation id is accepted once

- **WHEN** `confirm_review_submission` is sent twice with the same id
- **THEN** the first runs the acceptance and the second is refused before any journal or provider mutation
- **AND** an id the server never issued is refused in the same way

#### Scenario: A later edit cannot change what a browser confirmation posts

- **WHEN** a browser prepares revision 12, another window or tab stores revision 13, and the reviewer then chooses Submit review
- **THEN** the operation submits exactly revision 12
- **AND** revision 13 can be submitted only after a new prepare and confirmation

#### Scenario: A new prepare replaces the pull request's earlier freeze

- **WHEN** a second `prepare_review_submission` for the same pull request is answered before the first confirmation was accepted
- **THEN** the first confirmation's id is refused
- **AND** only the second freeze can be confirmed

#### Scenario: The desktop asks nothing after Submit

- **WHEN** a desktop reviewer presses Submit in the Finish-review sheet on an eligible draft
- **THEN** the stored revision is frozen and its operation persisted and started without any operating-system dialog
- **AND** the composer reports the run as it does any accepted submission
