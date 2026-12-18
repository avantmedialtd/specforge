## MODIFIED Requirements

### Requirement: Automatic Preview Loads Preserve Review State

Automatic withheld-file and changed-image loads SHALL use the existing commit-pinned readers and their cache, provider backoff, admission and credential rules. They SHALL retain original counts and fallback links. Automatic loading SHALL NOT alter the eager line/byte budgets, the 8 MiB requested-file ceiling, image ceilings, review marks, skip rules or an open comment editor's text.

Loading SHALL NOT expand a collapsed section, mark a file/hunk viewed, include a skipped file or remove rendered file sections through filtering. Explicitly opening a skipped section SHALL allow eligible automatic previews without changing its skipped state. New text hunks SHALL receive the same progress reconciliation and line-slot anchoring as a manual load, with concurrent progress reads coalesced without losing the final state.

Automatic insertions SHALL preserve the reader's visible content anchor, focus, selection and live editor identity. A stale batch of file/image outcomes for one old model SHALL trigger at most one detail refresh, not one refresh per queued item. Embedded-content stale/failure outcomes SHALL not by themselves refresh the PR.

#### Scenario: A cached withheld diff loads without network
- **WHEN** automatic large diffs are on and a cache-backed withheld file becomes eligible
- **THEN** it loads through the existing per-file reader without a provider request
- **AND** counts, progress marks and open comment editors remain unchanged

#### Scenario: Truly too-large content is not retried automatically
- **WHEN** a file is too large to preview or a withheld file's load discovers the hard ceiling
- **THEN** automation sends no further load for that file
- **AND** the existing provider fallback link remains available

#### Scenario: Peeking at a skipped file changes no review intent
- **WHEN** the reader explicitly expands a skipped section with automatic previews enabled
- **THEN** its eligible content can load without including it or marking it viewed

#### Scenario: A load above the reader keeps their place
- **WHEN** an automatic diff or image preview replaces a placeholder above a focused inline draft
- **THEN** the current readable anchor and draft focus remain in place
- **AND** the editor remains the same mounted instance with its unsent text

#### Scenario: Several stale reads request only one refresh
- **WHEN** multiple automatic reads for the same rendered model are refused as changed
- **THEN** that presentation requests at most one refresh for that old model
- **AND** no old result is applied to the replacement model
