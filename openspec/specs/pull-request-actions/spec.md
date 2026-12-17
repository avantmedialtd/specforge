# pull-request-actions Specification

## Purpose
Lets a reviewer prepare and submit a pull-request review — a summary, inline comments on one line or a range of lines, replies to existing threads and a Comment, Approve or Request changes decision — to GitHub or BitBucket from the native desktop application or the browser skin. A durable draft holds the review until one exact revision is frozen and submitted, at once on the desktop and after a confirmation in the page in the browser; its submission runs as a journalled operation that writes each step once, reconciles any write it cannot prove, and resumes or abandons only on the reviewer's explicit action. Every boundary re-checks the current credential, actor, listing and commits, the browser skin's review actions hold to the server's trusted boundary, and the terminal stays unable to write to a provider.

## Requirements

### Requirement: Durable Review Drafts Use Optimistic Revisions

The application service SHALL persist review drafts and review-operation journals in its own `pull-request-actions.json` file in the shared configuration directory. This store SHALL be separate from the 32-entry pull-request detail LRU and from `review-progress.json`. Detail eviction, refresh and application restart SHALL NOT discard a draft or an unfinished operation.

Each draft and operation, and each draft item, SHALL have a stable backend-generated UUID. At most one current draft SHALL exist for one canonical pull request. Concurrent creation SHALL return that current draft rather than create competing drafts, and Start over SHALL atomically replace it. Each draft SHALL have a monotonically increasing revision and SHALL record its canonical pull-request reference, head and base commit basis, provider actor and credential fingerprint, summary, decision, ordered items and placement states. No credential, token fragment or reversible secret SHALL be stored in this file or returned through IPC. The non-secret fingerprint SHALL remain private to the persisted authorisation stamp and service and SHALL NOT be returned through IPC or an event or written to a log.

An operation's persisted phase SHALL be `running`, `attempting`, `reconciling`, `paused`, `submitted` or `abandoned`. The first three are live phases that require the execution lock, `paused` is unfinished and permits no further provider mutation without an explicit eligible Resume or Abandon, and only `submitted` and `abandoned` are terminal. A **partial result** SHALL be derived when a non-submitted operation's ledger or receipt contains confirmed review content or a decision that remains at the provider, or an uncertain write or cleanup that may remain. It SHALL NOT be a separate phase, treat a confirmed cleanup as a remaining effect, or imply that Resume is eligible.

Every draft mutation SHALL include the revision the caller read. Every read-modify-write SHALL take an inter-process lock across re-reading the action file, checking the expected revision or operation invariant, and atomically replacing the file. A mutation SHALL apply only when that expected revision is current and SHALL increment the revision exactly once. A revision conflict SHALL change nothing and SHALL return enough non-secret state for the caller to re-read. Before any journal transition can permit a provider mutation, the replacement file and its parent-directory entry SHALL cross the platform's durability barrier; a failed write or flush SHALL send no provider mutation.

Because the same file is also the idempotency journal, damaged input SHALL be preserved and SHALL block every draft or operation mutation as `actionStoreCorrupt`. The service SHALL NOT replace it with an empty model or send a provider mutation until the file has been repaired or explicitly removed outside the action API. Starting the desktop app, the browser server or the terminal frontend SHALL neither open nor normalise this store; the first review-action command, from the desktop app or the browser skin, is the boundary that loads it, and the terminal frontend SHALL never load it.

Each operation SHALL also have an execution lock that serialises work within one process and between processes. A caller SHALL acquire it before first persisting the operation as `running`, before read-only provider reconciliation, and before Resume or Abandon, and SHALL hold it across that activity's provider requests and journal transitions. Every action-store transaction for such activity SHALL be nested inside the execution lock; no path SHALL acquire them in the opposite order. A settings lock SHALL never be acquired while an action-store lock is held: a current-state gate that needs durable credential state SHALL complete that read before the short action-store transaction, and every provider request SHALL repeat the credential gate after the journal transition that precedes it. A caller that cannot acquire the execution lock non-blockingly SHALL only expose the live in-flight phase and SHALL neither normalise, reconcile, resume nor abandon it. A caller MAY change a persisted `running`, `attempting` or `reconciling` phase to paused only while holding the execution lock, thereby proving that no other live runner owns the operation.

#### Scenario: A detail eviction keeps the draft

- **WHEN** a reviewer creates a draft, enough other pull requests are opened to evict its detail, and that pull request is opened again
- **THEN** the draft retains the same UUID, revision and content
- **AND** it cannot be edited until a current authorised detail is available

#### Scenario: A stale window cannot overwrite another window

- **WHEN** two native windows read revision 8, one stores an edit as revision 9, and the other submits an edit expecting revision 8
- **THEN** the second edit is refused as a revision conflict
- **AND** revision 9 and its content remain unchanged

#### Scenario: Restart keeps an unfinished operation

- **WHEN** SpecForge exits after an operation journal was persisted and before submission completed
- **THEN** the next native session can read that operation with the same operation id, frozen revision and ledger

#### Scenario: Persisted action state contains no credential

- **WHEN** `pull-request-actions.json`, an action event and the action-state IPC response are inspected
- **THEN** none contains a token, password, authorisation header, token prefix or reversible credential value
- **AND** only the backend action file may contain the non-secret credential fingerprint; the event and IPC response do not

#### Scenario: Corrupt action state fails closed

- **WHEN** the first review-action command, from the desktop app or the browser skin, finds a damaged `pull-request-actions.json`
- **THEN** the damaged file is preserved and review actions report `actionStoreCorrupt`
- **AND** no empty replacement, operation journal or provider request is created

#### Scenario: Concurrent mutations are one transaction at a time

- **WHEN** two desktop processes try to update action state from the same on-disk revision
- **THEN** the inter-process lock lets only one transaction commit from that revision
- **AND** the other re-reads the winner before it can write

#### Scenario: Concurrent creation yields one current draft

- **WHEN** two desktop processes create a draft for the same canonical pull request
- **THEN** one store transaction creates it and the other returns that same current draft
- **AND** the store contains no competing second draft for that pull request

#### Scenario: A live runner is not mistaken for crash residue

- **WHEN** one desktop process holds an operation's execution lock while another process opens native action state
- **THEN** the second process leaves the operation in its live phase and cannot resume it
- **AND** it cannot reconcile or abandon the operation
- **AND** only a later opener that acquires the released lock may normalise crash residue to paused

