# pull-request-actions Specification

## Purpose
Lets a reviewer act on a pull request on GitHub or BitBucket from the native desktop application or the browser skin: comment on one line or a range of lines, reply to a thread, approve or request changes, resolve a thread, comment in the conversation, and merge, close or reopen. Each is one action the reviewer explicitly sends, posted at once in one provider request; nothing is drafted, queued or retried. Every action re-checks the current credential, actor, listing and commits before its request, the browser skin's actions hold to the server's trusted boundary, and the terminal stays unable to write to a provider.

## Requirements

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

### Requirement: Browser Review Actions Hold to the Trusted Boundary

The web server SHALL answer a review-action command, meaning either of the two it shares with the desktop, `get_review_action_state` and `act_on_pull_request` (see the *Command Transport Mirrors the In-Process Command Surface* requirement in the `web-ui` capability), only when both of the following hold:

- the server is bound to the loopback interface, so that it validates request authorities against its allowlist (see the *Localhost Trust Boundary* requirement in the `web-ui` capability); and
- the request carries an `Origin` header, which that validation has by then accepted.

Any other review-action request SHALL be answered 403 with a plain error, before any application-service method runs. A server bound to a non-loopback interface accepts any authority and is unauthenticated, so it SHALL refuse every review-action command whatever the request carries. Browser reviewing SHALL have no switch: inside the boundary it is always offered, and no setting, flag or environment variable SHALL offer it outside.

A server reached through Tailscale Serve is bound to loopback and is inside the boundary. A request bearing the trusted tailnet name SHALL be answered as a loopback request is, subject to the login allow-list when one is configured (see the *Tailscale Serve Access* requirement in the `web-ui` capability). The boundary is not authentication: every program on the serving machine that can reach the loopback port, and every login the allow-list admits, or every member of the tailnet when the list is empty, can review as the configured account.

The boundary SHALL NOT replace any check of *Current State Authorises Every Action*: a request inside it SHALL still pass that authorisation before every provider request. Provider credentials SHALL be set and cleared in the desktop app alone, and the web transport SHALL expose no credential setter or clearer on any bind.

#### Scenario: A loopback request with an accepted Origin is answered

- **WHEN** the server is bound to loopback and a review-action request arrives with a loopback `Host` and `Origin`
- **THEN** the command runs under the application service's own authorisation checks

#### Scenario: A request without an Origin is refused

- **WHEN** the server is bound to loopback and a review-action request arrives with no `Origin` header
- **THEN** the server answers 403
- **AND** no application-service method runs

#### Scenario: A non-loopback bind refuses every review-action command

- **WHEN** the standalone server is bound to a non-loopback interface and a request names any review-action command, with any `Origin`
- **THEN** the server answers 403 before any application-service method runs
- **AND** no provider request is created
- **AND** the commands that server serves for reading still answer

#### Scenario: Tailscale Serve is inside the boundary

- **WHEN** Tailscale Serve support is enabled and a visitor the login allow-list admits sends a review-action request bearing the tailnet `Host` and `Origin`
- **THEN** the command is answered as a loopback request's is
- **AND** a visitor the allow-list does not admit is refused before the command is considered

#### Scenario: Credentials stay with the desktop app

- **WHEN** a browser sends a command request naming a provider credential setter or clearer, on a loopback or a non-loopback bind
- **THEN** the server rejects it as unsupported
- **AND** neither application settings nor the operating-system credential store changes

### Requirement: Immediate Pull-Request Actions

The desktop app and the browser skin SHALL offer five actions on a thread or on the pull request itself that take effect at once: resolve one review thread, reopen (unresolve) one resolved thread, merge the pull request with a merge commit, squashed or rebased (BitBucket: fast-forward), close it without merging (BitBucket: decline), and reopen a closed pull request on GitHub. BitBucket offers no reopen of a declined pull request, and SpecForge SHALL refuse it as unsupported before anything is authorised or sent.

