# Browse Repository Files

## Why

Opening a repository hides everything except Markdown. A reader following a proposal into the implementation cannot find source files or see the images it uses.

## What Changes

- List every file type within the browser's existing Git and flat workspace rules.
- Preview Markdown, source, plain text and images in place. Keep unsupported files visible and explain preview limits.
- Keep the same selection, worktree switcher, live refresh and detached reader for each type.

```mermaid
flowchart LR
    Tree[All listed files] --> Read[Guarded selection]
    Read --> Markdown
    Read --> Source[Code or text]
    Read --> Image
    Read --> Notice[Preview unavailable]
```

## Capabilities

### New Capabilities

_None._

### Modified Capabilities

- `workspace-file-browser`: Expand enumeration and guarded previews to the repository's files.
- `document-watch`: Apply file access rules to subscriptions for the new previews.
- `reader-window`: Show the same type of preview as the browser.
- `view-routing`: Allow any listed path at the existing file address.

## Impact

Changes cover `openspec-core` file enumeration, `openspec-app` service guards and preview responses, the `specforge` and `specforge-web` adapters, and `src/` document and browser components. **BREAKING**: the internal workspace read response gains a preview type; both clients update together. No new dependencies, editing, external openers, terminal changes or changes to artifact rendering.