#### Scenario: A failed durability barrier sends nothing

- **WHEN** persisting an `attempting` transition cannot durably flush its replacement
- **THEN** the operation reports a local journal failure and sends no provider mutation

### Requirement: Draft Items and Decisions Are Explicit and Valid

A present summary and every inline-comment or reply body SHALL be stored exactly as the reviewer entered it and SHALL be rejected when it is empty after whitespace is ignored. Each body SHALL be at most 30 KiB (30 × 1024 bytes) when UTF-8 encoded, excluding SpecForge's temporary reconciliation marker, and one draft SHALL contain at most 100 comment/reply items in total. An inline comment SHALL identify exactly one current diff-file identity (its new path, or its old path when deleted), old/new side and current line in the draft's cached commit basis, and MAY name a start line on the same side: the start SHALL come strictly before the line, and every line of that side from the start to the line SHALL be shown within one hunk of the cached detail. A draft stored without a start line SHALL read as a single-line comment. A reply SHALL identify an existing provider thread/comment that the current detail reports as replyable. There SHALL be no structured suggestion item: a suggested change is Markdown in the body, and bodies remain opaque Markdown as *Pull-Request Reviews in the Desktop App and the Browser Skin* requires.

The service SHALL return provider-neutral capabilities for Comment, Approve, Request changes, inline comment and reply, each either available or unavailable with a reason, and SHALL validate the selected operation against them rather than trusting hidden or disabled controls. Comment SHALL require at least one non-empty summary or item. Approve SHALL permit an otherwise empty review. Request changes SHALL require at least one non-empty summary or item.

For GitHub and BitBucket discovery alike, a review-requested pull request whose authenticated actor is known not to be the author SHALL expose Comment, Approve and Request changes, while a pull request authored by the authenticated actor, or a review-requested one whose author cannot be compared with the actor, SHALL expose Comment but SHALL NOT expose self-approval or self-request-changes. A provider permission rejection SHALL stop submission as the provider failure boundary requires; capability visibility SHALL NOT turn a failed write into a retry. A BitBucket row of the authored list SHALL expose Comment as its only decision; a BitBucket row of the review-requested list SHALL expose Approve and Request changes on the terms above (see *Review-Requested Pull-Request Discovery* in the `bitbucket-pull-requests` capability).

#### Scenario: A comment is anchored to one current line

- **WHEN** the reviewer adds a comment to new line 27 of `src/api.ts`
- **THEN** the draft item records `src/api.ts`, the new side and line 27 under the current head/base basis
- **AND** it records no start line

#### Scenario: Whitespace is not review content

- **WHEN** a Comment draft has no items and a summary containing only whitespace
- **THEN** it cannot be frozen or submitted

#### Scenario: Draft size is bounded before persistence

- **WHEN** a caller supplies a body beyond 30 KiB or tries to add a 101st comment/reply item
- **THEN** the draft mutation is refused without changing its content or revision
- **AND** no oversized value reaches an operation journal or provider request

#### Scenario: An empty approval is valid

- **WHEN** Approve is available and the draft has no summary or item
- **THEN** the draft can proceed to confirmation as an approval without a body

#### Scenario: An authored GitHub pull request cannot be self-approved

- **WHEN** the authenticated GitHub actor is the pull request's author
- **THEN** Comment is available
- **AND** Approve and Request changes are unavailable before confirmation and through direct command invocation alike

#### Scenario: Authored-only BitBucket discovery exposes Comment

- **WHEN** an actionable BitBucket row comes from the current snapshot's authored list
- **THEN** Comment is the only available decision
- **AND** the implemented approval and request-changes protocols remain capability-gated

#### Scenario: A BitBucket pull request awaiting review exposes every decision

- **WHEN** an actionable BitBucket row comes from the current snapshot's review-requested list and its author's uuid differs from the actor's
- **THEN** Comment, Approve and Request changes are available

#### Scenario: A comment spans lines of one hunk

- **WHEN** the reviewer opens a comment on new line 27 and chooses to start it from line 24 of the same hunk
- **THEN** the draft item records the new side, line 27 and start line 24
- **AND** the submission writes one comment over lines 24 to 27: GitHub's `startLine` and `startSide` beside `line` and `side`, BitBucket's `start_to` beside `to`

#### Scenario: A range across hunks is refused

- **WHEN** an edit names a start line whose range leaves the hunk of its line, or a start line that is not before the line
- **THEN** the edit is refused as a stale anchor and the draft is unchanged

#### Scenario: Suggesting a change on GitHub

- **WHEN** a GitHub reviewer composing a comment on new lines 24 to 27 activates Suggest change
- **THEN** the body gains a `suggestion` fenced block quoting those four lines, fenced longer than any backtick run inside them
- **AND** the block is ordinary body text the reviewer may edit before adding the comment

### Requirement: Current State Authorises Every Draft and Submission Boundary

The service SHALL authorise draft creation, explicit stale recovery, Start over, every ordinary draft edit, freezing, initial submission, resumption and provider cleanup against current state. Every boundary SHALL require all of the following:

- fresh credential resolution yields an environment or operating-system credential, not a legacy plaintext settings credential;
- the resolved credential has a stable non-secret fingerprint;
- the provider is enabled and its current non-stale snapshot was read with that fingerprint, supplies a stable authenticated actor id, and contains the canonical pull-request reference and trusted remote identifiers;
- the current detail cache entry was read under the current credential generation and fingerprint and supplies the pull request's current head and base commits; and
- the requested decision and item types are currently available capabilities.

Draft creation SHALL record the current commits, fingerprint and actor in a new authorisation stamp. Start over SHALL do the same without comparing or copying the fenced draft's old stamp. Explicit stale recovery SHALL require the current fingerprint and actor to equal the draft's recorded identity, SHALL permit only the commits to differ, and SHALL then record the current commits in the new revision. Every ordinary edit, freeze, initial submission, resumption and provider cleanup SHALL require all three current values to equal the recorded stamp.

Immediately before every provider request, including a later request in the same run, the service SHALL freshly resolve the credential and re-check the enabled flag, credential generation, current snapshot membership and trusted identifiers, snapshot actor, and snapshot/resolved fingerprint against the operation stamp. This check SHALL observe a credential replacement or clear committed by another desktop process rather than rely only on this process's in-memory generation. The provider-specific protocol SHALL additionally perform its required commit and foreign-content checks. After restart, the stable credential fingerprint and actor SHALL be checked before the new process generation is accepted for a resume. Failure of any check SHALL send no provider mutation and SHALL return a structured blocked reason. A display login or username alone SHALL NOT substitute for a stable actor id.

