# Refresh the SpecForge Website

## Why

The site still tells reviewers that comments wait for a final confirmation. The current release sends each comment immediately and gives reviewers new ways to find requests, check the spec and resume after a push.

## What Changes

- Refresh the landing story and recapture the running app in both schemes and all six themes.
- Walk through the Dashboard queue, sidebar, pull-request tabs, review actions and settings. Distinguish additions in source builds from the advertised release.
- Correct the descriptions of browser access and quota network calls, and test these boundaries.

```mermaid
flowchart LR
  Queue[Waiting on you] --> Change --> Files --> Comment[Post a comment]
  Files --> Review[Approve or request changes]
```

## Capabilities

### New Capabilities

_None._

### Modified Capabilities

- `marketing-site`: Show how reviews work today, make sending behaviour explicit and keep network and feature availability claims accurate.

## Impact

Changes `site/pages/`, `site/src/`, `site/public/shots/`, `site/CAPTURES.md` and `site/e2e/tests/`. No changes to the app, credentials, release version, routes, dependencies or deployment.
