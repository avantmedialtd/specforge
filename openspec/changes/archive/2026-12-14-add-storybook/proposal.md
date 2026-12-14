# Add a Component Workbench

## Why

Looking at one component in one state means starting the application, a backend behind it, and steering both until that state appears; rare states (a spent quota, a withheld diff, a signed-out provider) may not be reachable at all without editing data. With six themes in two schemes, every visual change has twelve renderings to check, and today each is a trip through Settings.

## What Changes

- Add Storybook 11 (`storybook`, `@storybook/react-vite`) as a development dependency, configured in `.storybook/` and built on the repository's own `vite.config.ts`.
- Add `bun run storybook` (dev server, port 6006) and `bun run storybook:build` (static site in the gitignored `storybook-static/`).
- Render every story through the application's own stylesheets and its own appearance stamp, with Theme and Scheme pickers in the toolbar.
- Answer the web transport inside the page, so a component that reads through `src/api.ts` gets a story by declaring what its commands return, and no story ever reaches a server.
- Add the first stories: `EmptyState`, `ChoiceGroup`, the quota meter, `QuotaPill` (through the transport), the change marks, `PullRequestChip`, `MarkdownView` and `DiffView`.
- Add whole-screen stories: the real `App` at an address (dashboard, a change's artifacts, files, archive, a pull request and its tabs, a commit, each Settings group, a first launch) over one made-up world in `.storybook/world/`.
- Build the workbench in CI's `frontend` job, and lint and type-check `.storybook/` with the rest of the frontend.

```mermaid
flowchart LR
    story["Name.stories.tsx"] --> preview[".storybook/preview.tsx"]
    preview --> css["base.css + theme stylesheets"]
    preview --> stamp["applyAppearance"]
    toolbar["Theme / Scheme toolbar"] --> stamp
    component["Component under test"] -->|"POST /api/invoke"| transport[".storybook/transport.ts"]
    story -->|"parameters.commands"| transport
```

## Capabilities

### New Capabilities

- `component-workbench`: A development-only workbench that renders the application's components in isolation, in any theme and scheme, with commands answered by the story rather than a server, and that is built on every push.

### Modified Capabilities

_None._

## Impact

- **Added:** `.storybook/main.ts`, `.storybook/preview.tsx`, `.storybook/preview.css`, `.storybook/transport.ts`, `.storybook/world/` (`diff.ts`, `documents.ts`, `world.ts`), eight `src/components/*.stories.tsx` files, `src/App.stories.tsx`, `src/PullRequest.stories.tsx`, `src/components/PullRequestWindowRoot.stories.tsx` and `src/components/settings/Settings.stories.tsx`.
- **Edited:** `package.json` and `bun.lock` (two development dependencies, two scripts), `tsconfig.json` (`.storybook` joins `include`), `.oxlintrc.json` and `.gitignore` (`storybook-static`), `.github/workflows/ci.yml` (one step in `frontend`), `CLAUDE.md` and `src/CLAUDE.md`.
- **Application code:** `App` takes an optional `history` and `useAddress` accepts it (`src/App.tsx`, `src/hooks/useAddress.ts`), so a story can route without the page's URL; `PullRequestWindowRoot` takes an optional `at` for the same reason. Nothing else under `src/` changes besides the new story files.
- **Deliberately unchanged:** no stylesheet and no other component or module under `src/`; no Rust crate, command or IPC shape; `vite.config.ts`; the application bundle (`dist/` contains no story and no Storybook code); the marketing site. The `typescript` package stays TypeScript 7 alone, which costs prop-type-derived Controls (design D4). The workbench is not published anywhere.