A fenced draft SHALL remain readable but SHALL NOT adopt a new credential or actor. The desktop SHALL offer an explicit local **Start over** action only when the canonical pull request has no unfinished operation. Start over SHALL run the fresh draft-creation checks above, discard the fenced draft and create a fresh empty Comment draft with a new UUID, revision 1, current commit basis and current authorisation stamp. It SHALL copy no summary, item, decision or provider-effect state and SHALL send no provider mutation. If an unfinished operation exists, the reviewer SHALL first explicitly abandon it; its terminal receipt SHALL remain available for inspecting every confirmed or uncertain provider effect before anything is re-authored.

#### Scenario: A pull request leaving the snapshot blocks an edit

- **WHEN** a draft exists and the pull request leaves the provider's current snapshot
- **THEN** an edit or submission is refused as no longer listed
- **AND** no provider mutation is sent

#### Scenario: A saved credential fences the old draft

- **WHEN** a draft was authorised by one credential and the resolved credential changes, even to one for the same displayed login
- **THEN** the credential generation or fingerprint check blocks every further edit and submission of that draft

#### Scenario: Starting over transfers no old authority or content

- **WHEN** a replacement credential is current, the prior operation is terminal, and the reviewer activates Start over
- **THEN** the service creates a fresh empty draft under the current actor, credential and commit basis
- **AND** it copies no frozen or previously attempted content and sends no provider mutation

#### Scenario: An old snapshot cannot stamp a replacement credential

- **WHEN** the resolved credential changed but the provider snapshot and cached detail were read with the former fingerprint
- **THEN** draft creation and Start over require fresh provider state
- **AND** neither combines the replacement credential with the former credential's actor or pull-request row

#### Scenario: A different actor cannot resume after restart

- **WHEN** an interrupted operation was confirmed by actor A and the next session resolves a credential for actor B
- **THEN** the operation remains blocked as actor-changed
- **AND** no provider reconciliation request, cleanup or remaining review item is sent

#### Scenario: Legacy plaintext can read but cannot review

- **WHEN** the active credential came only from the legacy plaintext settings field
- **THEN** provider snapshots and pull-request details remain readable
- **AND** draft creation, editing and submission are refused until the credential is explicitly re-saved securely

#### Scenario: A stale detail cannot authorise an anchor

- **WHEN** the snapshot is current but no cached detail under the current generation establishes the pull request's head and base commits
- **THEN** an inline draft edit is refused as requiring a current detail
- **AND** no guessed commit or line is accepted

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

### Requirement: GitHub Submission Owns a Commit-Pinned Pending Review

A GitHub operation SHALL submit through one pending review owned by the recorded actor, pinned to the frozen head commit and identifiable by an invisible operation marker. Before creating or adopting one, and again before changing, submitting or deleting it, the service SHALL read pending-review state. It SHALL adopt only a pending review whose actor and marker match the operation and whose body, comments and replies consist solely of the exact marker-bearing or already-reconciled provider objects named by that operation's ledger. It SHALL NOT adopt, submit, edit or delete an unrelated pending review. An unrecognised body edit, comment or reply added through github.com or another client after SpecForge created the review SHALL make that review foreign and pause the operation without cleanup or submission.

The service SHALL add frozen inline comments and replies in their recorded order. While pending, the review body SHALL carry an invisible operation marker. Each provisional comment or reply body SHALL carry an invisible marker containing its operation id and item id until that item has been reconciled and cleaned. The operation journal SHALL record the returned provider id for every confirmed remote object.

After every mutation, and after every transport error or otherwise ambiguous response, the service SHALL read provider state. One reconciliation pass SHALL read at most ten provider pages in total across all relevant pending-review connections, requesting at most 100 objects per page, and at most 10 MiB for any one response body. It SHALL retry an item only after a complete in-bound read proves the matching marker absent; a marker found exactly once SHALL confirm the item without repeating it, and a duplicate marker, reached bound or otherwise inconclusive read SHALL pause the operation. GraphQL `clientMutationId` alone SHALL NOT be treated as deduplication.

Once all content items are confirmed, the service SHALL remove and reconcile each item marker from comments and replies while retaining the review-level operation marker for as long as the review is pending. It SHALL submit that same review with the clean summary and selected Comment, Approve or Request-changes event by using the submit mutation's body to replace the final operation marker atomically with submission. An ambiguous final response SHALL be reconciled from that review's stable id and state.

Explicit abandonment SHALL be permitted to delete only the pending review carrying this operation's marker, containing no foreign content, after current authorisation succeeds. Before that deletion, the journal SHALL durably record cleanup as attempting. A response or complete in-bound reconciliation read that conclusively reports the stable review id absent SHALL confirm cleanup without another deletion; bound exhaustion SHALL remain uncertain. An ambiguous or failed cleanup that cannot be reconciled SHALL still end in local abandonment, retain the pending-review reference and the failed or uncertain cleanup outcome in the receipt, and report that provider-side handling may remain; it SHALL NOT blindly repeat the deletion. When deletion is unsafe because authorisation no longer matches or foreign content exists, Abandon SHALL likewise perform only the local terminal transition and SHALL NOT delete or edit that review.

#### Scenario: An unrelated pending review is untouched

- **WHEN** the actor already has a pending review on the pull request without this operation's marker
- **THEN** the SpecForge operation pauses before adding any content
- **AND** that review is not adopted, edited, submitted or deleted

#### Scenario: The pending review is pinned to the confirmed head

- **WHEN** the frozen draft names head commit `abc123` and GitHub submission begins
- **THEN** the pending review is created for `abc123`
- **AND** no comment is silently attached to a later head

#### Scenario: A lost create response is reconciled before retry

- **WHEN** GitHub creates an inline comment but its response is lost
- **THEN** the next step reads pending-review content and finds the operation/item marker
- **AND** it records the existing comment id and does not create a duplicate

#### Scenario: Markers are absent from the submitted review

- **WHEN** a GitHub operation completes
- **THEN** its submitted summary, comments and replies contain none of SpecForge's operation/item markers
- **AND** the journal records the submitted review's stable id and final state

#### Scenario: The operation marker survives until atomic submission

