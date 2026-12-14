## Context

The editor and app build share a TypeScript project covering `src/` and `.storybook/`. CI already builds both outputs.

## Goals / Non-Goals

Isolate app builds while retaining strict checks in editors and CI. Keep Vite discovery and test coverage intact.

## Decisions

### Narrow only the app build

Extend the root config with `src` and exclude both story extensions discovered by Storybook. Narrowing the root project instead would remove stories from default editor checks. Run the root check before Storybook because its bundler alone cannot catch incorrect props.

## Risks / Trade-offs

Frontend CI checks shared code twice. Reusing the root config avoids maintaining separate compiler options and preserves standalone workbench checks.
