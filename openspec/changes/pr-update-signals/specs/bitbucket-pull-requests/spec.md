## ADDED Requirements

### Requirement: BitBucket Rows Carry Commit and Comment Signals

Each BitBucket row SHALL carry its pull request's head commit, from the listing's `source.commit.hash`, and its comment count, from the listing's `comment_count`, both read from the replies discovery already receives, with no new request and no change to the requested fields beyond what the listing returns by default. A value the listing does not carry SHALL be absent, never zero. BitBucket rows SHALL carry no commit count.

#### Scenario: A reply raises the count
- **WHEN** someone replies in a thread of a listed BitBucket pull request between refreshes
- **THEN** its row's comment count rises by one and no further request is sent