- **WHEN** every item marker has been cleaned and the process exits before the submit mutation
- **THEN** the pending review still carries the operation marker and can be identified after restart
- **AND** only the submit mutation may replace it with the clean summary

#### Scenario: Content added elsewhere makes the owned review foreign

- **WHEN** SpecForge created its marked pending review and the actor then adds another pending comment through github.com
- **THEN** the next provider read pauses the operation without editing, submitting or deleting that review
- **AND** abandonment does not delete the actor's added content

#### Scenario: Ambiguous cleanup remains visible after local abandonment

- **WHEN** an authorised deletion of the exact owned pending review has an ambiguous result that bounded reconciliation cannot decide
- **THEN** the operation becomes locally abandoned without blindly repeating the deletion
- **AND** its receipt retains the pending-review reference, uncertain cleanup and manual-handling guidance

### Requirement: BitBucket Submission Is Sequential and Durably Partial

A BitBucket operation SHALL perform immediate writes one at a time in deterministic order: inline comments and replies in frozen draft order, then a non-empty summary as a general comment, then the selected provider decision. Approve or Request changes SHALL always be the final write. Comment SHALL consist only of the content writes. Because BitBucket accepts no expected-head condition on these endpoints, immediately before every mutation the operation SHALL read the pull request and require its source and destination commits to equal the frozen basis; after every successful or ambiguous mutation result it SHALL read them again before continuing or permitting a retry. A changed commit SHALL stop the operation as stale. Any mutation that raced the change SHALL remain recorded as a confirmed or uncertain partial effect and SHALL never be rolled back or silently attached to another draft item.

Before each content mutation, the journal SHALL durably record that item as attempting. BitBucket inline comments, replies and summaries SHALL carry exactly the frozen Markdown without any SpecForge marker. A successful write SHALL be recorded with its provider comment id. After an ambiguous result and again before repeating a content POST, the service SHALL query the pull request's comments API, reading at most ten pages of 100 comments and at most 10 MiB for any one response body.

A match SHALL require the recorded actor, exact body and same target: inline path, side and line range, reply parent, or general comment. Deleted comments, ids known before submission and ids confirmed for other steps SHALL NOT count. An interrupted older submission MAY also match its exact previously prefixed body. Only a complete in-bound read SHALL confirm one match by provider id or allow another attempt after explicit Resume when absent. Multiple matches, a reached bound or an inconclusive read SHALL pause the operation without repeating the POST.

Before attempting or retrying a markerless approval or request-changes endpoint, the service SHALL read the recorded actor's participant state. The matching state SHALL confirm success without another POST; a state that proves the decision absent SHALL be attempted only after explicit Resume; ambiguous state SHALL cause no mutation.

Every confirmed write SHALL remain confirmed. A later failure SHALL produce a durable partial result listing succeeded, unresolved and failed items; Resume SHALL skip succeeded items, and Abandon SHALL not claim to undo visible BitBucket content.

#### Scenario: Review content is published verbatim

- **WHEN** a reviewer submits an inline comment, a reply and a summary
- **THEN** each BitBucket raw body is exactly the corresponding Markdown entered by the reviewer

#### Scenario: A late reply appears before Resume

- **WHEN** the first read after a timeout finds nothing but a fresh API read on Resume finds the actor's reply under the intended parent
- **THEN** the service records its provider id without another POST
- **AND** equal text by another author, under another parent or already known before the write does not count

#### Scenario: Matching text alone cannot prove an inline write

- **WHEN** two new comments match the actor, body, file, side and range or the API read cannot finish
- **THEN** the operation stays paused and sends no retry

#### Scenario: Decision is applied last

- **WHEN** a BitBucket operation contains two inline comments, one reply, a summary and an available Request-changes decision
- **THEN** the three items are attempted in draft order, followed by the summary
- **AND** Request changes is attempted only after all four content writes are confirmed

#### Scenario: A middle failure preserves earlier success

- **WHEN** the first of three immediate comments succeeds and the second reaches a run-stopping failure
- **THEN** the journal records the first comment's provider id and reports a partial result
- **AND** neither the third comment nor the decision is attempted in that run

#### Scenario: Resume never repeats a confirmed comment

- **WHEN** the reviewer resumes a partial operation whose first comment is confirmed and whose next step is eligible for retry
- **THEN** the first comment is skipped
- **AND** work starts at the first unresolved ledger entry after current authorisation succeeds

#### Scenario: An ambiguous approval is read before retry

- **WHEN** the approval request's response is lost
- **THEN** the service reads the recorded actor's participant state before any further approval POST
- **AND** a state already showing approval completes that ledger step without repeating the POST

#### Scenario: A push stops the next BitBucket write

- **WHEN** one immediate comment is confirmed and the pull request's source commit changes before the next item
- **THEN** the commit read before that item stops the operation as stale and sends no next mutation
- **AND** the first comment remains listed as a partial provider effect

### Requirement: Interrupted Operations Reconcile Without Automatic Mutation

An operation persisted as running, attempting or reconciling when the action store is opened SHALL be exposed as paused only after the opener acquires its execution lock non-blockingly, proving no live process still owns the run. If the lock is held, the operation SHALL remain exposed in its live phase and that process SHALL not normalise, reconcile, resume or abandon it. The terminal frontend SHALL not open, normalise or request action state, and the browser server SHALL do so only to answer a review-action command inside the boundary of *Browser Review Actions Hold to the Trusted Boundary*.

When action state is requested and provider reconciliation is needed, the service SHALL first acquire and hold the operation's execution lock non-blockingly across the bounded provider reads and resulting journal transitions. Those reads SHALL require the provider still enabled, the canonical pull request still listed, the current snapshot to have been read under the freshly resolved environment/secure credential fingerprint, and that fingerprint and the snapshot actor to equal the operation stamp. They SHALL not require unchanged commits or decision capability, because their purpose includes classifying a write that raced a push or later capability change. They SHALL NOT trigger a provider mutation or move the operation into `running`.

