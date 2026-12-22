## Context

The browser pools Git and flat listings in `AppService`. Its original command compares duplicate files before returning any rows. `DocumentView` owns watches, refresh and rendering in both the browser and detached reader.

## Goals / Non-Goals

Keep one address, permission check and refresh lifecycle per preview. Preserve existing Markdown and artifact access. Exclude editing, provider reads and new native file permissions.

## Decisions

### Separate paths from comparisons

Use the existing listing command with a switch to skip comparison on first paint. Only request differences when multiple copies exist. Reading every duplicate binary before returning the first row would stall large repositories. Preserve the Markdown-specific listing API for its existing callers.

### Authorize new file types against the listing rules

Share the read and watch guard. For newly supported paths require a registered or discovered folder, check Git eligibility with a literal path or apply the flat walk rules, and refuse symlinks. Trusting a path from the UI alone would expose ignored secrets to direct web requests. Read only regular files with a bounded stream.

### Dispatch on content in the shared view

```mermaid
flowchart LR
    Service -->|typed preview| DocumentView
    DocumentView --> MarkdownView
    DocumentView --> Source
    DocumentView --> ObjectImage
    DocumentView --> SvgBlock
    DocumentView --> EmptyState
```

Reuse image signature and dimension checks, the inert SVG renderer and existing syntax highlighting. Passing source through Markdown fences risks interpreting file contents as markup. Send unsupported content as a reason alone.

## Risks / Trade-offs

- Extra Git commands on selection → run on the blocking pool; query only the selected path.
- Expensive highlighting → limit highlighting to moderately sized source and leave larger text preformatted.
- A slow comparison may finish after navigation → discard stale results and update only markers.
