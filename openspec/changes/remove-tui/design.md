# Design

## Context

`specforge-tui` is a consumer of `openspec-app`; nothing depends on it. The work is in the places that name it: packaging, signing, docs, the site and about twenty specs.

## Goals / Non-Goals

**Goals:** no build, download, page or current spec mentions a terminal frontend; no shared code is left without a caller.

**Non-Goals:** replacing `--status` or `--line`; changing desktop or browser behaviour; rewriting history.

## Decisions

### Remove it outright

Rejected: deprecating it for a release. 1.0.0 would then ship, sign and support a frontend that is already on its way out.

### Keep history as written

`releases/*.md` and `openspec/changes/archive/` are untouched. `site/build/releaseNotes.test.ts` keeps checking that old `specforge-tui` download lines are stripped from rendered notes, because those notes still hold them. Rejected: editing old notes, which would misstate what those releases contained.

### Leave `tui.json` alone

Rejected: deleting it at startup. That is code which exists only to remove one small, harmless file.

### No redirect from `/docs/terminal-ui`

The static host has no redirects and answers with the site's 404 page. Rejected: a stub page for a feature that no longer exists.

### Dropped scenarios come out of the main specs before archiving

`openspec archive` refuses a MODIFIED requirement that lacks a scenario the main spec has. Where a requirement survives but its terminal scenario does not, that scenario is deleted from the main spec just before archiving. Rejected: renaming each requirement through REMOVED and ADDED, which breaks every cross-reference to it.

The word "terminal" stays where it means a shell window or a finished state.

## Risks / Trade-offs

- [A signed release could fail on a missing binary] → run `macos-sign.sh --ad-hoc` on real output, and search the workflows for leftovers.
- [People using `--status` or `--line` lose them] → the 1.0.0 notes say so; 0.30.1 stays downloadable.
