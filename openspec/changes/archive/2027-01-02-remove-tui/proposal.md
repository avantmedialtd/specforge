# Remove the Terminal UI

## Why

SpecForge ships three frontends over one service. The terminal UI shows no pull requests and offers no review actions, so it covers only part of what the product is for. It still has to be built, signed, notarized, documented and kept in step on every platform. Removing it before 1.0.0 means 1.0.0 does not promise to support it.

## What Changes

- **BREAKING: `specforge-tui` is removed**, including its `--status` and `--line` modes. Nothing replaces those two. Over SSH, `specforge-serve` with a forwarded port gives the browser UI.
- **Releases** no longer build, sign or attach `specforge-tui` archives. Archives already attached to earlier releases stay.
- **Shared code** that only the terminal used goes with it.
- **The site and README** describe two frontends. `/docs/terminal-ui` is removed.
- **Specs:** the `terminal-ui` capability is retired, and the other capabilities stop describing a terminal frontend.

```mermaid
flowchart TD
  C[openspec-core] --> A[openspec-app]
  A --> D[specforge: desktop]
  A --> W[specforge-web: browser]
  A -.removed.-> T[specforge-tui]
```

## Capabilities

### New Capabilities

_None._

### Modified Capabilities

- `terminal-ui`: retired; every requirement is removed.
- `release-pipeline`: no standalone terminal binary is built, signed or published.
- `product-identity`, `marketing-site`: the product is a desktop app and a local web server.
- `bitbucket-pull-requests`, `github-pull-requests`, `pull-request-viewer`, `document-width`, `theme-system`: the requirements saying what the terminal leaves out are removed.
- `activity-log`, `chatgpt-quota`, `claude-quota`, `commit-garden`, `commit-graph`, `dashboard`, `line-coverage`, `mutation-testing`, `outbound-https-trust`, `pull-request-actions`, `reader-window`, `settings-view`, `spec-browser`, `web-ui`, `workspace-registry`: references to the terminal frontend are removed. Desktop and browser behaviour does not change.

## Impact

- Removed: `crates/specforge-tui/`, `site/pages/docs/terminal-ui/`, and the crates only the terminal used (`ratatui`, `crossterm` and their dependencies), with their licence notices.
- Changed: both build workflows, `scripts/macos-sign.sh`, `scripts/install-local.ts`, the `/release` command, the docs.
- Not changed: desktop and browser behaviour, stored settings, and the npm packages, which never carried the terminal UI.
- A `tui.json` left in the configuration directory is not deleted. Nothing reads it.
- Published release notes and archived changes keep their mentions, because they describe what shipped then.
