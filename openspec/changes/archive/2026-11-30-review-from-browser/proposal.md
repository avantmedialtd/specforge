# Review Pull Requests From the Browser Skin

## Why

A reviewer reading a pull request in the browser skin, on a phone over Tailscale for instance, can read everything and write nothing: no general comment, no inline comment, no decision. The review composer exists only in the native desktop app, so a review started away from the desk cannot be finished there, and nothing in the browser says where the composer went.

## What Changes

- **BREAKING (contract):** the browser skin offers the same review composer as the desktop app: a summary, inline comments, replies and a Comment, Approve or Request-changes decision, drafted durably and submitted to GitHub or BitBucket. The rule that only the native desktop app writes to a provider is retired. The terminal frontend still writes nothing.
- The web transport gains the review-action commands (state read, draft create/edit/recover/start-over, resume, abandon) and a two-step submission of its own: *prepare* freezes one exact draft revision on the server and answers what a confirmation must say; *confirm* submits exactly that frozen revision. The page shows the confirmation in place of the operating-system dialog the desktop uses. The frozen draft still never crosses the wire.
- Review-action invalidations reach browser tabs over the event stream, carrying the reference and the revision or phase only, so a draft edited in the desktop app and in a tab stay in step.
- Browser reviewing is on whenever the server is reachable on its trusted boundary: a loopback bind (which includes Tailscale Serve and its login allow-list). A server bound to a non-loopback address, which accepts any authority and warns that it is unauthenticated, still refuses every review-action command. Every review-action request must carry an `Origin` the trust boundary accepts.
- The Tailscale login allow-list is held to every request the proxy forwarded, read from the proxy's own headers and not from the `Host` the client names. A tailnet user outside the list could otherwise name a loopback host and skip it.
- Provider credentials stay desktop-only to set and clear; nothing about how a credential is resolved or fenced changes.
- The README, the npm package description and the marketing site stop saying the browser is provider-read-only.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `pull-request-actions`: who may review, the browser's confirmation, and review-action state reaching tabs.
- `web-ui`: the review-action commands and event on the web transport, and the boundary they hold to.
- `pull-request-viewer`: the browser skin's view offers the draft and review controls.
- `pr-review-workspace`: the Finish review control and sheet in the browser.
- `marketing-site`: what the site says about who can post a review.
- `product-identity`: the served package's description and the README's review text.

## Impact

- `crates/openspec-app`: the confirmation's words and the review-action event name and envelope move here from the Tauri crate, so both transports share them.
- `crates/specforge-web`: a review-action module (commands, the boundary check, pending confirmations), structured refusals in the error envelope, and the invalidation on the SSE stream.
- `crates/specforge`: reads the moved words and envelope; no command, capability or permission changes.
- `src/`: the review wrappers, hooks, sheet and composer lose their desktop gate; the composer gains an in-page confirmation.
- Security: a process on the serving machine, or a login the tailnet allow-list accepts, can now post reviews as the configured account. See `design.md`.
- `README.md`, `npm/`, `site/` copy. A master push touching `site/**` publishes the site.
