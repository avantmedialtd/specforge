## 1. Shared service
- [x] 1.1 Persist repository opt-outs in settings.rs and filter list/link reads in service.rs (`pull-request-worktree-links`: *Draft Visibility by Destination Repository*).

## 2. Controls
- [x] 2.1 Expose repository visibility through desktop commands and web dispatch, mirroring the response in src/types.ts.
- [x] 2.2 Add switches in src/components/settings/IntegrationsGroup.tsx.

## 3. Verification
- [x] 3.1 Test repository isolation, defaults and restoration; run Rust and frontend checks.
