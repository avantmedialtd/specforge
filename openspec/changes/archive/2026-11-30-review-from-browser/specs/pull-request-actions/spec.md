## REMOVED Requirements

### Requirement: Desktop-Only Pull-Request Reviews

**Reason**: The browser skin now offers the same review composer as the desktop app, so this requirement's name and its scenario "Browser and terminal remain provider-read-only" no longer hold. `openspec archive` refuses a MODIFIED block that drops a live scenario, so the requirement is replaced rather than modified.

**Migration**: Replaced by *Pull-Request Reviews in the Desktop App and the Browser Skin*, which keeps a review's contents, the two native presentations, the terminal's lack of any review action and the list of actions SpecForge never offers. References to the old name in specs and code comments move to the new one.

### Requirement: Review Action State Synchronises Only Native Windows

**Reason**: Review-action invalidations now reach browser tabs over the event stream, so this requirement's name and its scenario "Served tabs receive no action event" no longer hold.

**Migration**: Replaced by *Review Action State Synchronises Every Review Surface*. The invalidation's payload is unchanged. Its event name and envelope are owned by the application layer, so the Tauri shell and the web server emit the same event.

## MODIFIED Requirements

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

A present summary and every inline-comment or reply body SHALL be stored exactly as the reviewer entered it and SHALL be rejected when it is empty after whitespace is ignored. Each body SHALL be at most 30 KiB (30 × 1024 bytes) when UTF-8 encoded, excluding SpecForge's temporary reconciliation marker, and one draft SHALL contain at most 100 comment/reply items in total. An inline comment SHALL identify exactly one current diff-file identity (its new path, or its old path when deleted), old/new side and current line in the draft's cached commit basis. A reply SHALL identify an existing provider thread/comment that the current detail reports as replyable. This slice SHALL accept no start line, multiline range or structured suggestion item; bodies remain opaque Markdown as *Pull-Request Reviews in the Desktop App and the Browser Skin* requires.

The service SHALL return provider-neutral capabilities for Comment, Approve, Request changes, inline comment and reply, each either available or unavailable with a reason, and SHALL validate the selected operation against them rather than trusting hidden or disabled controls. Comment SHALL require at least one non-empty summary or item. Approve SHALL permit an otherwise empty review. Request changes SHALL require at least one non-empty summary or item.

For current GitHub discovery, a review-requested pull request whose authenticated actor is not the author SHALL expose Comment, Approve and Request changes, while a pull request authored by the authenticated actor SHALL expose Comment but SHALL NOT expose self-approval or self-request-changes. A provider permission rejection SHALL stop submission as the provider failure boundary requires; capability visibility SHALL NOT turn a failed write into a retry. For current BitBucket discovery, which lists only the authenticated actor's authored pull requests, Comment SHALL be the only exposed decision. BitBucket Approve and Request changes SHALL remain unavailable until reviewer discovery supplies a row that authorises them.

#### Scenario: A comment is anchored to one current line

- **WHEN** the reviewer adds a comment to new line 27 of `src/api.ts`
- **THEN** the draft item records `src/api.ts`, the new side and line 27 under the current head/base basis
- **AND** it records no range or suggestion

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

- **WHEN** an actionable BitBucket row comes from the current authored-pull-request snapshot
- **THEN** Comment is the only available decision
- **AND** the implemented approval and request-changes protocols remain capability-gated

### Requirement: Native Confirmation Freezes One Exact Draft Revision

In the desktop app the initial submission path SHALL exist only as a native Tauri command. It SHALL validate and freeze the caller's expected draft revision as a private native value before showing an operating-system confirmation. The confirmation SHALL name the provider, repository, pull-request number, decision, whether a summary is present, the number of inline comments and replies, and that edits made to the draft after it opened will not be included. It SHALL NOT show the revision number, which belongs to the operation journal rather than the reviewer.

