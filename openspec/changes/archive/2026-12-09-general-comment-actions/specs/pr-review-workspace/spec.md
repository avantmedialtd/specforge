## ADDED Requirements

### Requirement: The Conversation Takes Comments

While the immediate actions are available, Discussion's conversation SHALL end with a comment box that posts a new conversation comment, and each comment SHALL offer Reply, and Edit and Delete where it allows them. Reply SHALL open a box under the comment on BitBucket, and on GitHub fill the comment box with the comment quoted. Delete SHALL ask in place first. A refusal SHALL show beside its control.

#### Scenario: Commenting from Discussion
- **WHEN** the reader writes in the conversation's comment box and activates Comment
- **THEN** the comment is posted, the box empties, and the conversation shows it once the pull request is read again
- **AND** a post that fails keeps the box's text and shows the refusal beside it

#### Scenario: Quoting a reply on GitHub
- **WHEN** the reader activates Reply on a GitHub conversation comment by ada
- **THEN** the comment box holds that comment's body as a Markdown quote attributed to ada, and focus moves to it

#### Scenario: Editing in place
- **WHEN** the reader activates Edit on their own comment
- **THEN** its body is replaced by an editor holding it, with Save and Cancel, and the byte count shows from 90% of the limit

#### Scenario: Deleting asks first
- **WHEN** the reader activates Delete on their own comment
- **THEN** the comment asks Delete this comment? with Delete and Cancel, focus on Cancel, and nothing is sent until Delete

#### Scenario: Unavailable actions offer nothing
- **WHEN** the review gate refuses, or the provider is disabled
- **THEN** the conversation shows no comment box, Reply, Edit or Delete
