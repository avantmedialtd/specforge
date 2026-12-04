## 1. Proxy posture

- [x] 1.1 Add `crates/openspec-app/src/proxy.rs`: the posture against an injected environment, its line, its Settings view, and the process-wide flag
- [x] 1.2 Share the terminal frontend's silence switch with the proxy line
- [x] 1.3 Give `usage_http` a proxied twin of each agent, picked by the flag
- [x] 1.4 Keep a proxy's refusal status in the transport message
- [x] 1.5 Test the posture, its line, the agent choice, and a request reaching a proxy listener

## 2. The setting

- [x] 2.1 `useEnvProxy` in `AppSettings`, with its store accessors
- [x] 2.2 `AppService::proxy_config` / `set_use_env_proxy`, and `bootstrap` applying the stored value
- [x] 2.3 `get_proxy_config` / `set_use_env_proxy` on the desktop (handler, `generate_handler!`, `build.rs`, `capabilities/main.json`) and the web transport (`dispatch.rs`)
- [x] 2.4 `src/api.ts` wrappers, the `ProxyConfigView` mirror and its wire-shape fixture
- [x] 2.5 The **Use the environment's proxy** row in Settings → Integrations, with its status wording

## 3. BitBucket poller lines

- [x] 3.1 Carry the causing request on `FetchResult::Unauthenticated` and report it through `FailureLog`
- [x] 3.2 Carry skipped statuses on `FetchResult::Ok` and report a changed set
- [x] 3.3 Tests for the new scenarios

## 4. Documentation and verification

- [x] 4.1 Describe the setting in `specforge-serve --help`, the npm readme, `crates/CLAUDE.md`, `src/CLAUDE.md` and the root `CLAUDE.md`
- [x] 4.2 `cargo fmt`, `cargo clippy`, `cargo test`, `bun run lint`, `bun test`, mutation test of the diff
