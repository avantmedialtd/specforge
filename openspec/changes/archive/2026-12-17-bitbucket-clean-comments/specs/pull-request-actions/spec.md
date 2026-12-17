## MODIFIED Requirements

### Requirement: BitBucket Submission Is Sequential and Durably Partial

A BitBucket operation SHALL perform immediate writes one at a time in deterministic order: inline comments and replies in frozen draft order, then a non-empty summary as a general comment, then the selected provider decision. Approve or Request changes SHALL always be the final write. Comment SHALL consist only of the content writes. Because BitBucket accepts no expected-head condition on these endpoints, immediately before every mutation the operation SHALL read the pull request and require its source and destination commits to equal the frozen basis; after every successful or ambiguous mutation result it SHALL read them again before continuing or permitting a retry. A changed commit SHALL stop the operation as stale. Any mutation that raced the change SHALL remain recorded as a confirmed or uncertain partial effect and SHALL never be rolled back or silently attached to another draft item.

Before each content mutation, the journal SHALL durably record that item as attempting. BitBucket inline comments, replies and summaries SHALL carry exactly the frozen Markdown without any SpecForge marker. A successful write SHALL be recorded with its provider comment id. After an ambiguous result and again before repeating a content POST, the service SHALL query the pull request's comments API, reading at most ten pages of 100 comments and at most 10 MiB for any one response body.

A match SHALL require the recorded actor, exact body and same target: inline path, side and line range, reply parent, or general comment. Deleted comments, ids known before submission and ids confirmed for other steps SHALL NOT count. An interrupted older submission MAY also match its exact previously prefixed body. Only a complete in-bound read SHALL confirm one match by provider id or allow another attempt after explicit Resume when absent. Multiple matches, a reached bound or an inconclusive read SHALL pause the operation without repeating the POST.

Before attempting or retrying a markerless approval or request-changes endpoint, the service SHALL read the recorded actor's participant state. The matching state SHALL confirm success without another POST; a state that proves the decision absent SHALL be attempted only after explicit Resume; ambiguous state SHALL cause no mutation.

Every confirmed write SHALL remain confirmed. A later failure SHALL produce a durable partial result listing succeeded, unresolved and failed items; Resume SHALL skip succeeded items, and Abandon SHALL not claim to undo visible BitBucket content.

#### Scenario: Review content is published verbatim

- **WHEN** a reviewer submits an inline comment, a reply and a summary
- **THEN** each BitBucket raw body is exactly the corresponding Markdown entered by the reviewer

#### Scenario: A late reply appears before Resume

- **WHEN** the first read after a timeout finds nothing but a fresh API read on Resume finds the actor's reply under the intended parent
- **THEN** the service records its provider id without another POST
- **AND** equal text by another author, under another parent or already known before the write does not count

#### Scenario: Matching text alone cannot prove an inline write

- **WHEN** two new comments match the actor, body, file, side and range or the API read cannot finish
- **THEN** the operation stays paused and sends no retry

#### Scenario: Decision is applied last

- **WHEN** a BitBucket operation contains two inline comments, one reply, a summary and an available Request-changes decision
- **THEN** the three items are attempted in draft order, followed by the summary
- **AND** Request changes is attempted only after all four content writes are confirmed

#### Scenario: A middle failure preserves earlier success

- **WHEN** the first of three immediate comments succeeds and the second reaches a run-stopping failure
- **THEN** the journal records the first comment's provider id and reports a partial result
- **AND** neither the third comment nor the decision is attempted in that run

#### Scenario: Resume never repeats a confirmed comment

- **WHEN** the reviewer resumes a partial operation whose first comment is confirmed and whose next step is eligible for retry
- **THEN** the first comment is skipped
- **AND** work starts at the first unresolved ledger entry after current authorisation succeeds

#### Scenario: An ambiguous approval is read before retry

- **WHEN** the approval request's response is lost
- **THEN** the service reads the recorded actor's participant state before any further approval POST
- **AND** a state already showing approval completes that ledger step without repeating the POST

#### Scenario: A push stops the next BitBucket write

- **WHEN** one immediate comment is confirmed and the pull request's source commit changes before the next item
- **THEN** the commit read before that item stops the operation as stale and sends no next mutation
- **AND** the first comment remains listed as a partial provider effect
