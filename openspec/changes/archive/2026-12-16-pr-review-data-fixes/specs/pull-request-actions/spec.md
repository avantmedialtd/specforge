## MODIFIED Requirements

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
