//! `GET /api/events` — the one-way event stream.
//!
//! Bridges the watcher's `CacheEvent` broadcast (and the app-event channel for
//! `workspace-presentation-updated`, the document-watch broadcast, the
//! service's notices and its review-action invalidations) to Server-Sent
//! Events. Each frame's `event:` name and `data:` payload come from the shared
//! envelopes (`event_envelope`, `document_envelope`, `notice_envelope`,
//! `action_envelope`), so the wire shape matches the desktop forwarders exactly
//! and the frontend's existing handlers fire unchanged. The browser's native
//! `EventSource` reconnects on its own, so this is a better fit than a
//! bidirectional socket.
//!
//! The review-action broadcast rides here as `review-action-changed`
//! (`pull-request-actions`: *Review Action State Synchronises Every Review
//! Surface*), so a draft edited in the desktop app and in a tab stay in step. A frame carries the reference and the draft's
//! revision or the operation's phase, never prose: a tab re-reads action state
//! through `get_review_action_state`, which holds to the review boundary. The
//! stream itself is open to the same authorities as every other event.

use std::convert::Infallible;
use std::time::Duration;

use axum::{
    extract::{Query, State},
    response::sse::{Event, KeepAlive, Sse},
};
use futures::Stream;
use openspec_app::{action_envelope, document_envelope, event_envelope, notice_envelope};
use serde::Deserialize;
use serde_json::Value;
use tokio::sync::broadcast::error::RecvError;

use crate::AppState;

/// `?client=<id>` — the page's own identifier, minted once per document load.
/// Optional so an older cached bundle still gets events; such a client simply
/// owns no document watches.
#[derive(Debug, Deserialize)]
pub struct EventsQuery {
    client: Option<String>,
}

pub async fn events_handler(
    State(state): State<AppState>,
    Query(query): Query<EventsQuery>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    Sse::new(event_stream_for(&state, query.client)).keep_alive(KeepAlive::default())
}

/// How long a page may be without an event stream before its document watches
/// are released.
///
/// `EventSource` retries a dropped connection on its own — 3s by spec, backing
/// off from there — and the page is fully alive across that gap, still
/// displaying documents and still expecting them to stay fresh. Releasing the
/// instant a connection ends would silently blind it. This window is long
/// enough for a retry to land and short enough that a closed tab's watches do
/// not linger.
const RECONNECT_GRACE: Duration = Duration::from_secs(15);

/// Releases every document watch a page owns once that page has no event
/// stream left and has not come back.
///
/// The stream is dropped when the connection closes — including when the tab
/// is killed rather than closed politely, because that drops the TCP
/// connection too — so this is the one hook a frontend cannot skip by failing
/// to clean up after itself. What it must NOT do is treat a reconnect as a
/// departure, which is why it counts connections rather than acting on each
/// drop.
struct OwnerGuard {
    state: AppState,
    owner: String,
}

impl OwnerGuard {
    /// Register a new connection for `owner` and hand back the guard that
    /// retires it.
    fn open(state: &AppState, owner: String) -> Self {
        *state
            .document_clients
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .entry(owner.clone())
            .or_insert(0) += 1;
        Self {
            state: state.clone(),
            owner,
        }
    }
}

impl Drop for OwnerGuard {
    fn drop(&mut self) {
        let remaining = {
            let mut clients = self
                .state
                .document_clients
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            let count = clients.entry(self.owner.clone()).or_insert(0);
            *count = count.saturating_sub(1);
            *count
        };
        if remaining > 0 {
            // A replacement connection is already open — this is a reconnect,
            // or two tabs sharing one id. Nothing to release.
            return;
        }
        let state = self.state.clone();
        let owner = std::mem::take(&mut self.owner);
        tokio::spawn(async move {
            release_after_grace(state, owner, RECONNECT_GRACE).await;
        });
    }
}

/// Release `owner`'s document watches once `grace` has passed, unless it has
/// reconnected in the meantime.
///
/// Split out and taking `grace` as an argument so the decision can be tested
/// without waiting on a real clock.
pub(crate) async fn release_after_grace(state: AppState, owner: String, grace: Duration) {
    tokio::time::sleep(grace).await;
    let departed = {
        let mut clients = state
            .document_clients
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        match clients.get(&owner) {
            Some(0) | None => {
                clients.remove(&owner);
                true
            }
            // Came back inside the grace window: its registrations are still
            // exactly the ones it holds, so leave them alone.
            Some(_) => false,
        }
    };
    if departed {
        state.svc.release_document_owner(&owner);
    }
}

