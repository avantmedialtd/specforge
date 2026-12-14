# Separate App and Storybook Checks

## Why

Story errors currently block every build that needs `dist/`, including Rust jobs that never run Storybook.

## What Changes

```mermaid
flowchart LR
  build --> AppCheck --> Vite
  storybook:build --> FullCheck --> Storybook
```

## Capabilities

### New Capabilities

_None._

### Modified Capabilities

- `component-workbench`: Check stories with the workbench build instead of the app build.

## Impact

Update `package.json`, add `tsconfig.build.json` and clarify `README.md` and `.github/workflows/ci.yml`. No runtime, Rust or dependency changes.
