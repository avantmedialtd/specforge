# Design

## Context

See proposal.md for the motivation. Four facts about this codebase shape the approach:

- **Styling is global and stamped.** `src/styles/base.css` plus one stylesheet per theme, all loaded at once; the active one is selected by `data-theme` / `data-scheme` on `<html>`, written by `applyAppearance` (`src/appearance.ts`), which is also an external store that diagrams and embedded SVGs subscribe to.
- **The window is the layout root.** `html, body, #root` are `height: 100%; overflow: hidden`, because the application's panes are its scroll containers.
- **Components reach the backend themselves.** Outside the desktop shell, `src/api.ts` sends `POST /api/invoke` and `src/eventStream.ts` opens an `EventSource` on `/api/events`. Even `MarkdownView` does: its diagram block reads `get_appearance` on mount.
- **The compiler is TypeScript 7**, and `.oxlintrc.json` runs type-aware rules through `oxlint-tsgolint` against `tsconfig.json`.

## Goals / Non-Goals

**Goals:**

- One command opens a workbench where any component renders in any of the twelve theme and scheme pairs.
- A component that reads through the transport can have a story without a running server.
- Stories cannot rot unnoticed: they are type-checked, linted and bundled in CI.

**Non-Goals:**

- A story for every component. This change lands the workbench and a first set that exercises each mechanism; the rest follow with the work that touches them.
- Interaction tests, visual-regression snapshots or accessibility audits in the workbench.
- Publishing the workbench.
- Stories for the desktop shell's own behaviour (tray, windows, `__TAURI_INTERNALS__`), which no browser page can show.

## Decisions

### D1. Storybook with the Vite builder, on the repository's own Vite configuration

`@storybook/react-vite` merges the root `vite.config.ts`, so the workbench is produced by the same React plugin and the same pinned `build.target` (which also pins CSS downlevelling) as the application. Storybook 11.0.5 declares Vite 8, React 19 and TypeScript 7 as supported peers. No addon is installed: the toolbar pickers, Controls and Actions are in the core package.

*Rejected: Ladle or a hand-rolled Vite page of fixtures.* Both are lighter, but neither gives the sidebar, per-story URL, Controls and toolbar globals for free, and "Storybook" is what was asked for. *Rejected: a separate Vite configuration for the workbench*, which would let its build target drift from the application's and show CSS the application would not ship.

### D2. The preview is the application's own appearance path

`.storybook/preview.tsx` imports the stylesheets `src/main.tsx` imports, in the same order, and a decorator stamps the toolbar's pair by calling `applyAppearance` — in a layout effect, because the stamp notifies subscribers and React forbids updating one component while another renders. It passes `store: null` so the workbench never writes the first-paint mirror. The Theme and Scheme lists are `THEMES` and `SCHEMES` from `src/appearance.ts`; Storybook's own background picker is turned off, since the canvas colour is the theme's `--bg`.

```mermaid
sequenceDiagram
    participant T as Toolbar
    participant D as Decorator
    participant A as applyAppearance
    participant C as Subscribers (diagram, SVG)
    T->>D: globals { theme, scheme }
    D->>A: layout effect
    A->>A: stamp data-theme / data-scheme on html
    A->>C: notify
    C->>C: redraw from the new tokens
```

`.storybook/preview.css` undoes the window-as-layout-root rule for the canvas so a tall story scrolls. Its selectors carry one more `:root` than base.css's, so the result does not depend on stylesheet order.

*Rejected: a `data-theme` attribute set by a generic themes addon.* It would stamp the attribute but not `data-scheme` resolved from System, not `color-scheme`, and would not notify the store, so diagrams would keep the old theme.

**Cost:** the list of theme stylesheet imports now exists twice (`main.tsx`, `preview.tsx`). A theme added to one and not the other shows in the toolbar and renders as Forge. Extracting the imports into a shared module would touch `main.tsx`'s deliberately ordered, commented import block; the duplication is recorded in `src/CLAUDE.md` instead.

### D3. The transport is answered in the page

Storybook mounts Vite as middleware and does not apply `server.proxy`, so `/api/*` is a 404 in the workbench. `.storybook/transport.ts` replaces `window.fetch` for `POST /api/invoke` only, and `window.EventSource` for `/api/events` only; everything else passes through. A story declares `parameters.commands`, a map from command name to a function of its arguments; a preview-level `beforeEach` installs that map before the story renders, under a default `get_appearance` that answers the toolbar's pair. An undeclared command gets a 404 with `{ error: "no story answers the command: <name>" }`, which `webInvoke` already turns into a rejection. `emitServerEvent` delivers a frame to every open stream.

