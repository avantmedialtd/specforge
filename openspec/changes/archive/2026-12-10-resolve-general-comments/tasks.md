## 1. Backend

- [x] 1.1 Add `resolved: Option<bool>` to `ConversationEntry`; set it on BitBucket top-level general comments from `resolution`, `None` elsewhere
- [x] 1.2 Let the known-thread guard accept a cached conversation entry with `resolved` set
- [x] 1.3 Tests: detail mapping (root resolved/unresolved, reply none), service resolves and reopens a general comment, refuses a reply

## 2. Frontend

- [x] 2.1 Mirror `resolved` in `src/types.ts`
- [x] 2.2 Resolve/Unresolve on resolvable conversation comments; a resolved one starts folded with Show comment
- [x] 2.3 Tests for the controls and the fold

## 3. Verify

- [x] 3.1 Lint, clippy, fmt, cargo test, bun test, mutants on the diff
