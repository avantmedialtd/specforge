## Context

The diff model carries hunks with three lines of context. Commit detail reads from local git (`openspec-core::git`), and its image read `commit_file_blobs` already reads a changed file's two versions in at most four git processes. The pull-request view reads from the provider: GitHub's file and image reads send contents GETs at the cached head or merge base, BitBucket's image read sends `src` GETs, and both are limited to listed pull requests and the cached detail's paths (`pull-request-viewer`: *Pull-Request Image Reads*; each provider's privacy requirement).

## Goals / Non-Goals

**Goals:**
- Expand hidden context in both hosts.
- One read per file.
- No new endpoint and no widening of what a read may name.

**Non-Goals:**
- Commenting on expanded lines (an inline comment must sit within a hunk: `pull-request-actions`, *Draft Items and Decisions Are Explicit and Valid*).
- Moving outdated or unrendered threads onto expanded lines.
- Expanding files the model withholds before they load.

## Decisions

### D1. Context comes from the new version alone

Context lines are identical on both sides, so the new version supplies their text. Old-side numbers follow from the hunk headers: the offset before hunk $$k$$ is $$\delta_k = \sum_{j<k} (\text{newCount}_j - \text{oldCount}_j)$$, the lines the earlier hunks added less those they removed, so a hidden new line $$n$$ before hunk $$k$$ (or after the last, with $$k$$ one past it) is old line $$n - \delta_k$$. The tempting $$\text{newStart}_k - \text{oldStart}_k$$ is off by one beside a hunk with an empty side, which git numbers by the line before it. A deleted file has no hidden context (its one hunk is the whole file), so it never reads.

- *Rejected: read both versions.* That would cost a second request (and on GitHub a compare for the merge base) for text the new version already holds.

### D2. One read per file, kept with the detail

- **Pull-request view.** The service keeps the text on the cached file under `keep_fetched`'s terms (same credential generation, same commits). A re-read reporting other commits drops it.
- **Commit detail.** The frontend keeps it per commit view. Local reads are cheap and commits do not change.
- **Ceilings.** Text past 8 MiB is refused, as is text holding a NUL byte or invalid UTF-8, with the same ceilings as a file read.

### D3. The pull-request text read is a narrower file read

| Provider | Request |
|---|---|
| GitHub | `GET …/contents/{new path}?ref={head}`, raw media type |
| BitBucket | `GET …/src/{head}/{new path}` |

The request sends no compare and no merge base. A path with a `.` or `..` segment is unavailable and sends nothing. The read follows no redirect, and it spends the detail budget and obeys the deadlines as a file read does.

### D4. Expansion is DiffView's, offered when the host can read text

The host passes `readText(file)`. `DiffView` draws the expand controls and keeps the expansion per file as view state, dropped with a new `files` array. A pure `src/diffContext.ts` computes:

- the gaps: above hunk 1, between hunks, and below the last hunk once the length is known;
- the lines a step reveals: 20 lines, or the whole gap when it is 20 or fewer;
- the numbers.

Expanded rows render as context rows marked `data-expanded`. They take no slot, line action or anchor, and they keep the layouts' pairing rules.

- *Rejected: a host-owned control in the hunk heading slot.* Both hosts need it, and the diff is the only renderer.

## Risks / Trade-offs

- **Budget spend.** Each expanded file costs one GitHub or BitBucket request. → The read happens only on an explicit expand, once per file and commits.
- **Line endings.** A CRLF file would mis-split. → Lines are split on `\n`, with a trailing `\r` kept as the text has it, as the hunks carry it, and the no-newline state comes from the last hunk.
