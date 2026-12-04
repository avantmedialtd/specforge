# Design

## Context

`usage_http` builds two process-wide agents with `proxy(None)`, pinned when ureq 3 started reading the proxy environment by default: where a credential travels was to be a deliberate decision, not a side effect of a version bump. This change makes that decision available to the user.

The BitBucket poller already writes one standard-error line per changed failure reason (`FailureLog`), and a failed detail read writes one. Two outcomes bypass it: `FetchResult::Unauthenticated` carries no failure, and a skipped workspace is part of a successful refresh.

## Decisions

### D1. The opt-in is a setting, offered in the Settings view

`useEnvProxy` in `settings.json`, off by default, with one switch in Settings → Integrations on the desktop and in the browser skin. An environment variable was built first (`SPECFORGE_USE_ENV_PROXY`) and replaced at the user's request: a setting is discoverable where the integrations it serves are configured, and it does not need a shell profile or a service file edited on a locked-down machine.

The browser skin offers it too. `specforge-serve` is the frontend a proxy-only machine most likely runs, and the setting can only select the proxy the server's own environment already names, never one the page supplies.

The setting says *whether* to use the environment's proxy, not *which* proxy: the URL stays in the environment, so no proxy password is ever written to `settings.json` or returned by a command.

### D2. It covers the provider transport, not one provider

Both redirect behaviours serve BitBucket, GitHub and the quota pollers. A machine that reaches BitBucket only through a proxy reaches GitHub the same way, and a per-provider posture would mean per-provider agents and connection pools. The embedded-image transport stays direct: it pins the address it resolved and checked, which a proxy would undo.

### D3. ureq reads the proxy, once; the setting is followed live

The proxy is `ureq::Proxy::try_from_env()`: `ALL_PROXY`, `HTTPS_PROXY`, `HTTP_PROXY` in that order, each also in lower case, with `NO_PROXY` honoured, read once per process. An HTTPS request through an HTTP proxy is a `CONNECT` tunnel, so TLS still ends at the provider and the root set of `trust_roots` still decides trust; the proxy sees the host name, and the credential only if it inspects TLS under a root the machine already trusts. SOCKS is not supported: ureq's `socks-proxy` feature stays off.

A posture is agent-level in ureq, so `usage_http` keeps four process-wide agents: the two direct ones and a proxied twin of each. A request is built from the pair `crate::proxy::in_use()` names, a process-wide flag that is true while the setting is on and the environment names a usable proxy. Flipping the setting therefore needs no agent rebuilt, and no request travels on a connection pooled under the other posture.

`AppService` owns the flag: `bootstrap` applies the stored setting before anything can send, and `AppService::set_use_env_proxy` stores, then applies. The commands on every transport call the service, never `SettingsStore::set_use_env_proxy` alone, which would store without applying.

### D4. One line, and one row, say what the posture is

Each time the setting is applied, `crate::proxy` writes at most one line, through the same switch `trust_roots::silence_report` turns off for the terminal frontend:

- a variable is set and the setting is off: that it is ignored, and where the setting is;
- the setting is on and a proxy was read: that provider requests go through it;
- the setting is on and none could be read: that requests go direct;
- neither: nothing.

The Settings row says the same from `get_proxy_config`'s `ProxyConfigView { enabled, variables, usable }`, worded by `src/proxySetting.ts`. Without it a switch that can do nothing would look like one that works: a desktop app launched from the Dock usually has no proxy variable at all.

Both list the names of the variables that are set, never a value: a proxy URL can hold a password.

### D5. An unauthenticated result carries the request that caused it

`FetchResult::Unauthenticated` becomes `Unauthenticated(Option<RequestFailure>)`: `None` for a missing credential, otherwise the request's template and `HttpStatus { status }`. `FetchResult::failure` returns it, so `FailureLog` reports it by its existing rule, and a later success writes the recovery line. The snapshot is unchanged: an unauthenticated snapshot still carries no reason.

### D6. Skips are reported by status set

`FetchResult::Ok` gains `skipped_statuses`, the distinct statuses its skipped workspaces answered, in ascending order. `FailureLog` remembers the last set and writes one line per status when the set changes. The line holds the template and the status, never a workspace slug; the notice in the UI already names the workspaces.

### D7. A proxy's refusal keeps its status

Once a proxy can be in the path, it can refuse the tunnel: a 407 when it wants credentials, a 403 when it blocks the host. ureq reports that as `ConnectProxyFailed`, whose text is its own sentence around the proxy's status code. `transport_message` keeps it, so the line reads `connection failed (CONNECT proxy failed: proxy server responded 407/407)`. The reason stays `Connect`: the wire shape does not change.

## Risks

- **A proxy that inspects TLS reads the token.** Only under a root the machine trusts, and only after the user turned the setting on. The line of D4 states that requests go through a proxy.
- **GitHub's write actions travel the same way.** They use the same agents; D2 is the reason.
- **A browser tab can turn the proxy on.** Only under the web UI's existing trust boundary, and only onto the proxy the server's environment names.
- **The desktop app rarely has a proxy variable.** Launched from the Dock or the Start menu it inherits no shell exports, and the system proxy settings are not read. The row says so (D4); reading the system proxy is left for a later change.
