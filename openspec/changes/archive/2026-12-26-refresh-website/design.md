## Context

The download points to a tagged binary. The main branch has since extended both repository browsing and the pull-request tabs. The browser app normally shares settings and private provider state with the desktop app.

## Goals / Non-Goals

Keep the release path accurate, let readers of source builds find new controls, and show public repository data in the existing responsive layout. Avoid runtime version checks, provider access from the website and changes to app state.

## Decisions

### Use a release boundary in the static guides

Use the existing release constant to qualify features introduced after the advertised tag. Always describing main would send visitors looking for absent controls. Omitting new features would leave source users without guidance.

### Capture the app against isolated public history

```mermaid
flowchart LR
  Repo[Public checkout] --> Server[Isolated local server]
  Server --> Browser
  PR[Public PR data] --> Browser
  Browser --> WebP
```

Use the actual React app with a separate home and replay public review data for captures. Using the normal profile and redacting the resulting pixels risks exposing other projects. Keep static WebP files so no app or provider is needed at page load.

## Risks / Trade-offs

- A later patch release could omit features on main. Tie availability to the release series and check the transition at release.
- Review data or screens can drift. Record capture provenance, check light and dark renders and assert the submission model in site tests.