/// The merged event stream: the watcher's `CacheEvent` broadcast plus the
/// app-event channel, the document-watch broadcast, the service's notices and
/// its review-action invalidations.
/// Every receiver subscribes eagerly (before the stream is returned), so an
/// event emitted right after this call is captured. Factored out so it is
/// testable without driving the full `Sse` response.
#[cfg(test)]
pub(crate) fn event_stream(state: &AppState) -> impl Stream<Item = Result<Event, Infallible>> {
    event_stream_for(state, None)
}

/// The merged stream, owning `client`'s document watches for as long as it
/// lives.
pub(crate) fn event_stream_for(
    state: &AppState,
    client: Option<String>,
) -> impl Stream<Item = Result<Event, Infallible>> {
    let mut cache_rx = state.svc.subscribe();
    let mut extra_rx = state.extra_tx.subscribe();
    let mut doc_rx = state.svc.documents.subscribe();
    let mut notice_rx = state.svc.subscribe_notices();
    // A subscription to an in-memory broadcast: it opens no journal and reads
    // no action state, so a stream alone still leaves
    // `pull-request-actions.json` untouched.
    let mut action_rx = state.svc.subscribe_action_notices();
    let guard = client.map(|owner| OwnerGuard::open(state, owner));

    async_stream::stream! {
        // Moved into the stream so its Drop runs when the connection ends.
        let _guard = guard;
        loop {
            tokio::select! {
                event = cache_rx.recv() => match event {
                    Ok(event) => {
                        let (name, payload) = event_envelope(&event);
                        yield Ok(sse_event(name, &payload));
                    }
                    // A slow client may lag the broadcast; skip dropped events
                    // rather than tearing the stream down (the frontend re-reads
                    // current state on the next event it does receive).
                    Err(RecvError::Lagged(_)) => continue,
                    Err(RecvError::Closed) => break,
                },
                extra = extra_rx.recv() => match extra {
                    Ok((name, payload)) => yield Ok(sse_event(&name, &payload)),
                    Err(RecvError::Lagged(_)) => continue,
                    Err(RecvError::Closed) => break,
                },
                change = doc_rx.recv() => match change {
                    Ok(change) => {
                        let (name, payload) = document_envelope(&change);
                        yield Ok(sse_event(name, &payload));
                    }
                    Err(RecvError::Lagged(_)) => continue,
                    // `continue` here would spin: a closed broadcast receiver
                    // returns immediately and forever, so `select!` would busy
                    // -loop. The document sender lives as long as the service,
                    // so a close means shutdown anyway.
                    Err(RecvError::Closed) => break,
                },
                // The service's notices, raised whichever transport caused
                // them, so a mark set or a provider switched off in a desktop
                // window reaches every tab, as one set in a tab does.
                notice = notice_rx.recv() => match notice {
                    Ok(notice) => {
                        let (name, payload) = notice_envelope(&notice);
                        yield Ok(sse_event(name, &payload));
                    }
                    Err(RecvError::Lagged(_)) => continue,
                    // As the document arm: the notice sender lives as long as
                    // the service, and `continue` would spin.
                    Err(RecvError::Closed) => break,
                },
                // Review-action invalidations, raised whichever transport
                // moved a draft or an operation, so a tab re-reads action
                // state when a desktop window or another tab changed it. The
                // frame is the invalidation alone: a reference and a revision
                // or phase.
                invalidation = action_rx.recv() => match invalidation {
                    Ok(invalidation) => {
                        let (name, payload) = action_envelope(&invalidation);
                        yield Ok(sse_event(name, &payload));
                    }
                    // A tab that missed one reads current state on its next
                    // read anyway.
                    Err(RecvError::Lagged(_)) => continue,
                    // As the notice arm: the sender lives as long as the
                    // service, and `continue` would spin.
                    Err(RecvError::Closed) => break,
                },
            }
        }
    }
}