Only an explicit Resume or Abandon action, in the desktop app or the browser skin, SHALL permit another provider mutation. Either action SHALL acquire and hold the operation's execution lock non-blockingly, re-read the operation under the nested action-store lock, and release that store lock before any durable-credential authorisation read. Resume SHALL be available only when the first unresolved ledger step is eligible for another attempt; it SHALL repeat current authorisation, durably persist its transition before writing, skip every confirmed ledger entry and stop at the first unresolved step. When a read cannot prove whether an attempted write landed, the operation SHALL remain paused and SHALL NOT infer absence. Abandon SHALL preserve the receipt of every confirmed or uncertain provider effect. When provider cleanup is not currently authorised, its result is uncertain or GitHub content is foreign, Abandon SHALL still make the local terminal transition, SHALL identify the provider state that may require manual handling and SHALL send no further cleanup mutation.

After a completed submission, the service SHALL invalidate the affected cached detail, arrange an ordinary provider read, and publish action state as submitted. Submitted conversation and threads SHALL then return through the same pull-request detail model as provider content created outside SpecForge.

The durable transition that records the submission SHALL, in the same write, take what it posted out of the current draft when that draft still has the frozen draft's UUID: every item it holds exactly as frozen, the summary when it is still the frozen one, and the decision, reset to Comment, when it is still the frozen one. Content added or edited after the freeze SHALL stay for a later submission, and a draft that Start over put in place SHALL be left untouched. When the draft changed it SHALL take one new revision and its invalidation SHALL be published. The cached detail SHALL be invalidated before any window is told of the submission.

A view that learns of a submission while open, in its own window or tab or another, SHALL read the detail again under the freshness rule, and SHALL read action state again whenever a detail read lands, since action state answers from the cached detail that read replaces. Neither read SHALL send a provider mutation.

#### Scenario: Restart never resumes by itself

- **WHEN** SpecForge starts with a journal whose last phase was running
- **THEN** the operation is paused only after no live process holds its execution lock
- **AND** startup sends no provider mutation

#### Scenario: A fenced operation can be abandoned locally

- **WHEN** a replacement credential no longer authorises cleanup of a paused operation and the reviewer activates Abandon
- **THEN** the operation becomes locally abandoned with its confirmed and uncertain effects retained
- **AND** no provider mutation is sent and provider-side manual handling is reported

#### Scenario: Reconciliation confirms but does not continue

- **WHEN** a native window reads a paused operation and a provider read proves its attempting item already exists
- **THEN** that item becomes confirmed in the ledger
- **AND** the next mutation waits for the reviewer to activate Resume

#### Scenario: An uncertain effect is partial but not retryable

- **WHEN** bounded reconciliation cannot prove whether an attempted write landed after an earlier item was confirmed
- **THEN** the operation remains paused and exposes a partial result with the uncertain effect
- **AND** Resume is unavailable for that step while Abandon remains available

#### Scenario: Completion refreshes through the read model

- **WHEN** a review submission completes
- **THEN** its cached pull-request detail is invalidated and read again
- **AND** the submitted review content is not injected directly into the detail as an optimistic provider result

#### Scenario: Submitted content leaves the draft

- **WHEN** a draft holding one inline comment and a summary is submitted unchanged
- **THEN** the current draft keeps its UUID, takes the next revision and holds no item, no summary and the Comment decision
- **AND** a second Submit has nothing of the first review to post again

#### Scenario: Edits made during the run survive completion

- **WHEN** the reviewer edits one frozen comment and adds another while the frozen operation runs, and it then completes
- **THEN** the edited and the added comments remain in the draft
- **AND** the comments posted exactly as frozen do not

#### Scenario: An open view recovers its controls after completion

- **WHEN** a native view is open while a submission of its pull request completes
- **THEN** it reads the detail again and shows the submitted threads
- **AND** once that read lands its action state is no longer blocked for a current read

### Requirement: Review Operations Respect Provider Failure Boundaries

Every review-operation request SHALL use the provider integration's credential-safe HTTP transport, official host, no-redirect rule, shared rate-limit deadlines and existing per-provider in-flight gate. Immediately before admission it SHALL pass the enabled, current-row, trusted-identifier, credential-generation, fresh-fingerprint and actor checks in *Current State Authorises Every Draft and Submission Boundary*, including changes committed by another desktop process. Action requests SHALL NOT use an ambient proxy and SHALL NOT bypass a deadline set by the poller, a pull-request read or an earlier action reply. They SHALL be journalled separately from the pull-request detail hourly budget and SHALL NOT consume that hourly read budget; a review item SHALL not be refused merely because read budget is exhausted.

A rate-limited response SHALL set the applicable existing provider deadline, stop the current run and leave the next unresolved step paused until both the deadline has passed and the reviewer explicitly resumes. A credential or insufficient-permission response SHALL stop the run, report a non-retryable authorisation reason for the stamped credential and send no later mutation. Repeating the operation with that credential SHALL be unavailable. Saving a different credential SHALL fence the frozen operation under *Current State Authorises Every Draft and Submission Boundary* rather than silently transferring its authority; continuing under the new credential requires locally abandoning the old operation, explicitly starting over with a fresh empty draft, re-authoring any desired content after inspecting the retained receipt, and confirming that new draft. A stale commit or invalid anchor response SHALL stop the run as stale so recovery never retries it against another line. Transport failures and malformed success bodies SHALL be ambiguous until the provider-specific reconciliation read decides them. Provider reconciliation reads SHALL use the ten-page/100-object and 10-MiB response bounds specified by the provider protocols; exhausting one SHALL remain uncertain rather than prove absence. Raw response bodies and secrets SHALL NOT be persisted in the journal.

#### Scenario: A shared deadline blocks an action request

- **WHEN** GitHub's applicable GraphQL deadline or BitBucket's provider deadline still holds and the reviewer activates Resume
- **THEN** no action request is sent before the deadline
- **AND** the operation remains paused with the local time at which it can be resumed

#### Scenario: A rate limit stops later items

- **WHEN** a provider rate-limits the second item of a multi-item operation
- **THEN** the shared provider deadline is set and no third item is attempted
- **AND** the second item is reconciled before any later explicit resume can retry it

#### Scenario: A permission failure is not retried

- **WHEN** the provider refuses a review mutation because the active token lacks review-write permission
- **THEN** the operation reports the permission failure and sends no later mutation
- **AND** replacing the credential does not transfer the frozen operation; the reviewer must locally abandon it, Start over with a fresh empty draft and explicitly confirm newly authored content

#### Scenario: Read budget does not erase a confirmed action

- **WHEN** the pull-request detail hourly budget is exhausted after the reviewer confirmed an otherwise authorised review
- **THEN** the action protocol remains governed by provider deadlines and its own durable ledger
- **AND** no action item is counted as a detail read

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

