## ADDED Requirements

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