/// Build a named SSE frame. The payloads are plain JSON, so `json_data` only
/// fails on the impossible serialize error; fall back to a `null` body so the
/// named event still reaches handlers that re-read via a command.
fn sse_event(name: &str, payload: &Value) -> Event {
    Event::default()
        .event(name)
        .json_data(payload)
        .unwrap_or_else(|_| Event::default().event(name).data("null"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::AppState;
    use axum::response::IntoResponse;
    use futures::StreamExt;
    use http_body_util::BodyExt;
    use openspec_app::{
        ActionAuthorisationStamp, ActionOperation, CommitBasis, OperationPhase,
        PullRequestProvider, PullRequestReference, ReviewDecision, ReviewDraft, ServiceNotice,
        EVENT_PULL_REQUEST_PROVIDER_CHANGED, EVENT_REVIEW_ACTION_CHANGED,
        EVENT_REVIEW_PROGRESS_CHANGED,
    };
    use openspec_core::CacheEvent;
    use serde_json::json;
    use std::collections::HashMap;
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;
    use tokio::sync::broadcast;

    fn test_state() -> (AppState, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let svc = openspec_app::AppService::bootstrap(dir.path().to_path_buf());
        let (extra_tx, _) = broadcast::channel(16);
        (
            AppState {
                svc,
                extra_tx,
                document_clients: Arc::new(Mutex::new(HashMap::new())),
                review: crate::review::ReviewState::new(true),
            },
            dir,
        )
    }

    fn review_reference() -> PullRequestReference {
        PullRequestReference {
            provider: PullRequestProvider::Github,
            owner: "acme".to_string(),
            repo: "api".to_string(),
            number: 42,
        }
    }

    /// The summary of the seeded operation's frozen draft: prose that must
    /// never reach a frame.
    const FROZEN_PROSE: &str = "Private prose of the frozen draft.";

    /// A paused operation in the action journal, as an interrupted run leaves
    /// one. It has no pending review yet, so Abandon finishes locally and
    /// sends no provider request — only the action broadcast moves
    /// (`pull-request-actions`: *Interrupted Operations Reconcile Without
    /// Automatic Mutation*).
    fn seed_paused_operation(state: &AppState, reference: &PullRequestReference) {
        let draft = ReviewDraft {
            id: "draft-1".to_string(),
            reference: reference.clone(),
            revision: 1,
            basis: CommitBasis {
                head: "0".repeat(40),
                base: "1".repeat(40),
            },
            decision: ReviewDecision::Comment,
            summary: FROZEN_PROSE.to_string(),
            items: Vec::new(),
        };
        let operation = ActionOperation {
            id: "operation-1".to_string(),
            draft_id: draft.id.clone(),
            frozen_revision: draft.revision,
            frozen_draft: draft,
            stamp: ActionAuthorisationStamp {
                fingerprint: "f".repeat(64),
                actor: "U_viewer".to_string(),
            },
            phase: OperationPhase::Paused,
            ledger: Vec::new(),
            last_error: None,
            pending_review_id: None,
            receipt: None,
            sequence: 0,
            prior_bitbucket_comments: None,
        };
        state
            .svc
            .action_store
            .transact(|documents| {
                documents.operations.insert(operation.id.clone(), operation);
                ((), true)
            })
            .expect("the seeded operation is stored");
    }

    /// A registered workspace with one markdown file, so document watches can
    /// actually be taken against it.
    fn workspace_with_a_document(state: &AppState) -> (tempfile::TempDir, PathBuf) {
        let ws = tempfile::tempdir().unwrap();
        let root = ws.path().canonicalize().unwrap();
        std::fs::create_dir_all(root.join("openspec").join("changes")).unwrap();
        std::fs::write(root.join("a.md"), "# a").unwrap();
        state
            .svc
            .registry
            .lock()
            .unwrap()
            .register(root.clone())
            .expect("workspace registers");
        (ws, root)
    }

    /// The reconnect this whole mechanism exists for. `EventSource` retries a
    /// dropped connection on its own, and the page is alive across the gap: if
    /// the old connection's teardown released its watches, the page would keep
    /// rendering and never receive another document update.
    #[tokio::test]
    async fn a_second_connection_keeps_a_reconnecting_page_s_watches() {
        let (state, _dir) = test_state();
        let (_ws, root) = workspace_with_a_document(&state);
        state
            .svc
            .watch_document("page-1", root.clone(), "a.md".to_string())
            .await
            .unwrap();
        assert_eq!(state.svc.documents.registration_count(), 1);

        let first = Box::pin(event_stream_for(&state, Some("page-1".to_string())));
        let second = Box::pin(event_stream_for(&state, Some("page-1".to_string())));

        // The replacement is open before the old connection finishes closing,
        // which is exactly the ordering a browser reconnect produces.
        drop(first);
        release_after_grace(state.clone(), "page-1".to_string(), Duration::ZERO).await;

        assert_eq!(
            state.svc.documents.registration_count(),
            1,
            "a page that still holds a connection must keep its watches"
        );
        drop(second);
    }

    /// The other half: a page that really is gone loses its watches.
    #[tokio::test]
    async fn a_departed_page_loses_its_watches_after_the_grace() {
        let (state, _dir) = test_state();
        let (_ws, root) = workspace_with_a_document(&state);
        state
            .svc
            .watch_document("page-1", root.clone(), "a.md".to_string())
            .await
            .unwrap();

        let only = Box::pin(event_stream_for(&state, Some("page-1".to_string())));
        drop(only);
        release_after_grace(state.clone(), "page-1".to_string(), Duration::ZERO).await;

        assert_eq!(
            state.svc.documents.registration_count(),
            0,
            "a page with no connection left releases everything it held"
        );
        assert_eq!(state.svc.documents.watched_dir_count(), 0);
    }

    #[tokio::test]
    async fn emitted_cache_event_appears_on_stream() {
        let (state, _dir) = test_state();
        let mut stream = Box::pin(event_stream(&state));
        // Emit after the stream subscribed (event_stream subscribes eagerly).
        state.svc.watcher.emit(CacheEvent::GraphChanged {
            repo_id: PathBuf::from("/r/.git"),
        });
        let item = tokio::time::timeout(Duration::from_secs(2), stream.next())
            .await
            .expect("stream should yield before timeout");
        assert!(matches!(item, Some(Ok(_))));
    }

    /// The reading-width event rides the same generic `(name, Value)` channel,
    /// so the web transport needed no new machinery — this asserts the STREAM
    /// carries it. It publishes by hand and therefore says nothing about the
    /// producer: that `dispatch`'s `set_document_width` arm actually emits is
    /// covered by `dispatch::tests::set_document_width_emits_the_change_event`,
    /// which is where a deleted emit is caught.
    ///
    /// Named via the constant so a rename cannot leave this test passing
    /// against a name no longer in use.
    #[tokio::test]
    async fn document_width_event_appears_on_stream() {
        let (state, _dir) = test_state();
        let mut stream = Box::pin(event_stream(&state));
        let _ = state.extra_tx.send((
            openspec_app::events::EVENT_DOCUMENT_WIDTH_CHANGED.to_string(),
            Value::String("full".into()),
        ));
        let item = tokio::time::timeout(Duration::from_secs(2), stream.next())
            .await
            .expect("stream should yield before timeout");
        assert!(matches!(item, Some(Ok(_))));
    }

    /// The Commit history switch rides the same channel; as above, this pins
    /// the STREAM, and `dispatch::tests::set_commit_history_enabled_emits_the_change_event`
    /// pins the producer.
    #[tokio::test]
    async fn commit_history_event_appears_on_stream() {
        let (state, _dir) = test_state();
        let mut stream = Box::pin(event_stream(&state));
        let _ = state.extra_tx.send((
            openspec_app::events::EVENT_COMMIT_HISTORY_ENABLED_CHANGED.to_string(),
            Value::Bool(false),
        ));
        let item = tokio::time::timeout(Duration::from_secs(2), stream.next())
            .await
            .expect("stream should yield before timeout");
        assert!(matches!(item, Some(Ok(_))));
    }

    /// `pull-request-viewer`: *The browser skin edits the patterns*: storing
    /// the skip patterns through this transport's dispatch reaches the stream
    /// as a frame named for the event, carrying the list now stored — the
    /// producer and the stream together, read from the `Sse` response the
    /// handler builds.
    #[tokio::test]
    async fn a_stored_skip_pattern_list_reaches_the_stream() {
        let (state, _dir) = test_state();
        let mut body = Sse::new(event_stream(&state)).into_response().into_body();

        crate::dispatch::dispatch(
            &state.svc,
            &state.extra_tx,
            "set_review_skip_patterns",
            json!({ "patterns": ["docs/**"] }),
        )
        .await
        .expect("set_review_skip_patterns should succeed");

        assert_eq!(
            next_frame(&mut body).await,
            (
                openspec_app::EVENT_REVIEW_SKIP_PATTERNS_CHANGED.to_string(),
                json!({ "patterns": ["docs/**"] })
            )
        );
    }

    /// The next frame of an SSE response body, as its `event:` name and its
    /// parsed `data:` — what the browser's `EventSource` reads.
    async fn next_frame(body: &mut axum::body::Body) -> (String, Value) {
        let frame = tokio::time::timeout(Duration::from_secs(2), body.frame())
            .await
            .expect("stream should yield before timeout")
            .expect("the stream is open")
            .expect("a frame, not an error");
        let bytes = frame.into_data().expect("a data frame");
        let text = std::str::from_utf8(&bytes).expect("an SSE frame is UTF-8");
        let mut name = None;
        let mut data = None;
        for line in text.lines() {
            if let Some(event) = line.strip_prefix("event: ") {
                name = Some(event.to_string());
            } else if let Some(json) = line.strip_prefix("data: ") {
                data = Some(serde_json::from_str(json).expect("the data is JSON"));
            }
        }
        (
            name.expect("the frame is named"),
            data.expect("the frame has data"),
        )
    }

    /// A notice the service raises reaches the stream as a frame named for
    /// it, carrying its payload, through `notice_envelope` — the frame the
    /// desktop's notice forwarder emits as a Tauri event. Raised by the
    /// service itself, as a provider toggle or a stored mark raises it from
    /// either transport, and read from the `Sse` response the handler builds,
    /// never published on `extra_tx` by hand.
    #[tokio::test]
    async fn a_service_notice_reaches_the_stream_as_a_frame_named_for_it() {
        let (state, _dir) = test_state();
        let mut body = Sse::new(event_stream(&state)).into_response().into_body();

        state.svc.set_bitbucket_enabled(true).unwrap();
        state
            .svc
            .notify(ServiceNotice::ReviewProgressChanged(PullRequestReference {
                provider: PullRequestProvider::Github,
                owner: "acme".to_string(),
                repo: "api".to_string(),
                number: 42,
            }));

        assert_eq!(
            next_frame(&mut body).await,
            (
                EVENT_PULL_REQUEST_PROVIDER_CHANGED.to_string(),
                json!({ "provider": "bitbucket", "enabled": true })
            )
        );
        assert_eq!(
            next_frame(&mut body).await,
            (
                EVENT_REVIEW_PROGRESS_CHANGED.to_string(),
                json!({ "provider": "github", "owner": "acme", "repo": "api", "number": 42 })
            )
        );
    }

    /// `theme-system`: *A browser tab adopts a change made on the desktop*. An
    /// appearance stored through the service — as the desktop's
    /// `set_appearance` command stores it, no web dispatch involved — reaches
    /// a tab's stream as an `appearance-changed` frame carrying the pair.
    #[tokio::test]
    async fn an_appearance_stored_anywhere_reaches_the_stream() {
        let (state, _dir) = test_state();
        let mut body = Sse::new(event_stream(&state)).into_response().into_body();

        state
            .svc
            .set_appearance(openspec_app::Appearance {
                theme: openspec_app::Theme::Blueprint,
                scheme: openspec_app::ColorScheme::Light,
            })
            .unwrap();

        assert_eq!(
            next_frame(&mut body).await,
            (
                openspec_app::EVENT_APPEARANCE_CHANGED.to_string(),
                json!({ "theme": "blueprint", "scheme": "light" })
            )
        );
    }

    #[tokio::test]
    async fn stored_pr_content_loading_reaches_every_stream_without_content() {
        let (state, _dir) = test_state();
        let mut first = Sse::new(event_stream(&state)).into_response().into_body();
        let mut second = Sse::new(event_stream(&state)).into_response().into_body();
        state
            .svc
            .set_pr_content_loading(openspec_app::PrContentPreference::AutoShowImages, true)
            .await
            .unwrap();
        let expected = (
            "pr-content-loading-changed".to_string(),
            json!({"autoShowImages":true,"autoLoadLargeDiffs":false}),
        );
        assert_eq!(next_frame(&mut first).await, expected);
        assert_eq!(next_frame(&mut second).await, expected);
    }

    /// `pull-request-actions`: *Review Action State Synchronises Every Review
    /// Surface*. A review command answered by this transport makes the service
    /// raise an invalidation, and the stream carries it as a
    /// `review-action-changed` frame through `action_envelope`: the reference
    /// and the new phase, exactly, and none of the frozen draft's prose. The
    /// stream then keeps carrying the next shared notice.
    ///
    /// The invalidation here is an operation's, raised by Abandon on a seeded
    /// paused operation, because that is the one accepted review mutation
    /// this crate can cause without a provider: an accepted draft edit needs
    /// an authorised snapshot row and a cached detail only `openspec-app`'s
    /// own tests can seed. The draft-shaped payload goes through the same
    /// arm and the same envelope, whose two shapes `openspec-app` pins.
    #[tokio::test]
    async fn a_review_action_reaches_the_stream_as_its_invalidation_alone() {
        let (state, _dir) = test_state();
        let reference = review_reference();
        seed_paused_operation(&state, &reference);

        let mut body = Sse::new(event_stream(&state)).into_response().into_body();

        crate::review::invoke(
            &state.svc,
            &state.review,
            Some("http://localhost:4317"),
            "abandon_review_operation",
            json!({ "reference": reference }),
        )
        .await
        .expect("abandon finishes locally with no pending review");

        let (name, payload) = next_frame(&mut body).await;
        assert_eq!(name, EVENT_REVIEW_ACTION_CHANGED);
        assert_eq!(name, "review-action-changed");
        assert_eq!(
            payload,
            json!({
                "kind": "operation",
                "reference": {
                    "provider": "github",
                    "owner": "acme",
                    "repo": "api",
                    "number": 42
                },
                "phase": "abandoned"
            })
        );
        let text = payload.to_string();
        assert!(!text.contains(FROZEN_PROSE), "{text}");
        for forbidden in [
            "summary",
            "body",
            "items",
            "receipt",
            "ledger",
            "credential",
            "token",
            "fingerprint",
        ] {
            assert!(
                !text.contains(forbidden),
                "action frame leaked `{forbidden}`: {text}"
            );
        }

        state.svc.set_bitbucket_enabled(true).unwrap();
        assert_eq!(
            next_frame(&mut body).await,
            (
                EVENT_PULL_REQUEST_PROVIDER_CHANGED.to_string(),
                json!({ "provider": "bitbucket", "enabled": true })
            )
        );
    }

    /// A review command the boundary refuses moves nothing, so no frame is
    /// raised for it: the stream stays silent until the next real event.
    #[tokio::test]
    async fn a_refused_review_action_produces_no_frame() {
        let (state, _dir) = test_state();
        let reference = review_reference();
        seed_paused_operation(&state, &reference);
        let mut body = Sse::new(event_stream(&state)).into_response().into_body();

        let refused = crate::review::invoke(
            &state.svc,
            &state.review,
            None,
            "abandon_review_operation",
            json!({ "reference": reference }),
        )
        .await;
        assert!(
            matches!(refused, Err(crate::review::ReviewError::Forbidden(_))),
            "{refused:?}"
        );
        assert!(
            tokio::time::timeout(Duration::from_millis(100), body.frame())
                .await
                .is_err(),
            "a refused review action must not raise a frame"
        );
        assert_eq!(
            state
                .svc
                .action_store
                .unfinished_operation(&reference)
                .unwrap()
                .map(|operation| operation.phase),
            Some(OperationPhase::Paused),
            "the refused Abandon left the operation as it was"
        );
    }

    #[tokio::test]
    async fn presentation_event_appears_on_stream() {
        let (state, _dir) = test_state();
        let mut stream = Box::pin(event_stream(&state));
        let _ = state
            .extra_tx
            .send(("workspace-presentation-updated".into(), Value::Null));
        let item = tokio::time::timeout(Duration::from_secs(2), stream.next())
            .await
            .expect("stream should yield before timeout");
        assert!(matches!(item, Some(Ok(_))));
    }
}