### Requirement: Application Commands Are Granted Per Window Kind

The Tauri application manifest SHALL register every application command in the invoke handler: all 83 handlers that predate this capability and every review-action handler added by it. Once command ACL enforcement is active, capabilities SHALL grant commands by window kind rather than matching the main and reader windows together.

The main window SHALL receive the commands its complete application surface uses. `pull-request-*` windows SHALL receive only pull-request reads, local review-progress operations, their checked link/window operations and review-action operations. `reader-*` windows SHALL receive only document read/watch, checked-link and reader-window operations. `image-*` windows SHALL receive only the image read and window operations they use. Reader and image capabilities SHALL grant no review-action command. Plugin permissions and application-command permissions SHALL both remain least-privilege.

#### Scenario: Every registered command has a manifest entry

- **WHEN** the invoke handler and `AppManifest::commands` are compared
- **THEN** every one of the 83 existing handlers and every new review handler appears exactly once in the manifest
- **AND** no manifest command lacks a registered handler

#### Scenario: Pull-request windows can review without broad plugins

- **WHEN** a native pull-request window is opened
- **THEN** its pull-request read, progress and review commands succeed
- **AND** its capability still grants no autostart, notification, menu or tray plugin permission

#### Scenario: Reader and image windows cannot invoke review actions

- **WHEN** a reader or image window invokes any review-action command directly
- **THEN** Tauri refuses the invocation before the service method runs

### Requirement: Pull-Request Reviews in the Desktop App and the Browser Skin

The native desktop application and the browser skin SHALL let a reviewer prepare and submit a pull-request review, with the same contents and the same decisions. One review SHALL contain:

- an optional summary;
- zero or more comments on one current diff line or on a range of lines of one side within one hunk;
- zero or more replies to existing review threads; and
- one explicit decision: Comment, Approve or Request changes, subject to the current pull request's capabilities.

The center-pane and detached-window presentations of a pull request SHALL offer the same review actions, and so SHALL the browser skin, inside the boundary of *Browser Review Actions Hold to the Trusted Boundary*. The desktop app and the browser skin SHALL work on the one current draft of a pull request, through the shared application service and its action store. The terminal frontend SHALL offer no review composer and no operation that writes to a provider. A review SHALL NOT merge, close, decline or reopen a pull request, or resolve or reopen a thread; those happen only through *Immediate Pull-Request Actions*. SpecForge SHALL expose no action that creates a first-class structured suggestion item, or changes repository content or local git state. User-authored comment Markdown remains opaque prose and SHALL NOT be rewritten or censored merely because a provider may render some Markdown sequence specially.

#### Scenario: Both native pull-request presentations can review

- **WHEN** an actionable pull request is shown in the native main window and in its native pull-request window
- **THEN** both presentations offer the same draft and review controls
- **AND** an edit in either presentation reaches the other through the shared application service

#### Scenario: The browser skin can review

- **WHEN** the same pull request is opened in the browser skin of a server bound to loopback
- **THEN** it offers the draft and review controls the native presentations offer, with the same decisions
- **AND** the draft it reads and edits is the draft the desktop app shows

#### Scenario: The terminal offers no review action

- **WHEN** the terminal frontend is used
- **THEN** it offers no review composer and no provider-write operation
- **AND** it reads no review-action state

#### Scenario: No merge action exists

- **WHEN** every pull-request review action is inspected
- **THEN** none merges, declines, closes or reopens the pull request, or resolves or reopens a thread, as part of submitting a review
- **AND** no action changes a branch's content or modifies local work

### Requirement: Review Action State Synchronises Every Review Surface

The application service SHALL publish review-action invalidations on a broadcast separate from cache events and `ServiceNotice`. Each invalidation SHALL carry only the canonical pull-request reference and the non-secret draft revision or operation phase. The Tauri shell SHALL forward this broadcast to native windows, and the web server SHALL forward it to browser tabs over its event stream (see the *Event Transport Reproduces the Frontend Event Contract* requirement in the `web-ui` capability). Both SHALL use the one event name, `review-action-changed`, and the one payload the application layer defines for it. The terminal frontend SHALL NOT subscribe to it.

The main and detached pull-request windows, and every browser tab showing the pull request, SHALL re-read action state after the event and SHALL show the same current draft revision, blocked reason, progress ledger, partial result, stale recovery state and submitted receipt. Draft prose SHALL NOT be carried in the event. A receiver that missed an event SHALL obtain current state on mount. The broadcast is per process: a surface served by another process SHALL obtain current state on its next read, and until then the optimistic revision SHALL refuse its stale write.

#### Scenario: A detached-window edit reaches the main window

- **WHEN** a reviewer stores an edit in a detached pull-request window
- **THEN** the main window receives a native action invalidation for that pull request
- **AND** it re-reads and shows the new revision

#### Scenario: A desktop edit reaches a browser tab

- **WHEN** a reviewer stores an edit in a native window while a tab served by that application's web server shows the same pull request
- **THEN** the tab receives `review-action-changed` for that pull request over the event stream
- **AND** it re-reads and shows the new revision

#### Scenario: A browser edit reaches the native windows

- **WHEN** a reviewer stores an edit in a browser tab served by the desktop app's web server
- **THEN** the main and detached windows showing that pull request receive the native action invalidation
- **AND** they re-read and show the new revision

#### Scenario: The event contains no prose

- **WHEN** an action invalidation is inspected
- **THEN** it contains a pull-request reference and revision or phase only
- **AND** it contains no summary, comment, reply or credential-derived value

### Requirement: Browser Review Actions Hold to the Trusted Boundary

The web server SHALL answer a review-action command, meaning any of the eight it shares with the desktop and the three submission commands of its own (see the *Command Transport Mirrors the In-Process Command Surface* requirement in the `web-ui` capability), only when both of the following hold:

- the server is bound to the loopback interface, so that it validates request authorities against its allowlist (see the *Localhost Trust Boundary* requirement in the `web-ui` capability); and
- the request carries an `Origin` header, which that validation has by then accepted.

Any other review-action request SHALL be answered 403 with a plain error, before any application-service method runs and before the action store is opened. A server bound to a non-loopback interface accepts any authority and is unauthenticated, so it SHALL refuse every review-action command whatever the request carries. Browser reviewing SHALL have no switch: inside the boundary it is always offered, and no setting, flag or environment variable SHALL offer it outside.

