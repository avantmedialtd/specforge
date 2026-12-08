## ADDED Requirements

### Requirement: Draft Visibility by Destination Repository
SpecForge SHALL include draft pull requests in its existing GitHub and BitBucket lists and links by default. Settings → Integrations SHALL allow hiding and restoring drafts independently per provider and destination repository. A saved choice SHALL apply to cached rows immediately and persist across restarts.

#### Scenario: An existing installation has no preference
- **WHEN** a provider returns a draft that qualifies for its feed
- **THEN** the draft appears alongside ready pull requests.

#### Scenario: Hide and restore a repository's drafts
- **WHEN** the reader disables draft visibility for one repository
- **THEN** only its draft rows and corresponding worktree links disappear
- **AND** the repository remains available in Settings even if every row was hidden
- **AND** enabling its switch restores the cached drafts.