In the browser skin the initial submission path SHALL be three commands that exist on the web transport alone. `prepare_review_submission` SHALL validate and freeze the caller's expected draft revision as the native command does, hold the frozen value in the web server's memory under a fresh random id, and answer that id and the confirmation's text and nothing else. The text SHALL be the words the operating-system confirmation shows, produced by one function in the application layer that both transports call. The page SHALL show that text in place of its Submit control, with a Submit review action and a Cancel action, and SHALL keep the draft form locked until the reviewer answers. `confirm_review_submission` SHALL take the freeze held under its id out of the server, so that an id is accepted at most once, and SHALL run the acceptance below on it; an unknown, used or expired id SHALL be refused with a plain error and SHALL send nothing. `cancel_review_submission` SHALL drop the freeze held under its id and SHALL succeed whether or not one was held. The frozen draft and its prose SHALL NOT cross the wire in either direction.

The web server SHALL hold at most one freeze per canonical pull request, a later prepare for the same pull request replacing the earlier one; at most 32 freezes in all, the oldest being dropped for a new one; and each freeze for at most 10 minutes. A held freeze is transport state: it SHALL NOT be persisted and SHALL NOT outlive the server process.

Cancelling or dismissing the confirmation, or letting a browser confirmation expire or be replaced, SHALL create no operation journal and send no provider mutation. Accepting it, natively or through `confirm_review_submission`, SHALL allocate the operation id and acquire that operation's execution lock first. While holding it, acceptance SHALL repeat current authorisation, releasing any settings lock before it takes the action-store lock. It SHALL then atomically verify that the current draft still has the frozen draft's UUID, that the frozen revision has not already been confirmed, and that the canonical pull request has no other unfinished operation. A later revision of that same draft UUID SHALL not invalidate the frozen value, but a Start over replacement SHALL. Acceptance SHALL durably persist an operation in its `running` phase containing the complete frozen revision before the first provider mutation; the mandatory pre-request gate SHALL catch a credential or provider-state change that occurs after acceptance's authorisation read. At most one unfinished operation SHALL exist for a canonical pull request, and a draft revision SHALL belong to at most one operation. Every mutation in that operation SHALL use the frozen content and order; a later draft revision SHALL NOT alter it. Draft edits MAY continue while the frozen operation runs, but submitting their newer revision SHALL wait until the older operation is submitted or abandoned and SHALL require a new freeze and confirmation.

An interrupted operation that was already confirmed SHALL require an explicit Resume action, in the desktop app or the browser skin, before another mutation. Resume SHALL re-authorise the unchanged frozen operation but SHALL NOT silently substitute the current draft or create a new confirmation for different content.

#### Scenario: Cancelling writes nothing

- **WHEN** the reviewer reaches native confirmation and cancels it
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

- **WHEN** two native windows open confirmation for revision 12 and both accept
- **THEN** exactly one acceptance persists an operation and may begin provider work
- **AND** the other is refused before any second journal or provider mutation is created

#### Scenario: Start over invalidates an older open confirmation

- **WHEN** confirmation is open for one draft UUID and another window replaces that draft through Start over before acceptance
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
- **THEN** its answer holds the confirmation id and the text the operating-system confirmation would show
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

## ADDED Requirements

### Requirement: Pull-Request Reviews in the Desktop App and the Browser Skin

The native desktop application and the browser skin SHALL let a reviewer prepare and submit a pull-request review, with the same contents and the same decisions. One review SHALL contain:

- an optional summary;
- zero or more comments on one current diff line;
- zero or more replies to existing review threads; and
- one explicit decision: Comment, Approve or Request changes, subject to the current pull request's capabilities.

The center-pane and detached-window presentations of a pull request SHALL offer the same review actions, and so SHALL the browser skin, inside the boundary of *Browser Review Actions Hold to the Trusted Boundary*. The desktop app and the browser skin SHALL work on the one current draft of a pull request, through the shared application service and its action store. The terminal frontend SHALL offer no review composer and no operation that writes to a provider. SpecForge SHALL expose no review action that merges, closes or declines a pull request, resolves or reopens a thread, creates a multiline range or first-class structured suggestion item, or changes repository content or git state. User-authored comment Markdown remains opaque prose and SHALL NOT be rewritten or censored merely because a provider may render some Markdown sequence specially.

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
- **THEN** none can merge, decline or close the pull request, change a branch, resolve or reopen a thread, or modify local work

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

The web server SHALL answer a review-action command, meaning any of the seven it shares with the desktop and the three submission commands of its own (see the *Command Transport Mirrors the In-Process Command Surface* requirement in the `web-ui` capability), only when both of the following hold:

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