A server reached through Tailscale Serve is bound to loopback and is inside the boundary. A request bearing the trusted tailnet name SHALL be answered as a loopback request is, subject to the login allow-list when one is configured (see the *Tailscale Serve Access* requirement in the `web-ui` capability). The boundary is not authentication: every program on the serving machine that can reach the loopback port, and every login the allow-list admits, or every member of the tailnet when the list is empty, can review as the configured account.

The boundary SHALL NOT replace any check of *Current State Authorises Every Draft and Submission Boundary*: a request inside it SHALL still pass that authorisation at every draft and submission boundary. Provider credentials SHALL be set and cleared in the desktop app alone, and the web transport SHALL expose no credential setter or clearer on any bind.

#### Scenario: A loopback request with an accepted Origin is answered

- **WHEN** the server is bound to loopback and a review-action request arrives with a loopback `Host` and `Origin`
- **THEN** the command runs under the application service's own authorisation checks

#### Scenario: A request without an Origin is refused

- **WHEN** the server is bound to loopback and a review-action request arrives with no `Origin` header
- **THEN** the server answers 403
- **AND** no application-service method runs and the action store is not opened

#### Scenario: A non-loopback bind refuses every review-action command

- **WHEN** the standalone server is bound to a non-loopback interface and a request names any review-action command, with any `Origin`
- **THEN** the server answers 403 before any application-service method runs
- **AND** the action store is not opened or normalised, no draft is frozen and no provider request is created
- **AND** the commands that server serves for reading still answer

#### Scenario: Tailscale Serve is inside the boundary

- **WHEN** Tailscale Serve support is enabled and a visitor the login allow-list admits sends a review-action request bearing the tailnet `Host` and `Origin`
- **THEN** the command is answered as a loopback request's is
- **AND** a visitor the allow-list does not admit is refused before the command is considered

#### Scenario: Credentials stay with the desktop app

- **WHEN** a browser sends a command request naming a provider credential setter or clearer, on a loopback or a non-loopback bind
- **THEN** the server rejects it as unsupported
- **AND** neither application settings nor the operating-system credential store changes

### Requirement: An Empty Draft Follows the Commits

A stale draft that holds no summary and no item, and whose selected decision is Comment, SHALL be recovered onto the current commits by the application service when the pull request's review-action state is next read, with no reviewer action. This SHALL be the recovery of *Stale Commit Recovery Never Remaps an Inline Comment* and nothing else: it SHALL pass the same authorisation, with the draft's recorded credential fingerprint and actor still current; it SHALL create one new revision of the same draft on the current basis; it SHALL raise the review-action invalidation any draft write raises; and it SHALL send no provider request. When that authorisation refuses, the draft SHALL stay as stored and the state SHALL report the reason its boundaries are blocked for.

A draft that holds a summary or any item, placed or unplaced, SHALL NOT move this way, and neither SHALL a draft whose selected decision is Approve or Request changes: that decision was selected about the former commits, and it SHALL reach the current ones only through the explicit recovery. A state read of a draft already on the current commits SHALL write nothing.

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

#### Scenario: A selected approval waits for its reviewer

- **WHEN** a draft that holds no summary and no item has Approve selected, the branch receives a push, and the draft's state is read
- **THEN** its basis, revision and decision are unchanged, and the state reports stale commits and a stale basis
- **AND** the view states that commenting is off and offers the explicit recovery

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

### Requirement: Immediate Pull-Request Actions

The desktop app and the browser skin SHALL offer five actions that take effect at once, outside any review draft: resolve one review thread, reopen (unresolve) one resolved thread, merge the pull request with a merge commit, squashed or rebased (BitBucket: fast-forward), close it without merging (BitBucket: decline), and reopen a closed pull request on GitHub. BitBucket offers no reopen of a declined pull request, and SpecForge SHALL refuse it as unsupported before anything is authorised or sent.

Each action SHALL pass the same authorisation a new draft's creation passes, with the Comment capability, and SHALL be offered only while that capability is available. Merge and close SHALL further be offered only while the pull request is listed and its last read says it is open; reopen only for a GitHub pull request whose last read says it was closed without merging (see the *Pull-Request State and Reviewers* requirement in the `pull-request-viewer` capability). A pull request whose last read says merged SHALL offer none of the three and SHALL say it was merged. A pull request no longer listed while its last read says open SHALL offer none of the three, and SHALL say that it may have been merged or closed, or that the account's review is no longer requested, and that its page on its provider says where it stands. A thread action SHALL name a thread of the cached detail read under the current credential; a BitBucket thread is named by its root comment's number. Each action SHALL send exactly one provider request through the cleared review-action transport (fresh credential resolution and the identity gate before the header, the provider's shared deadlines, and the official BitBucket host guard). A GitHub merge SHALL carry the cached detail's head commit as the expected head, so a push after the last read makes GitHub refuse it. BitBucket's merge takes no expected head, so before it SpecForge SHALL read the pull request's current commits through the same cleared transport and SHALL send the merge only when they equal the cached detail's; any other answer SHALL refuse with nothing merged.

A merge and a close SHALL ask once more in the page before sending. No action SHALL be journalled or repeated by itself. Success SHALL drop the pull request's cached detail, and the view SHALL then read the pull request again. A refusal SHALL be shown beside the control that sent it: the gate's reason, a permission refusal, a rate limit, the provider's own message as text (at most 300 characters, control characters removed), or, when no readable answer arrived, that the outcome is unknown, after which the view reads the pull request again.

#### Scenario: Resolving a thread

- **WHEN** a reviewer who may comment on a pull request activates Resolve conversation on an unresolved thread
- **THEN** one request resolves that thread on the provider
- **AND** the view reads the pull request again and shows the thread resolved

#### Scenario: Unresolving a thread

- **WHEN** the reviewer activates Unresolve conversation on a resolved thread
- **THEN** one request reopens that thread, on BitBucket as a DELETE of the root comment's resolution

#### Scenario: A merge after a push is refused

- **WHEN** the reviewer confirms a GitHub merge and the branch received a push after the view's last read
- **THEN** the request names the head commit last read and GitHub refuses it
- **AND** the refusal is shown in GitHub's words and the cached detail is kept

#### Scenario: Merging asks once more in the page

- **WHEN** the reviewer activates Merge with Squash selected
- **THEN** the page asks to confirm the squash merge before any request is sent
- **AND** Cancel sends nothing

