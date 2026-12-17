## Context

BitBucket supports immediate comment writes. The existing journal already queries comments after a lost response, on recovery and before Resume, but looks only for an embedded token.

## Goals / Non-Goals

Preserve Markdown byte for byte and keep retry decisions consistent across all three paths. Do not edit old posts or change the participant-based decision flow.

## Decisions

### Match a frozen write using the comments API

Use the recorded stable actor, raw body, and parent or inline coordinates. A summary has neither. Text alone would treat replies in unrelated threads as successful. Reuse the existing authenticated page budget and require complete reads. For older journals accept the exact old prefixed form on read only.

### Remember prior IDs

Save comment ids from the credential-bound detail at acceptance and exclude them and earlier confirmed ids during reconciliation. A timestamp cutoff would depend on clock synchronisation. An extra API scan on every normal submission would add latency and make long conversations impossible to review.

## Risks / Trade-offs

- An identical comment posted independently after the cached snapshot is indistinguishable from the attempted write. Pause on multiple candidates and never automatically retry.
- Missing metadata could produce false absence. Treat malformed candidates or incomplete pagination as inconclusive.
- Older journals lack the baseline. Default the field on read and retain compatibility with previously posted content.
