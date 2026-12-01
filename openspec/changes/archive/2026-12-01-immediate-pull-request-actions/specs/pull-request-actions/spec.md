## ADDED Requirements

### Requirement: Immediate Pull-Request Actions

The desktop app and the browser skin SHALL offer five actions that take effect at once, outside any review draft: resolve one review thread, reopen (unresolve) one resolved thread, merge the pull request with a merge commit, squashed or rebased (BitBucket: fast-forward), close it without merging (BitBucket: decline), and reopen a closed pull request on GitHub. BitBucket offers no reopen of a declined pull request, and SpecForge SHALL refuse it as unsupported before anything is authorised or sent.

Each action SHALL pass the same authorisation a new draft's creation passes, with the Comment capability, and SHALL be offered exactly while that capability is available. A thread action SHALL name a thread of the cached detail read under the current credential; a BitBucket thread is named by its root comment's number. Each action SHALL send exactly one provider request through the cleared review-action transport (fresh credential resolution and the identity gate before the header, the provider's shared deadlines, and the official BitBucket host guard). A GitHub merge SHALL carry the cached detail's head commit as the expected head, so a push after the last read makes GitHub refuse it.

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

## MODIFIED Requirements

### Requirement: Pull-Request Reviews in the Desktop App and the Browser Skin

The native desktop application and the browser skin SHALL let a reviewer prepare and submit a pull-request review, with the same contents and the same decisions. One review SHALL contain:

- an optional summary;
- zero or more comments on one current diff line;
- zero or more replies to existing review threads; and
- one explicit decision: Comment, Approve or Request changes, subject to the current pull request's capabilities.

The center-pane and detached-window presentations of a pull request SHALL offer the same review actions, and so SHALL the browser skin, inside the boundary of *Browser Review Actions Hold to the Trusted Boundary*. The desktop app and the browser skin SHALL work on the one current draft of a pull request, through the shared application service and its action store. The terminal frontend SHALL offer no review composer and no operation that writes to a provider. A review SHALL NOT merge, close, decline or reopen a pull request, or resolve or reopen a thread; those happen only through *Immediate Pull-Request Actions*. SpecForge SHALL expose no action that creates a multiline range or first-class structured suggestion item, or changes repository content or local git state. User-authored comment Markdown remains opaque prose and SHALL NOT be rewritten or censored merely because a provider may render some Markdown sequence specially.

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