Each action SHALL pass the authorisation of *Current State Authorises Every Action*, with the Comment capability, and SHALL be offered only while that capability is available. Merge and close SHALL further be offered only while the pull request is listed and its last read says it is open; reopen only for a GitHub pull request whose last read says it was closed without merging (see the *Pull-Request State and Reviewers* requirement in the `pull-request-viewer` capability). A pull request whose last read says merged SHALL offer none of the three and SHALL say it was merged. A pull request no longer listed while its last read says open SHALL offer none of the three, and SHALL say that it may have been merged or closed, or that the account's review is no longer requested, and that its page on its provider says where it stands. A thread action SHALL name a thread of the cached detail read under the current credential; a BitBucket thread is named by its root comment's number. Each action SHALL send exactly one provider request through the cleared review-action transport (fresh credential resolution and the identity gate before the header, the provider's shared deadlines, and the official BitBucket host guard). A GitHub merge SHALL carry the cached detail's head commit as the expected head, so a push after the last read makes GitHub refuse it. BitBucket's merge takes no expected head, so before it SpecForge SHALL read the pull request's current commits through the same cleared transport and SHALL send the merge only when they equal the cached detail's; any other answer SHALL refuse with nothing merged.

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

Either gesture SHALL clamp to the lines the existing range rule allows for the resulting line (see *Review Comments Post at Once*): a line outside them SHALL end the range at the nearest allowed line, and a line of the other side SHALL be ignored. A plain click SHALL open a single-line comment as before. The existing start-line choice SHALL remain in the comment's editor as the keyboard path, and SHALL show the range a gesture chose. While a new comment is open, the diff SHALL highlight the lines it covers (see the *Host Range Highlight* requirement in the `diff-view` capability). The gestures SHALL send nothing until the comment is posted.

#### Scenario: Dragging across lines
- **WHEN** the reviewer presses new line 24's comment control and releases over new line 27 of the same hunk
- **THEN** a new comment opens on new line 27 starting at line 24
- **AND** new lines 24 to 27 are highlighted until the comment is posted or cancelled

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

### Requirement: Current State Authorises Every Action

The service SHALL authorise every action that writes to a provider against current state, before anything is sent. Every action SHALL require all of the following:

- fresh credential resolution yields an environment or operating-system credential, not a legacy plaintext settings credential;
- the resolved credential has a stable non-secret fingerprint;
- the provider is enabled and its current non-stale snapshot was read with that fingerprint, supplies a stable authenticated actor id, and contains the canonical pull-request reference and trusted remote identifiers;
- the current detail cache entry was read under the current credential generation and fingerprint and supplies the pull request's current head and base commits; and
- the capability the action needs is currently available: inline comment for a comment on lines, reply for a thread reply, Approve or Request changes for a decision, and Comment for every other action.

Immediately before every provider request, including a commit read that precedes an action, the service SHALL freshly resolve the credential and re-check the enabled flag, credential generation, current snapshot membership and trusted identifiers, snapshot actor, and snapshot/resolved fingerprint against what the authorisation recorded. This check SHALL observe a credential replacement or clear committed by another desktop process rather than rely only on this process's in-memory generation. Failure of any check SHALL send no provider mutation and SHALL return a structured blocked reason. A display login or username alone SHALL NOT substitute for a stable actor id.

The service SHALL return provider-neutral capabilities for Comment, Approve, Request changes, inline comment and reply, each either available or unavailable with a reason, together with the current blocking reason if any, and SHALL validate every action against them rather than trusting hidden or disabled controls. Reading that state SHALL send nothing to a provider and SHALL read or write no file.

For GitHub and BitBucket alike, a review-requested pull request whose authenticated actor is known not to be the author SHALL expose Approve and Request changes, while a pull request authored by the authenticated actor, or a review-requested one whose author cannot be compared with the actor, SHALL NOT. A BitBucket row of the authored list SHALL expose neither; a BitBucket row of the review-requested list SHALL expose both on the terms above (see *Review-Requested Pull-Request Discovery* in the `bitbucket-pull-requests` capability).

#### Scenario: A pull request leaving the snapshot blocks an action

- **WHEN** a pull request leaves the provider's current snapshot and a comment on it is sent
- **THEN** the action is refused as no longer listed
- **AND** no provider mutation is sent

#### Scenario: A changed credential blocks an action

- **WHEN** the resolved credential changes after the pull request was listed, even to one for the same displayed login
- **THEN** the credential generation or fingerprint check refuses every action until the provider is read again under the new credential

#### Scenario: Legacy plaintext can read but cannot act

- **WHEN** the active credential came only from the legacy plaintext settings field
- **THEN** provider snapshots and pull-request details remain readable
- **AND** every action is refused until the credential is explicitly re-saved securely

#### Scenario: No current detail, no action

- **WHEN** the snapshot is current but no cached detail under the current generation establishes the pull request's head and base commits
- **THEN** the action state reports that a current read is required
- **AND** an action is refused with nothing sent

#### Scenario: The author cannot approve their own pull request

- **WHEN** the authenticated actor is the pull request's author
- **THEN** Approve and Request changes are reported unavailable with a reason
- **AND** a decision sent anyway is refused before any request

### Requirement: Review Comments Post at Once

A comment on the diff and a reply to a review thread SHALL each be one immediate action: sent to the provider when the reviewer sends it, under *Current State Authorises Every Action*, with nothing stored locally before or after. No comment or reply SHALL be held in a draft, batched with another, or sent again by itself.

A body SHALL be sent exactly as the reviewer entered it, SHALL be refused when it is empty after whitespace is ignored, and SHALL be at most 30 KiB (30 × 1024 bytes) when UTF-8 encoded. There SHALL be no structured suggestion item: a suggested change is Markdown in the body.

A comment on the diff SHALL identify one diff-file identity of the cached detail (its new path, or its old path when deleted), the old or new side, and a line, and MAY name a start line on the same side. The start SHALL come strictly before the line, and every line of that side from the start to the line SHALL be shown within one hunk of the cached detail's file. A reply SHALL name a thread the cached detail lists as replyable; a BitBucket thread is named by its root comment's number. An action naming any other line, range or thread SHALL be refused as a stale anchor before anything is sent.

On GitHub a comment on lines SHALL be one review submitted at once as a comment, holding that one thread and pinned to the cached detail's head commit, so a push after the last read makes GitHub refuse it. A reply SHALL be one reply to its thread. When the account already holds a pending review on the pull request, GitHub adds the reply to that review instead of publishing it; SpecForge SHALL then report that the reply is held in a pending review on GitHub, SHALL NOT report it posted, and SHALL NOT submit or delete that review.

On BitBucket a comment on lines SHALL be one inline comment, sent only after a read of the pull request's current commits through the same cleared transport shows them equal to the cached detail's; any other answer SHALL refuse with nothing posted. A reply SHALL be one comment whose parent is the thread's root comment, and needs no such read.

Success SHALL drop the pull request's cached detail, and the view SHALL then read the pull request again, so the comment shows as the provider holds it. A refusal SHALL be shown beside the editor that sent it, which SHALL keep what was typed. While one action of a pull request is in flight the view SHALL send no other.

#### Scenario: A comment on one line is posted at once

- **WHEN** the reviewer writes a comment on new line 27 of `src/api.ts` and sends it
- **THEN** one provider request posts it on that line
- **AND** the view reads the pull request again and shows it as a thread on line 27

#### Scenario: A comment across a range

- **WHEN** the reviewer sends a comment on new lines 24 to 27 of one hunk
- **THEN** the request names line 27 with line 24 as its start, on the new side

#### Scenario: A reply is posted at once

- **WHEN** the reviewer sends a reply on a replyable thread
- **THEN** one provider request adds it to that thread
- **AND** no draft, journal entry or pending item is created

#### Scenario: Whitespace is not a comment

- **WHEN** a comment or reply holding only whitespace, or one beyond 30 KiB, is sent
- **THEN** it is refused before any authorisation or request

#### Scenario: A line the last read does not show is refused

- **WHEN** an action names a line that is not in a hunk of the cached detail, a range that crosses hunks, or a thread the detail does not list as replyable
- **THEN** it is refused as a stale anchor
- **AND** nothing is sent

#### Scenario: A GitHub comment after a push is refused

- **WHEN** the branch received a push after the view's last read and the reviewer sends a comment on a line
- **THEN** the request names the head commit last read and GitHub refuses it
- **AND** the editor keeps the text and shows the refusal

#### Scenario: A BitBucket comment after a push is refused

- **WHEN** the source branch received a push after the view's last read and the reviewer sends a comment on a line
- **THEN** the commit read before the comment names a different head and the comment is refused as stale commits
- **AND** no comment is posted

#### Scenario: A reply GitHub holds in a pending review is not called posted

- **WHEN** the account holds a pending review on a GitHub pull request and the reviewer sends a thread reply
- **THEN** SpecForge says GitHub kept the reply in that pending review, to be submitted or discarded on GitHub
- **AND** it does not submit or delete the review

### Requirement: The Review Decision Is Its Own Action

Approving a pull request and requesting changes on it SHALL each be one immediate action, separate from every comment: sent when the reviewer chooses it, under *Current State Authorises Every Action* with the Approve or Request changes capability, with nothing stored locally. There SHALL be no Comment decision: a remark without a decision is a conversation comment (see *Conversation Comment Actions*).

On GitHub a decision SHALL be one review submitted at once with that event, pinned to the cached detail's head commit. It MAY carry a note, bounded as a comment body is; a request for changes SHALL carry one that is not blank, and SHALL be refused without one before anything is sent. On BitBucket a decision SHALL be the pull request's approve or request-changes mark, which carries no note; a BitBucket decision sent with a note SHALL be refused as unsupported.

The pull-request view SHALL offer the decision in one control of its own, apart from the comment editors, at the trailing edge of the pinned tab bar (see the *Review Outcome Control* requirement in the `pr-review-workspace` capability). It SHALL list both outcomes, each with the service's reason when it is unavailable, SHALL offer a note only where the provider takes one, and SHALL send only the outcome the reviewer chose with the control named after it. The control SHALL NOT be shown before the action state is read or while it reports a blocking reason. Success SHALL drop the cached detail and the view SHALL read the pull request again. SpecForge SHALL offer no action that withdraws a decision.

#### Scenario: Approving on GitHub

- **WHEN** a reviewer who may approve chooses Approve, with or without a note, and sends it
- **THEN** one request submits an approving review at the head commit last read
- **AND** the view reads the pull request again and shows the approval

#### Scenario: Requesting changes on GitHub needs words

- **WHEN** the reviewer chooses Request changes and the note is blank
- **THEN** the control does not send and says what is missing
- **AND** a blank request sent to the service anyway is refused before any provider request

#### Scenario: A BitBucket decision carries no note

- **WHEN** the reviewer opens the control on a BitBucket pull request
- **THEN** it offers no note
- **AND** the request is BitBucket's approve or request-changes mark with no body

#### Scenario: Comments do not wait for a decision

- **WHEN** the reviewer has posted three comments and never opens the outcome control
- **THEN** all three are already on the provider
- **AND** no decision is recorded

#### Scenario: The reviewer's own pull request

- **WHEN** the reviewer opens the control on a pull request they authored
- **THEN** both outcomes are shown unavailable with the service's reason
- **AND** nothing can be sent

### Requirement: Pull-Request Reviewing in the Desktop App and the Browser Skin

The native desktop application and the browser skin SHALL let a reviewer review a pull request with the same actions: comments on one current diff line or on a range of lines of one side within one hunk, replies to existing review threads, and an Approve or Request changes decision, each subject to the pull request's current capabilities and each sent at once.

The center-pane and detached-window presentations of a pull request SHALL offer the same actions, and so SHALL the browser skin, inside the boundary of *Browser Review Actions Hold to the Trusted Boundary*, through the shared application service. The terminal frontend SHALL offer no review control and no operation that writes to a provider. No comment or decision SHALL merge, close, decline or reopen a pull request, or resolve or reopen a thread; those happen only through *Immediate Pull-Request Actions*. SpecForge SHALL expose no action that creates a first-class structured suggestion item, or changes repository content or local git state. User-authored comment Markdown remains opaque prose and SHALL NOT be rewritten or censored merely because a provider may render some Markdown sequence specially.

#### Scenario: Both native presentations can review

- **WHEN** an actionable pull request is shown in the native main window and in its native pull-request window
- **THEN** both offer the same comment, reply and outcome controls

#### Scenario: The browser skin can review

- **WHEN** the same pull request is opened in the browser skin of a server bound to loopback
- **THEN** it offers the controls the native presentations offer, with the same outcomes

#### Scenario: The terminal offers no review action

- **WHEN** the terminal frontend is used
- **THEN** it offers no review control and no provider-write operation
- **AND** it reads no review-action state

#### Scenario: A comment changes nothing but the conversation

- **WHEN** a comment, a reply or a decision is sent
- **THEN** it does not merge, decline, close or reopen the pull request, or resolve or reopen a thread
- **AND** no branch content or local work changes

### Requirement: Action Invalidations Reach Every Review Surface

The application service SHALL publish a review-action invalidation after every action that took effect, on a broadcast separate from cache events and `ServiceNotice`. Each invalidation SHALL carry only the canonical pull-request reference. The Tauri shell SHALL forward this broadcast to native windows, and the web server SHALL forward it to browser tabs over its event stream (see the *Event Transport Reproduces the Frontend Event Contract* requirement in the `web-ui` capability). Both SHALL use the one event name, `review-action-changed`, and the one payload the application layer defines for it. The terminal frontend SHALL NOT subscribe to it. A refused action SHALL publish nothing.

The main and detached pull-request windows, and every browser tab showing the pull request, SHALL on the event read the pull request and its action state again. A receiver that missed an event SHALL obtain current state on mount. The broadcast is per process: a surface served by another process SHALL see the change on its next read.

#### Scenario: A comment posted in a detached window reaches the main window

- **WHEN** a reviewer posts a comment in a detached pull-request window
- **THEN** the main window showing that pull request receives the invalidation
- **AND** it reads the pull request again and shows the comment

#### Scenario: A desktop action reaches a browser tab

- **WHEN** a reviewer acts in a native window while a tab served by that application's web server shows the same pull request
- **THEN** the tab receives `review-action-changed` for that pull request over the event stream

#### Scenario: A browser action reaches the native windows

- **WHEN** a reviewer acts in a browser tab served by the desktop app's web server
- **THEN** the main and detached windows showing that pull request receive the invalidation

#### Scenario: The event names only the pull request

- **WHEN** an action invalidation is inspected
- **THEN** it contains a pull-request reference only
- **AND** it contains no comment, reply, note or credential-derived value

#### Scenario: A refused action is not announced

- **WHEN** an action is refused by the gate or by the provider
- **THEN** no invalidation is published

### Requirement: A Blocked Review Says Why Above the Content

While a pull request's review-action state reports a blocking reason, the pull-request view SHALL state above its Overview and Files content that commenting is off and why, as a status region. The statement SHALL appear in the native main window, the native pull-request window and the browser skin alike, and SHALL hold no control: reading the pull request again is the way on. While it shows, no line SHALL offer a comment, no thread a reply, and the review outcome control SHALL be absent.

The statement SHALL NOT appear while the state has not been read, while it reports no blocking reason, or while its reason is that a current read of the pull request is required, which is the state a view reads before its own read of the pull request lands.

#### Scenario: New commits explain the missing comment actions

- **WHEN** the branch has commits the view's last read did not hold and the Files tab is shown
- **THEN** the view states above the files that commenting is off because of the new commits, and to refresh
- **AND** no line offers a comment

#### Scenario: A blocked review offers no control

- **WHEN** the review is blocked because the credential changed
- **THEN** the view states that reason above its content
- **AND** the statement holds no control

#### Scenario: Opening a pull request shows no statement

- **WHEN** a view's state read answers that a current read of the pull request is required, before the view's own read lands
- **THEN** no statement is shown

### Requirement: The Retired Journal Is Left Alone

No frontend and no service method SHALL read, write, migrate or delete `pull-request-actions.json`, the journal the removed draft workflow kept in the shared config directory. A file left there by an earlier version SHALL stay byte for byte as it was, whatever it holds, and SHALL have no effect on any action or on the action state.

#### Scenario: An old journal survives an action

- **WHEN** the config directory holds a journal written by an earlier version and a reviewer posts a comment
- **THEN** the comment is posted as if the file were absent
- **AND** the file's bytes are unchanged

#### Scenario: A journal that does not parse blocks nothing

- **WHEN** the file holds bytes that are not JSON
- **THEN** the action state reports no blocking reason because of it
- **AND** the file is not moved aside
