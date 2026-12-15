## MODIFIED Requirements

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

