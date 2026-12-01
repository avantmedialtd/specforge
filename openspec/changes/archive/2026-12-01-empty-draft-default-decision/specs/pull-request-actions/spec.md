## MODIFIED Requirements

### Requirement: An Empty Draft Follows the Commits

A stale draft that holds no summary and no item, and whose selected decision is Comment, SHALL be recovered onto the current commits by the application service when the pull request's review-action state is next read, with no reviewer action. This SHALL be the recovery of *Stale Commit Recovery Never Remaps an Inline Comment* and nothing else: it SHALL pass the same authorisation, with the draft's recorded credential fingerprint and actor still current; it SHALL create one new revision of the same draft on the current basis; it SHALL raise the review-action invalidation any draft write raises; and it SHALL send no provider request. When that authorisation refuses, the draft SHALL stay as stored and the state SHALL report the reason its boundaries are blocked for.

A draft that holds a summary or any item, placed or unplaced, SHALL NOT move this way, and neither SHALL a draft whose selected decision is Approve or Request changes: that decision was selected about the former commits, and it SHALL reach the current ones only through the explicit recovery. A state read of a draft already on the current commits SHALL write nothing.

A review surface that holds an unsaved summary or decision edit when the draft moves to a newer revision SHALL save that edit onto the newer revision when that revision still holds the stored summary and decision the edit started from, and SHALL treat it as a revision conflict otherwise.

#### Scenario: A review round after a push starts unblocked

- **WHEN** a review was submitted, leaving its draft empty, the branch then receives a push, and a view reads the pull request and its review-action state
- **THEN** the draft keeps its UUID, takes the next revision and is on the current commits
- **AND** the state reports no blocking reason and no stale basis, so every commentable line offers its comment action

#### Scenario: A draft holding a summary waits for its reviewer

- **WHEN** a draft whose only content is a summary is stale and its state is read
- **THEN** its basis and revision are unchanged
- **AND** the state reports stale commits and a stale basis

#### Scenario: A refused recovery moves nothing

- **WHEN** an empty draft is stale and the pull request has left the provider's list when its state is read
- **THEN** the draft is unchanged and no invalidation is raised
- **AND** the state reports that the pull request is no longer listed

#### Scenario: A second read writes nothing

- **WHEN** the state of a draft that the previous read moved is read again
- **THEN** the draft keeps the revision that read gave it
- **AND** no invalidation is raised

#### Scenario: A summary being typed survives the move

- **WHEN** a reviewer has typed a summary that is not yet saved, the service moves the empty draft to its next revision, and the reviewer then leaves the field
- **THEN** the summary is saved as an edit of the moved revision
- **AND** the field still shows what was typed, with no conflict notice

#### Scenario: A selected approval waits for its reviewer

- **WHEN** a draft that holds no summary and no item has Approve selected, the branch receives a push, and the draft's state is read
- **THEN** its basis, revision and decision are unchanged, and the state reports stale commits and a stale basis
- **AND** the view states that commenting is off and offers the explicit recovery
