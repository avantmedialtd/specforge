## ADDED Requirements

### Requirement: The Conversation Resolves General Comments

While the immediate actions are available, a conversation comment that carries a resolution SHALL offer Resolve while unresolved and Unresolve while resolved, beside Reply. A resolved comment SHALL start folded to its heading, which says Resolved and offers Show comment; a read that changes its resolution SHALL start the fold over, so resolving folds it and unresolving opens it.

#### Scenario: Resolving from Discussion
- **WHEN** the reader activates Resolve on an unresolved top-level BitBucket comment
- **THEN** the comment is resolved and, once the pull request is read again, shows folded with Resolved and Show comment

#### Scenario: Showing a resolved comment
- **WHEN** the reader activates Show comment on a resolved comment
- **THEN** its body and Unresolve are shown

#### Scenario: Comments that cannot be resolved offer nothing
- **WHEN** a conversation comment carries no resolution, as a reply or any GitHub comment does
- **THEN** it offers no Resolve or Unresolve
