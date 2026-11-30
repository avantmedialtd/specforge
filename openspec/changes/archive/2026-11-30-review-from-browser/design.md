# Design

## Context

`pull-request-actions` made the native desktop app the only surface that writes to a provider. The service layer never enforced that: `AppService` exposes every review-action method publicly, and the web server shares the same service, credentials and action store. Only wiring kept the browser out: no dispatch arm, wrappers that refuse off Tauri, `isTauri()` gates in the view, and no action event on SSE. The owner decided (2026-11-30) that the browser skin gets the **full** review composer, **always on**, with no opt-in switch.

The web server has no login. On a loopback bind it accepts only allow-listed `Host`/`Origin` authorities (loopback names, plus the machine's tailnet name when Tailscale Serve is on, optionally narrowed by a login allow-list). On a non-loopback bind it accepts any authority and prints an UNAUTHENTICATED warning.

## Goals / Non-Goals

**Goals:** the browser skin can draft, confirm and submit a review with the desktop's safeguards intact: optimistic revisions, the authorisation gate at every boundary, one frozen revision per confirmation, the journal before the first write.

**Non-Goals:** authentication for the web server; credential entry in the browser; any review action in the terminal; any new provider operation (still no merge, close, resolve).

## Decisions

### D1. The seven shared commands get web arms with the desktop's names and arguments

`get_review_action_state`, `create_review_draft`, `edit_review_draft`, `recover_review_draft`, `start_review_draft_over`, `resume_review_operation`, `abandon_review_operation`. Same camelCase argument keys, same results. They live in a new `crates/specforge-web/src/review.rs`, consulted by the invoke handler **before** the general `dispatch` table, so the write surface is one file and `dispatch.rs` keeps answering `unknown command` for them if ever called directly. Each runs on the blocking pool, as the desktop's do.

`submit_review` stays a native-only command (it takes a window and shows an OS dialog). It has no web arm.

### D2. The browser confirms in the page, against a server-held freeze

Two web-only commands replace `submit_review`:

- `prepare_review_submission { reference, expectedRevision }` calls `AppService::freeze_review_draft`, keeps the private `ReviewFreeze` in server memory under a fresh random id (UUID v4), and answers `ReviewConfirmationRequest { id, text }`. `text` is the same sentence block the native dialog shows.
- `confirm_review_submission { id }` takes that freeze out (one shot) and calls `AppService::submit_review_confirmation`. An unknown, used or expired id is refused with a plain error and sends nothing.
- `cancel_review_submission { id }` drops the freeze. Idempotent.

The freeze, with the draft's prose, never crosses the wire: the confirmation is of the revision the server froze, so a later edit cannot change what is posted, exactly as on the desktop. Acceptance still runs the service's own checks (execution lock, re-authorisation, draft UUID still current, revision unclaimed, no unfinished operation, journal before the first mutation).

Pending confirmations are transport state, in `AppState`: at most one per pull request (a new prepare for the same reference replaces the old), at most 32 in all (the oldest is dropped), each good for 10 minutes. The policy is a pure structure taking `Instant` as an argument, so its tests are deterministic.

The original design held the dialog native because "a renderer modal would be controlled by the same webview the command ACL constrains". In a browser there is no native dialog to borrow and no ACL; the page is the reviewer's only surface. What survives is the property that mattered: the content is fixed before the question is asked.

*Alternative not taken:* `window.confirm()`. It is blocked or silent in some installed-web-app contexts and cannot show the multi-line summary legibly on a phone.

### D3. The confirmation's words and the action event are owned by `openspec-app`

`confirmation_text(&NativeConfirmation) -> String` moves from `crates/specforge/src/review_confirmation.rs` to `openspec_app::review_actions`, with its tests. `EVENT_REVIEW_ACTION_CHANGED` moves from `crates/specforge/src/events.rs` to `openspec_app::events`, with `action_envelope(&ActionInvalidation) -> (&'static str, Value)`. Both transports then say the same thing by construction, and the mutation gate covers the words.

### D4. Refusals stay structured over HTTP

The composer depends on `DraftMutationRefusal` (a revision conflict carries the current draft). The invoke handler's error envelope becomes `{ "error": <text>, "refusal": <the refusal's JSON> }` for a review-action refusal; other errors keep `{ "error": <text> }`. `webInvoke` throws the `refusal` object itself when the body carries one, which is what a rejected Tauri command hands the same code.

### D5. Invalidations ride the event stream

The SSE stream subscribes to `AppService::subscribe_action_notices` and emits `review-action-changed` through `action_envelope`. The payload is unchanged: reference and revision or phase, never prose. The stream stays open to the same authorities as every other event.

### D6. The boundary: loopback bind and a present Origin

Review-action commands (all ten web names) are answered only when:

1. the server's trust mode is the allowlist (a loopback bind), and
2. the request carries an `Origin` header (the authority guard has by then accepted it).

Otherwise the handler answers 403 with a plain error before any service method runs. A non-loopback bind accepts any authority and is documented as unauthenticated; handing it provider writes would let anyone on that network approve pull requests as the configured account, which is beyond what "always on" was decided against (programs on the machine, logins the tailnet admits). Requiring `Origin` costs a browser nothing (every `fetch` POST sends it) and means a write is never accepted from a request the origin check could not see.

The UNAUTHENTICATED startup warning for a non-loopback bind gains a sentence saying review actions are off there.

*Alternative not taken:* an opt-in setting only the desktop can change. The owner chose always on.

### D6a. The login allow-list reads the proxy's headers, not only `Host`

The login gate used to apply only when the request's `Host` was not a loopback name. `Host` is the client's: a tailnet user outside the allow-list could name `localhost` through Tailscale Serve and skip the gate. That exposed reads before this change and would expose reviews after it. The guard now treats a request as forwarded when it carries any header the proxy adds (`X-Forwarded-For`, `X-Forwarded-Host`, `X-Forwarded-Proto`, `Forwarded`, a `Tailscale-` identity header), whatever host it names, and holds it to the allow-list. A request made directly on the machine carries none and still needs no login; a local process that forges one only restricts itself. This applies to every request, not only review actions.

### D6b. The invoke endpoint takes the largest draft

A whole-draft edit resends every item. The service accepts 100 items and a summary of 30 KiB each, about 3 MiB of prose, more once JSON escapes it; the framework's default body limit is 2 MiB. `/api/invoke` takes up to 20 MiB, so a draft the desktop can edit is editable from the browser.

### D7. One frontend, one composer

The seven shared wrappers and `onReviewActionChanged` lose their `isTauri()` guard. `submitReview` keeps it; the three web-only wrappers refuse on Tauri. `usePullRequestActions`, the `ReviewDraftEditorProvider` gate, the header's sheet control and the sheet itself stop asking which host they are in.

`useReviewDraftEditor.submit` branches once: on Tauri it calls `submitReview` as today; in the browser it prepares, publishes `confirmation` (the id and text) through the editor context, waits for `answerConfirmation(accept)`, then confirms or cancels. `submitting` stays true throughout, so the form is locked while the question is open. `PullRequestReviewComposer` renders the open confirmation as an `alertdialog` region in place of the Submit button: the text, **Submit review** and **Cancel**, focus on Cancel.

A server that refuses review actions (D6) makes the state read fail; the composer then shows its existing "Couldn't read the review state" notice with the server's reason, and no draft control is offered.

### D8. What stays desktop-only

Setting and clearing provider credentials, the web-server settings, `submit_review`, and every window opener. The terminal frontend starts no action client.

## Risks / Trade-offs

- **Any local process can post as the reviewer.** A program on the serving machine can call the loopback server with a forged `Origin`. Before this change it could read pull requests; now it can comment, approve or request changes. Mitigation: none beyond the confirmation's two steps, which a program can also take. Accepted by the owner's "always on".
- **Tailnet reach.** With Tailscale Serve on, every login the allow-list admits (or the whole tailnet when it is empty) can review as the configured account. Mitigation: the existing login allow-list; documented in the README. The Tailscale Serve setting's description says so too.
- **A lost confirmation.** A server restart drops pending freezes; the reviewer submits again. Nothing was journalled, so nothing is half-done.
- **Two surfaces, one draft.** A phone and the desktop edit the same draft. Optimistic revisions already refuse the loser and hand it the current draft; D5 makes the other surface re-read promptly.

## Migration Plan

No data migration: the action store's format is unchanged. Rollback is reverting the change; drafts and receipts written from the browser remain valid for the desktop.

## Open Questions

None.
