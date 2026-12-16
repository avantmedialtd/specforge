## ADDED Requirements

### Requirement: GitHub Rows Carry Commit and Comment Signals

The poller's one constant query (*One Constant Read-Only Query*) SHALL also read, for each listed pull request, its head commit id, its commit count (the total of the commits connection the checks already read) and its total comment count (`totalCommentsCount`: conversation and review comments), adding no connection. Each row SHALL carry the three. A count GitHub does not report SHALL be absent, never zero.

#### Scenario: A push moves the head
- **WHEN** a listed pull request receives two commits between refreshes
- **THEN** its row's head commit changes and its commit count rises by two
- **AND** the refresh still sends exactly one request
