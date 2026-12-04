# Log Silent BitBucket HTTP Errors and Honour a Proxy on Request

## Why

On a locked-down machine `specforge-serve` lists no BitBucket pull requests, and nothing it prints says why, while artifex's `af` reads the same account from the same machine. Two gaps make that failure hard to see, and one makes it impossible to fix:

- **Some HTTP errors write no line.** A 401, and a 403 on the account requests, become the unauthenticated state, which is silent on standard error. A corporate web filter's block page is such a 403. A workspace that answers 403 or 404 is skipped, also silently.
- **An exported proxy is ignored without a word.** SpecForge never sends a request through `HTTPS_PROXY`, by design, so on a network whose only way out is a proxy every request fails as a refused connection or a timeout, and the line names neither the proxy nor the rule.
- **There is no way to use the proxy.** `af` runs on bun, whose `fetch` honours `HTTPS_PROXY`; that is the likely difference on this machine. SpecForge has no setting for it.

## What Changes

- **Every failed poller request is reported.** An unauthenticated refresh that a reply caused writes its request's line and status under the existing change rule. A refresh with no credential still writes nothing.
- **Skipped workspaces are reported.** When a workspace listing answers 403 or 404, one line names the request's template and the status, written when the set of statuses changes, not on every poll.
- **The proxy posture is reported.** At startup and whenever the setting changes, one line says that an exported proxy variable is being ignored and where to turn it on, or that provider requests go through the proxy. It names variables, never their values.
- **A proxy is honoured on request.** Settings → Integrations gains a **Use the environment's proxy** switch, in the desktop app and the browser skin. While it is on, the provider transport (BitBucket, GitHub and the usage-quota pollers) sends its requests through the proxy the environment names, `NO_PROXY` honoured; it applies to the next request, without a restart. Off, which is the default, nothing changes: an exported proxy is still ignored. The row says what the environment offers, so a switch that can do nothing says so. The embedded-image transport never uses a proxy.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `outbound-https-trust`: gains the proxy setting, its Settings row and its standard-error line.
- `settings-view`: Integrations gains the proxy setting, on both hosts.
- `bitbucket-pull-requests`: the proxy rule becomes "unless the proxy setting is on"; unauthenticated replies and skipped workspaces are reported on standard error.
- `github-pull-requests`: the proxy rule becomes "unless the proxy setting is on".

## Impact

- `crates/openspec-app/src/proxy.rs` (new), `usage_http.rs`, `trust_roots.rs`, `bitbucket.rs`, `settings.rs` (`useEnvProxy`), `service.rs`.
- Two commands on both transports, `get_proxy_config` and `set_use_env_proxy`: `crates/specforge` (handler, `generate_handler!`, `build.rs`, `capabilities/main.json`), `crates/specforge-web/src/dispatch.rs`, `src/api.ts`, `src/types.ts`, and the row in `src/components/settings/IntegrationsGroup.tsx`.
- `specforge-serve --help` and the npm readme (`npm/build-packages.mjs`) name the setting.
- No new dependency and no new CLI flag (so `npm/packaging.mjs` is untouched). One new wire type, `ProxyConfigView`.
- `crates/CLAUDE.md` and the root `CLAUDE.md` describe the setting.