#### Scenario: BitBucket declines and cannot reopen

- **WHEN** a BitBucket pull request is closed from SpecForge
- **THEN** the request is BitBucket's decline
- **AND** no Reopen is offered for a BitBucket pull request that is no longer listed

#### Scenario: No answer is uncertain

- **WHEN** an action's request ends without a readable answer
- **THEN** the control says the outcome is unknown and nothing is sent again
- **AND** the view reads the pull request again

#### Scenario: Actions follow the review gate

- **WHEN** the provider is disabled or the credential changed since the pull request was listed
- **THEN** no action is offered, and one already requested is refused by the gate before anything is sent

#### Scenario: A BitBucket merge after a push is refused

- **WHEN** the reviewer confirms a BitBucket merge and the source branch received a push after the view's last read
- **THEN** the commit read before the merge names a different head and the merge is refused as stale commits
- **AND** no merge request is sent

#### Scenario: A merged pull request offers no reopen

- **WHEN** the view's last read says a GitHub pull request was merged
- **THEN** neither Merge, Close nor Reopen is offered
- **AND** the merge section says it was merged

#### Scenario: A closed GitHub pull request offers reopen

- **WHEN** the reviewer closes a listed GitHub pull request from SpecForge and the view's next read says it is closed
- **THEN** Reopen is offered
- **AND** neither Merge nor Close is offered

#### Scenario: A pull request that left the list while open offers nothing

- **WHEN** a GitHub pull request last read as open is no longer listed
- **THEN** no Merge, Close or Reopen is offered
- **AND** the merge section says it may have been merged or closed, or the review request withdrawn

### Requirement: Conversation Comment Actions

Both hosts SHALL offer, under *Immediate Pull-Request Actions*' rules, adding, replying to, editing and deleting a conversation comment. A BitBucket reply SHALL be threaded; a GitHub action naming a reply target SHALL be refused as unsupported. Edit and delete SHALL follow the comment's `viewerCanEdit` and `viewerCanDelete`.

#### Scenario: GitHub refuses a threaded reply
- **WHEN** an add on a GitHub pull request names a reply target
- **THEN** it is refused as unsupported and nothing is sent

#### Scenario: Adding a comment on GitHub
- **WHEN** a reviewer who may comment posts a conversation comment on a GitHub pull request
- **THEN** one `addComment` request names the pull request's trusted node id and the body
- **AND** the view reads the pull request again and shows the comment

#### Scenario: Replying on BitBucket
- **WHEN** the reviewer replies to conversation comment 41 on a BitBucket pull request
- **THEN** one POST to the pull request's comments carries the body and parent 41

#### Scenario: Who may edit or delete
- **WHEN** a detail is read
- **THEN** each GitHub conversation comment carries GitHub's own `viewerCanUpdate` and `viewerCanDelete`, and a review summary may be edited but never deleted
- **AND** a BitBucket conversation comment may be edited and deleted exactly when its author is the authenticated account and it is not deleted

#### Scenario: Editing another's comment is refused
- **WHEN** an edit or delete names a comment whose flag is false in the cached detail, or a comment not in the cached conversation
- **THEN** it is refused as not permitted, or as an unknown comment, and nothing is sent

#### Scenario: An empty or oversized body is refused
- **WHEN** an add, reply or edit carries a body empty after whitespace is ignored or over 30 KiB
- **THEN** it is refused as an invalid body before authorisation and nothing is sent

### Requirement: BitBucket General Comments Resolve

A BitBucket top-level conversation comment SHALL carry its resolution; replies, GitHub entries and review summaries SHALL carry none. Resolve and unresolve SHALL accept such a comment's number, sending the same `/comments/{id}/resolve` request a thread's root takes. Any other number SHALL be refused as an unknown thread, with nothing sent.

#### Scenario: Resolving a general comment
- **WHEN** a reviewer who may comment resolves top-level conversation comment 41 on a BitBucket pull request
- **THEN** one POST to comment 41's resolve endpoint is sent
- **AND** the view reads the pull request again and shows the comment resolved

#### Scenario: A reply cannot be resolved
- **WHEN** a resolve names conversation comment 42, a reply to 41
- **THEN** it is refused as an unknown thread and nothing is sent

#### Scenario: GitHub conversation comments carry no resolution
- **WHEN** a GitHub detail is read
- **THEN** every conversation entry's resolution is null

### Requirement: A Range Is Chosen on Its Lines

Wherever a new inline comment can be opened under a fine pointer, the reviewer SHALL be able to choose its range on the diff itself:

- **dragging** from one line's comment control over other lines' controls or number cells of the same side SHALL select from the pressed line to the line under the pointer, and releasing SHALL open a new comment on the later line with the earlier as its start;
- **shift-clicking** another line's comment control on the same side while a new comment is open SHALL set its range from the open comment's earlier end to the clicked line, the comment moving to the later of the two.

Either gesture SHALL clamp to the lines the existing range rule allows for the resulting line (see *Draft Items and Decisions Are Explicit and Valid*): a line outside them SHALL end the range at the nearest allowed line, and a line of the other side SHALL be ignored. A plain click SHALL open a single-line comment as before. The existing start-line choice SHALL remain in the comment's editor as the keyboard path, and SHALL show the range a gesture chose. While a new comment is open, the diff SHALL highlight the lines it covers (see the *Host Range Highlight* requirement in the `diff-view` capability). The gestures SHALL send nothing and SHALL store nothing until the comment is added, as today.

#### Scenario: Dragging across lines
- **WHEN** the reviewer presses new line 24's comment control and releases over new line 27 of the same hunk
- **THEN** a new comment opens on new line 27 starting at line 24
- **AND** new lines 24 to 27 are highlighted until the comment is added or cancelled

#### Scenario: Shift-clicking widens an open comment
- **WHEN** a new comment is open on new line 24 and the reviewer shift-clicks new line 30's comment control in the same hunk
- **THEN** the comment moves to new line 30 starting at line 24
- **AND** its start-line choice shows 24

#### Scenario: A drag past the hunk stops at its edge
- **WHEN** the reviewer drags from new line 24 to a line of the next hunk
- **THEN** the range ends at the last allowed line before the hunk's edge

#### Scenario: A plain click is unchanged
- **WHEN** the reviewer clicks a line's comment control without dragging or Shift
- **THEN** a single-line comment opens on that line
