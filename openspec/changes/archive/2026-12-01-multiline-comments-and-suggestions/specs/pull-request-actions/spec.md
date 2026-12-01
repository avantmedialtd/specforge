## MODIFIED Requirements

### Requirement: Draft Items and Decisions Are Explicit and Valid

A present summary and every inline-comment or reply body SHALL be stored exactly as the reviewer entered it and SHALL be rejected when it is empty after whitespace is ignored. Each body SHALL be at most 30 KiB (30 × 1024 bytes) when UTF-8 encoded, excluding SpecForge's temporary reconciliation marker, and one draft SHALL contain at most 100 comment/reply items in total. An inline comment SHALL identify exactly one current diff-file identity (its new path, or its old path when deleted), old/new side and current line in the draft's cached commit basis, and MAY name a start line on the same side: the start SHALL come strictly before the line, and every line of that side from the start to the line SHALL be shown within one hunk of the cached detail. A draft stored without a start line SHALL read as a single-line comment. A reply SHALL identify an existing provider thread/comment that the current detail reports as replyable. There SHALL be no structured suggestion item: a suggested change is Markdown in the body, and bodies remain opaque Markdown as *Pull-Request Reviews in the Desktop App and the Browser Skin* requires.

The service SHALL return provider-neutral capabilities for Comment, Approve, Request changes, inline comment and reply, each either available or unavailable with a reason, and SHALL validate the selected operation against them rather than trusting hidden or disabled controls. Comment SHALL require at least one non-empty summary or item. Approve SHALL permit an otherwise empty review. Request changes SHALL require at least one non-empty summary or item.

For current GitHub discovery, a review-requested pull request whose authenticated actor is not the author SHALL expose Comment, Approve and Request changes, while a pull request authored by the authenticated actor SHALL expose Comment but SHALL NOT expose self-approval or self-request-changes. A provider permission rejection SHALL stop submission as the provider failure boundary requires; capability visibility SHALL NOT turn a failed write into a retry. For current BitBucket discovery, which lists only the authenticated actor's authored pull requests, Comment SHALL be the only exposed decision. BitBucket Approve and Request changes SHALL remain unavailable until reviewer discovery supplies a row that authorises them.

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

- **WHEN** an actionable BitBucket row comes from the current authored-pull-request snapshot
- **THEN** Comment is the only available decision
- **AND** the implemented approval and request-changes protocols remain capability-gated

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

### Requirement: Immediate Pull-Request Actions

The desktop app and the browser skin SHALL offer five actions that take effect at once, outside any review draft: resolve one review thread, reopen (unresolve) one resolved thread, merge the pull request with a merge commit, squashed or rebased (BitBucket: fast-forward), close it without merging (BitBucket: decline), and reopen a closed pull request on GitHub. BitBucket offers no reopen of a declined pull request, and SpecForge SHALL refuse it as unsupported before anything is authorised or sent.

Each action SHALL pass the same authorisation a new draft's creation passes, with the Comment capability, and SHALL be offered exactly while that capability is available. A thread action SHALL name a thread of the cached detail read under the current credential; a BitBucket thread is named by its root comment's number. Each action SHALL send exactly one provider request through the cleared review-action transport (fresh credential resolution and the identity gate before the header, the provider's shared deadlines, and the official BitBucket host guard). A GitHub merge SHALL carry the cached detail's head commit as the expected head, so a push after the last read makes GitHub refuse it. BitBucket's merge takes no expected head, so before it SpecForge SHALL read the pull request's current commits through the same cleared transport and SHALL send the merge only when they equal the cached detail's; any other answer SHALL refuse with nothing merged.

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