*Rejected: proxying `/api` to a running `specforge-serve`.* It ties what a story shows to whatever is registered on the developer's machine, cannot reach rare states, and a live `get_appearance` re-stamps the stored theme over the toolbar's choice. *Rejected: reusing `src/testing/fakeTransport.ts`.* It is built for `bun test`: it sets `IS_REACT_ACT_ENVIRONMENT`, resets the event stream and replaces `fetch` wholesale, which in a browser would also swallow Storybook's and Vite's own requests. *Rejected: Mock Service Worker*, a dependency and a service-worker registration to do what forty lines do here.

### D4. Docgen is declared off

Storybook derives Controls and prop tables by reading types through the TypeScript compiler API. TypeScript 7 does not ship that API, so with this repository's `typescript` Storybook prints a long notice at every start and derives nothing. `.storybook/main.ts` sets `features.docgenServer: false` and `typescript.reactDocgen: false`: the notice goes, and Controls are built from each story's `args`.

*Rejected: installing TypeScript 6 as `typescript` and TypeScript 7 under an alias*, which is Storybook's suggested fix. It would change which compiler the name `typescript` resolves to for every tool in the repository, `oxlint-tsgolint` and `tsc` included, to gain controls for props a story does not set. *Rejected: the `react-docgen` fallback*, another dependency that Storybook already marks as removed in version 12.

### D5. CI builds the workbench; `tsc` and oxlint already cover the stories

`tsconfig.json` includes `.storybook` beside `src`, so `bun run build`'s `tsc --noEmit` and oxlint's type-aware rules read the configuration and every story. The `frontend` job gains one step, `bun run storybook:build`, for what only bundling proves: imports resolve and the installed Storybook accepts the configuration.

*Rejected: a separate workflow or job.* It would repeat checkout and `bun install` to run a build that takes seconds.

### D6. Telemetry is off in configuration

`core.disableTelemetry` and `core.enableCrashReports: false` are set in `main.ts`, so the choice holds for every invocation rather than depending on a flag or an environment variable somebody must remember.

### D7. A whole screen is `App` itself, at an address, over one world

Designs are judged on screens, not on chips. A screen story mounts the real `App` — tree, panes, rail, routing — and `.storybook/world/` answers every command it reads from one made-up machine (two repositories, worktrees, a flat workspace, a pull request with threads, sixteen weeks of activity), typed against `src/types.ts`. `worldCommands(overrides)` returns the map, with what Settings writes held per story and announced with the service's own events, so controls stay where they are put. Times are relative to when the story opens.

The page's URL is Storybook's, so `App` takes an optional `history` and `useAddress` uses it instead of the host's adapter; a story passes `createMemoryHistory(path)`. That prop, and the matching `at` on the detached pull-request window's root, are the only changes to application code. View state that has no address (a pull-request tab, a commit chosen from the rail) is reached by a `play` function.

*Rejected: stories per pane (`DocumentView`, `DashboardView`, …) with hand-built props.* Each pane's props are assembled by `App` from several hooks; rebuilding that in stories would duplicate `App`'s wiring and drift from it, and would show a pane without the chrome a design has to sit in. *Rejected: writing the address into the iframe's URL with `history.replaceState`*, which needs no seam but leaves the preview on a path Storybook does not serve, so a reload or the static build breaks. *Rejected: recording a real `specforge-serve`'s answers as the fixture*, which would commit somebody's workspaces, paths and pull requests.

## Risks / Trade-offs

- **A new command goes unanswered in the world** → the screen shows its failure state and the console names the command and its arguments; `src/CLAUDE.md` says where to answer it.

- **A new theme is imported in `main.tsx` only** → the workbench lists it and renders Forge; recorded in `src/CLAUDE.md`, and visible the first time the theme is picked.
- **A story's command answer drifts from the real shape** → answers are typed against `src/types.ts` (as `QuotaPill.stories.tsx` does), so a changed mirror type fails `tsc`.
- **Controls show only props a story sets** (D4) → every story supplies `args`; revisit when Storybook's docgen works on TypeScript 7.
- **Port 6006 is fixed**, unlike the per-worktree slots of `bun run wt:dev` → a second worktree's Storybook is offered the next free port by Storybook itself; no slot arithmetic is added.
- **Storybook's builder options used in D4 are marked deprecated for version 12** → they are one block in `main.ts`, to be deleted on that upgrade.
