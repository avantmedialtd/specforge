## 1. Frontend

- [x] 1.1 Split checks in `package.json` and `tsconfig.build.json` (`component-workbench`: *Stories Sit Beside Their Component*).
- [x] 1.2 Document the checks in `README.md` and `.github/workflows/ci.yml`.

## 2. Verification

- [x] 2.1 Verify a temporary `src/BuildProbe.stories.tsx` type error blocks only `bun run storybook:build`, then remove it.
- [x] 2.2 Run frontend lint, tests, `bun run build` and `bun run storybook:build` on clean sources.
