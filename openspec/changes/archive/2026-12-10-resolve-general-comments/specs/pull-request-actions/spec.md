## ADDED Requirements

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
