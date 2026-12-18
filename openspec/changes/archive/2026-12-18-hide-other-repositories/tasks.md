## 1. Shared service

- [x] 1.1 Persist exclusions in openspec-app settings.rs, apply them in service.rs, pull_request_read.rs and provider handles, and test restart and late replies (`settings-view`: *Hidden Pull-Request Repositories*).
- [x] 1.2 Scope github.rs and bitbucket.rs discovery and test outgoing requests (`github-pull-requests`: *GitHub Discovery Exclusions*; `bitbucket-pull-requests`: *BitBucket Discovery Exclusions*).

## 2. Controls

- [x] 2.1 Wire commands through specforge commands.rs, lib.rs, build.rs, main.json, specforge-web dispatch.rs, src/api.ts and src/types.ts; check wire_shape.rs (`settings-view`: *Hidden Pull-Request Repositories*).
- [x] 2.2 Add Hide in WorkspaceTree.tsx and restore in IntegrationsGroup.tsx; test rendered controls (`spec-browser`: *Hide an Other Repository*).

## 3. Verification

- [x] 3.1 Run frontend lint, tests and bun run build, cargo fmt, clippy and cargo test --workspace; smoke-test hide and restore in the shared UI via bun run wt:dev or the browser host.
