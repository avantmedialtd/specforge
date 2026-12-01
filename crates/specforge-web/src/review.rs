//! Review actions on the web transport: the browser skin's whole provider-write
//! surface, in one file (`pull-request-actions`: *Pull-Request Reviews in the
//! Desktop App and the Browser Skin*, *Browser Review Actions Hold to the
//! Trusted Boundary*; the `review-from-browser` change's design D1, D2, D4
//! and D6).
//!
//! The invoke handler consults this module **before** the general command
//! table, so `dispatch.rs` has no arm for any name below and still answers
//! `unknown command` for them if it is ever called directly.
//!
//! Eight commands are the desktop's, with the same names, camelCase arguments
//! and results: `get_review_action_state`, `create_review_draft`,
//! `edit_review_draft`, `recover_review_draft`, `start_review_draft_over`,
//! `resume_review_operation`, `abandon_review_operation` and
//! `act_on_pull_request` (an immediate thread or pull-request action). Each
//! runs its `AppService` method on the blocking pool.
//!
//! Three are this transport's own and stand where the desktop's native
//! `submit_review` does, which has no arm here. The page asks before it
//! submits, against a freeze this server holds:
//!
//! - `prepare_review_submission { reference, expectedRevision }` freezes one
//!   exact draft revision, keeps the private frozen value in server memory
//!   under a fresh random id, and answers `{ id, text }`. `text` is the page's
//!   question (`openspec_app::review_actions::confirmation_text`).
//! - `confirm_review_submission { id }` takes that frozen value out, once, and
//!   submits exactly it. An unknown, used or expired id is refused with a plain
//!   error and reaches no service method.
//! - `cancel_review_submission { id }` drops it. Idempotent.
//!
//! The frozen value, with the draft's prose, never crosses the wire and is
//! never persisted: it lives in this process's memory alone, so a restart
//! drops it. What is confirmed is the revision the server froze, so an edit
//! made while the question is open cannot change what is posted.
//!
//! The boundary ([`admit`]; `pull-request-actions`: *Browser Review Actions
//! Hold to the Trusted Boundary*): every command here is answered only by a server
//! whose trust mode is the allowlist (a loopback bind, which includes Tailscale
//! Serve) and only for a request that carries an `Origin` the authority guard
//! could check. Anything else is answered 403 before a service method runs. A
//! non-loopback bind accepts any authority and is unauthenticated; handing it
//! provider writes would let anyone on that network review as the configured
//! account.
//!
//! Refusals stay structured: a [`DraftMutationRefusal`] is answered
//! `{ "error": <text>, "refusal": <the refusal> }`, because the composer
//! depends on it (a revision conflict carries the current draft). Every other
//! error keeps the plain `{ "error": <text> }` envelope.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use openspec_app::pull_request_actions::{PullRequestAction, PullRequestActionRefusal};
use openspec_app::review_action_store::new_record_id;
use openspec_app::review_actions::{
    confirmation_text, DraftItemInput, DraftMutationRefusal, NativeConfirmation, ReviewFreeze,
};
use openspec_app::{AppService, PullRequestKey, PullRequestReference, ReviewDecision};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// The review-action commands the desktop app has too, under the same names.
pub(crate) const SHARED_COMMANDS: [&str; 8] = [
    "act_on_pull_request",
    "get_review_action_state",
    "create_review_draft",
    "edit_review_draft",
    "recover_review_draft",
    "start_review_draft_over",
    "resume_review_operation",
    "abandon_review_operation",
];

/// The web transport's own two-step submission, in place of the desktop's
/// native `submit_review`.
pub(crate) const SUBMISSION_COMMANDS: [&str; 3] = [
    "prepare_review_submission",
    "confirm_review_submission",
    "cancel_review_submission",
];

/// Whether `command` is one this module answers. `submit_review` is not: it
/// stays native-only and falls through to the command table's
/// `unknown command`.
pub(crate) fn is_review_command(command: &str) -> bool {
    SHARED_COMMANDS.contains(&command) || SUBMISSION_COMMANDS.contains(&command)
}

/// How many confirmations may be open at once across all pull requests. One
/// more drops the oldest.
pub(crate) const MAX_PENDING: usize = 32;

/// How long a prepared confirmation can still be confirmed.
pub(crate) const CONFIRMATION_LIFETIME: Duration = Duration::from_secs(10 * 60);

/// One frozen draft revision waiting for the reviewer's answer.
struct PendingConfirmation<F> {
    id: String,
    key: PullRequestKey,
    frozen: F,
    prepared_at: Instant,
}

/// The frozen draft revisions the page has been asked to confirm and has not
/// yet answered. Transport state: a server restart drops them, and the
/// reviewer submits again; nothing was journalled, so nothing is half-done.
///
/// The policy is pure, with the clock passed in: at most one per pull request
/// (a new one for the same pull request replaces the old), at most
/// [`MAX_PENDING`] in all (the oldest is dropped), each good for
/// [`CONFIRMATION_LIFETIME`], and each taken at most once.
///
/// Generic over the frozen value so the policy and the submission sequence are
/// tested without a provider; the server holds
/// `PendingConfirmations<ReviewFreeze>`.
pub(crate) struct PendingConfirmations<F> {
    /// Oldest first.
    entries: Vec<PendingConfirmation<F>>,
}

impl<F> Default for PendingConfirmations<F> {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
        }
    }
}

impl<F> PendingConfirmations<F> {
    /// Hold `frozen` under `id` for the pull request `key` names, as of `now`.
    /// Whatever was held for that pull request is dropped, as is anything
    /// expired, and then the oldest entries past the cap.
    pub(crate) fn hold(&mut self, id: String, key: PullRequestKey, frozen: F, now: Instant) {
        self.drop_expired(now);
        self.entries.retain(|entry| entry.key != key);
        self.entries.push(PendingConfirmation {
            id,
            key,
            frozen,
            prepared_at: now,
        });
        while self.entries.len() > MAX_PENDING {
            self.entries.remove(0);
        }
    }

    /// Take the frozen value held under `id` out, if it is still held and has
    /// not expired as of `now`. One shot: a second take of the same id answers
    /// `None`.
    pub(crate) fn take(&mut self, id: &str, now: Instant) -> Option<F> {
        self.drop_expired(now);
        let index = self.entries.iter().position(|entry| entry.id == id)?;
        Some(self.entries.remove(index).frozen)
    }

    /// Drop whatever is held under `id`. Dropping nothing is not an error.
    pub(crate) fn cancel(&mut self, id: &str) {
        self.entries.retain(|entry| entry.id != id);
    }

    fn drop_expired(&mut self, now: Instant) {
        self.entries.retain(|entry| {
            now.saturating_duration_since(entry.prepared_at) < CONFIRMATION_LIFETIME
        });
    }

    #[cfg(test)]
    fn len(&self) -> usize {
        self.entries.len()
    }
}

/// The pending confirmations as the server shares them between requests.
type Pending<F> = Arc<Mutex<PendingConfirmations<F>>>;

/// Lock the pending confirmations. A panic elsewhere while the lock was held
/// leaves a list that is still well formed, so a poisoned lock is entered
/// rather than propagated.
fn locked<F>(pending: &Pending<F>) -> std::sync::MutexGuard<'_, PendingConfirmations<F>> {
    pending.lock().unwrap_or_else(|e| e.into_inner())
}

/// What the invoke handler needs to answer review actions: whether this
/// server's trust boundary permits them at all, and the confirmations it is
/// holding.
#[derive(Clone)]
pub(crate) struct ReviewState {
    /// Whether the authority guard runs the allowlist, which is to say the
    /// server is bound to loopback. Under the any-authority mode of an
    /// explicit network bind this is false and every review action is refused.
    allowlisted: bool,
    pending: Pending<ReviewFreeze>,
}

impl ReviewState {
    pub(crate) fn new(allowlisted: bool) -> Self {
        Self {
            allowlisted,
            pending: Arc::default(),
        }
    }
}

/// Why a review-action command was not answered with a result.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum ReviewError {
    /// The boundary refused: 403, before any service method ran.
    Forbidden(String),
    /// Malformed arguments, or a confirmation that is no longer open: 422
    /// with the plain `{ error }` envelope.
    Plain(String),
    /// The service refused: 422 with `{ error, refusal }`.
    Refusal(DraftMutationRefusal),
    /// An immediate action was refused or may not have taken effect: 422
    /// with `{ error, refusal }`, the refusal as the desktop rejects with it.
    Action(PullRequestActionRefusal),
}

impl IntoResponse for ReviewError {
    fn into_response(self) -> Response {
        match self {
            ReviewError::Forbidden(reason) => {
                (StatusCode::FORBIDDEN, Json(json!({ "error": reason }))).into_response()
            }
            ReviewError::Plain(message) => (
                StatusCode::UNPROCESSABLE_ENTITY,
                Json(json!({ "error": message })),
            )
                .into_response(),
            ReviewError::Refusal(refusal) => {
                let error = refusal_text(&refusal);
                // The refusal is a plain tagged union of strings, numbers and
                // a draft; if it ever failed to serialize, the readable text
                // still answers.
                let body = match serde_json::to_value(&refusal) {
                    Ok(refusal) => json!({ "error": error, "refusal": refusal }),
                    Err(_) => json!({ "error": error }),
                };
                (StatusCode::UNPROCESSABLE_ENTITY, Json(body)).into_response()
            }
            ReviewError::Action(refusal) => {
                let refusal = serde_json::to_value(&refusal).unwrap_or(Value::Null);
                let kind = refusal
                    .get("kind")
                    .and_then(Value::as_str)
                    .unwrap_or("refused")
                    .to_string();
                let body = json!({
                    "error": format!("the pull-request action was refused: {kind}"),
                    "refusal": refusal,
                });
                (StatusCode::UNPROCESSABLE_ENTITY, Json(body)).into_response()
            }
        }
    }
}

/// A refusal in words, for the envelope's `error`: what a client that does not
/// read `refusal` shows. It names no draft prose; a conflict's current draft
/// rides only in `refusal`.
fn refusal_text(refusal: &DraftMutationRefusal) -> String {
    match refusal {
        DraftMutationRefusal::StoreCorrupt { reason } => {
            format!("the review action store is damaged: {reason}")
        }
        DraftMutationRefusal::StoreFailure { reason } => {
            format!("the review action store could not be read or written: {reason}")
        }
        DraftMutationRefusal::Blocked { reason } => {
            // The reason's wire name, the one the composer words: a second
            // sentence per reason here would only drift from the service's.
            let name = serde_json::to_value(reason)
                .ok()
                .and_then(|value| value.as_str().map(str::to_string))
                .unwrap_or_else(|| "blocked".to_string());
            format!("review actions are blocked for this pull request ({name})")
        }
        DraftMutationRefusal::NoDraft => {
            "there is no current draft for this pull request".to_string()
        }
        DraftMutationRefusal::OperationUnfinished => {
            "an earlier review of this pull request is still unfinished".to_string()
        }
        DraftMutationRefusal::NoOperation => "there is no review operation to act on".to_string(),
        DraftMutationRefusal::OperationLive => "the review operation is still running".to_string(),
        DraftMutationRefusal::OperationFinished => {
            "the review operation has already finished".to_string()
        }
        DraftMutationRefusal::OperationNotEligible { reason } => reason.clone(),
        DraftMutationRefusal::StaleRevision { .. } => {
            "the draft changed since it was read".to_string()
        }
        DraftMutationRefusal::ContentTooLarge => {
            "a summary or comment is too large, or the draft holds too many items".to_string()
        }
        DraftMutationRefusal::StaleAnchor { at } => {
            format!("the draft item at position {at} no longer anchors a current line or thread")
        }
        DraftMutationRefusal::EmptyContent { at: Some(at) } => {
            format!("the draft item at position {at} is empty")
        }
        DraftMutationRefusal::EmptyContent { at: None } => "the summary is empty".to_string(),
        DraftMutationRefusal::RevisionClaimed { .. } => {
            "this draft revision was already submitted".to_string()
        }
        DraftMutationRefusal::NoContent => {
            "a review needs a summary, a comment or a reply".to_string()
        }
    }
}

/// The boundary every review-action command stands behind
/// (`pull-request-actions`: *Browser Review Actions Hold to the Trusted
/// Boundary*; design D6). A refusal here is an HTTP 403, where a refusal by
/// the service is a 422 carrying the structured refusal.
///
/// `allowlisted` is whether the server's trust mode is the allowlist, and
/// `origin` the request's `Origin` as the authority guard read it. Under the
/// allowlist the guard has already refused an `Origin` it does not accept, so
/// a present one is an accepted one; requiring it means a write is never taken
/// from a request the origin check could not see. A browser pays nothing for
/// that: every `fetch` POST sends the header.
pub(crate) fn admit(allowlisted: bool, origin: Option<&str>) -> Result<(), ReviewError> {
    if !allowlisted {
        return Err(ReviewError::Forbidden(
            "review actions are off on this server: it is bound to a non-loopback address, \
             which is unauthenticated. Serve on loopback (the default), directly or through \
             Tailscale Serve, to review from the browser."
                .to_string(),
        ));
    }
    if origin.is_none() {
        return Err(ReviewError::Forbidden(
            "review actions are answered only for the served page: this request carried no \
             Origin header."
                .to_string(),
        ));
    }
    Ok(())
}

/// Answer one review-action command, or refuse it at the boundary before any
/// service method runs. `origin` is the request's `Origin` header when it is
/// present and readable as text, which is exactly when the authority guard
/// checked it.
pub(crate) async fn invoke(
    svc: &AppService,
    review: &ReviewState,
    origin: Option<&str>,
    command: &str,
    args: Value,
) -> Result<Value, ReviewError> {
    admit(review.allowlisted, origin)?;
    run(svc, &review.pending, command, args, Instant::now()).await
}

/// The command table behind the boundary.
async fn run(
    svc: &AppService,
    pending: &Pending<ReviewFreeze>,
    command: &str,
    args: Value,
    now: Instant,
) -> Result<Value, ReviewError> {
    match command {
        // One pull request's review-action state. The read may reconcile a
        // paused operation's uncertain writes with bounded provider reads.
        "get_review_action_state" => {
            let a: ReferenceArg = parse(args)?;
            let svc = svc.clone();
            to_val(blocking(move || svc.review_action_state(&a.reference)).await?)
        }
        "create_review_draft" => {
            let a: ReferenceArg = parse(args)?;
            let svc = svc.clone();
            to_val(blocking(move || svc.create_review_draft(&a.reference)).await?)
        }
        "edit_review_draft" => {
            let a: EditArg = parse(args)?;
            let svc = svc.clone();
            to_val(
                blocking(move || {
                    svc.edit_review_draft(
                        &a.reference,
                        a.expected_revision,
                        a.decision,
                        a.summary,
                        a.items,
                    )
                })
                .await?,
            )
        }
        "recover_review_draft" => {
            let a: RevisionArg = parse(args)?;
            let svc = svc.clone();
            to_val(
                blocking(move || {
                    svc.recover_review_draft_stale_basis(&a.reference, a.expected_revision)
                })
                .await?,
            )
        }
        "start_review_draft_over" => {
            let a: ReferenceArg = parse(args)?;
            let svc = svc.clone();
            to_val(blocking(move || svc.start_review_draft_over(&a.reference)).await?)
        }
        "act_on_pull_request" => {
            let a: ActionArg = parse(args)?;
            let svc = svc.clone();
            match tokio::task::spawn_blocking(move || {
                svc.act_on_pull_request(&a.reference, &a.action)
            })
            .await
            {
                Ok(Ok(())) => Ok(Value::Null),
                Ok(Err(refusal)) => Err(ReviewError::Action(refusal)),
                Err(_) => Err(ReviewError::Action(PullRequestActionRefusal::Uncertain)),
            }
        }
        "resume_review_operation" => {
            let a: ReferenceArg = parse(args)?;
            let svc = svc.clone();
            blocking(move || svc.resume_review_operation(&a.reference)).await?;
            Ok(Value::Null)
        }
        "abandon_review_operation" => {
            let a: ReferenceArg = parse(args)?;
            let svc = svc.clone();
            blocking(move || svc.abandon_review_operation(&a.reference)).await?;
            Ok(Value::Null)
        }
        "prepare_review_submission" => {
            let a: RevisionArg = parse(args)?;
            to_val(prepare(svc, pending, a.reference, a.expected_revision, now).await?)
        }
        "confirm_review_submission" => {
            let a: ConfirmationArg = parse(args)?;
            confirm(svc, pending, &a.id, now).await?;
            Ok(Value::Null)
        }
        "cancel_review_submission" => {
            let a: ConfirmationArg = parse(args)?;
            cancel(pending, &a.id);
            Ok(Value::Null)
        }
        other => Err(ReviewError::Plain(format!("unknown command: {other}"))),
    }
}

/// The two service operations the in-page confirmation needs. [`AppService`]
/// is the only production implementation; the tests substitute one that
/// records what it was handed, since a real freeze needs a provider snapshot
/// and a cached detail this crate cannot seed.
pub(crate) trait Submission: Clone + Send + 'static {
    /// The private frozen revision a confirmation must hand back unchanged.
    type Frozen: Send + 'static;

    /// Validate and freeze `expected_revision`, returning the non-secret
    /// summary and the private frozen value.
    fn freeze(
        &self,
        reference: &PullRequestReference,
        expected_revision: u64,
    ) -> Result<(NativeConfirmation, Self::Frozen), DraftMutationRefusal>;

    /// Accept the frozen value exactly once and start its operation.
    fn submit(&self, frozen: Self::Frozen) -> Result<(), DraftMutationRefusal>;
}

impl Submission for AppService {
    type Frozen = ReviewFreeze;

    fn freeze(
        &self,
        reference: &PullRequestReference,
        expected_revision: u64,
    ) -> Result<(NativeConfirmation, ReviewFreeze), DraftMutationRefusal> {
        self.freeze_review_draft(reference, expected_revision)
    }

    fn submit(&self, frozen: ReviewFreeze) -> Result<(), DraftMutationRefusal> {
        self.submit_review_confirmation(frozen)
    }
}

/// What `prepare_review_submission` answers: the id to confirm or cancel by,
/// and the words to show. Nothing of the frozen draft rides along.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ReviewConfirmationRequest {
    pub(crate) id: String,
    pub(crate) text: String,
}

/// Freeze one draft revision and hold it for the reviewer's answer. A refused
/// freeze holds nothing, so there is nothing to confirm.
async fn prepare<S: Submission>(
    svc: &S,
    pending: &Pending<S::Frozen>,
    reference: PullRequestReference,
    expected_revision: u64,
    now: Instant,
) -> Result<ReviewConfirmationRequest, ReviewError> {
    let key = reference.key();
    let service = svc.clone();
    let (confirmation, frozen) =
        blocking(move || service.freeze(&reference, expected_revision)).await?;
    let id = new_record_id();
    locked(pending).hold(id.clone(), key, frozen, now);
    Ok(ReviewConfirmationRequest {
        id,
        text: confirmation_text(&confirmation),
    })
}

/// Submit exactly the frozen value held under `id`, once. An id that is
/// unknown, already answered or expired reaches no service method. The value
/// is taken out before the service is called, so a refused or failed
/// submission cannot be confirmed a second time either: the service already
/// allows one operation per frozen revision, and the reviewer prepares again.
async fn confirm<S: Submission>(
    svc: &S,
    pending: &Pending<S::Frozen>,
    id: &str,
    now: Instant,
) -> Result<(), ReviewError> {
    let Some(frozen) = locked(pending).take(id, now) else {
        return Err(ReviewError::Plain(
            "this confirmation is no longer open: it was already answered, or it expired. \
             Submit the review again."
                .to_string(),
        ));
    };
    let service = svc.clone();
    blocking(move || service.submit(frozen)).await
}

/// Drop the frozen value held under `id`, if any. Nothing was journalled and
/// nothing is sent.
fn cancel<F>(pending: &Pending<F>, id: &str) {
    locked(pending).cancel(id);
}

/// Run one review-action service call on the blocking pool, as the desktop's
/// commands do: it reads and writes the action store, may resolve a
/// credential and may talk to a provider. A task that panicked or was
/// cancelled is a store failure, never a silent success.
async fn blocking<T, F>(work: F) -> Result<T, ReviewError>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, DraftMutationRefusal> + Send + 'static,
{
    match tokio::task::spawn_blocking(work).await {
        Ok(result) => result.map_err(ReviewError::Refusal),
        Err(error) => Err(ReviewError::Refusal(DraftMutationRefusal::StoreFailure {
            reason: format!("the review action ended unexpectedly: {error}"),
        })),
    }
}

/// Serialize a command result to JSON.
fn to_val<T: Serialize>(value: T) -> Result<Value, ReviewError> {
    serde_json::to_value(value)
        .map_err(|e| ReviewError::Plain(format!("failed to serialize result: {e}")))
}

/// Deserialize a command's arguments object into its typed shape.
fn parse<T: serde::de::DeserializeOwned>(args: Value) -> Result<T, ReviewError> {
    serde_json::from_value(args).map_err(|e| ReviewError::Plain(format!("invalid arguments: {e}")))
}

// Argument shapes. camelCase, the keys the desktop commands take.

/// An immediate action's arguments.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ActionArg {
    reference: PullRequestReference,
    action: PullRequestAction,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReferenceArg {
    reference: PullRequestReference,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RevisionArg {
    reference: PullRequestReference,
    expected_revision: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct EditArg {
    reference: PullRequestReference,
    expected_revision: u64,
    decision: ReviewDecision,
    /// Absent or `null` for no summary, as the desktop command takes it.
    #[serde(default)]
    summary: Option<String>,
    items: Vec<DraftItemInput>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ConfirmationArg {
    id: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use http_body_util::BodyExt;
    use openspec_app::review_actions::{BlockedReason, CommitBasis, ReviewDraft};
    use openspec_app::PullRequestProvider;

    fn reference(number: u64) -> PullRequestReference {
        PullRequestReference {
            provider: PullRequestProvider::Github,
            owner: "acme".to_string(),
            repo: "api".to_string(),
            number,
        }
    }

    fn key(number: u64) -> PullRequestKey {
        reference(number).key()
    }

    // ---- The pending-confirmation policy ---------------------------------

    #[test]
    fn a_held_confirmation_is_taken_exactly_once() {
        let start = Instant::now();
        let mut pending = PendingConfirmations::default();
        pending.hold("a".to_string(), key(1), "frozen-a", start);

        assert_eq!(pending.take("a", start), Some("frozen-a"));
        assert_eq!(pending.take("a", start), None, "one shot");
        assert_eq!(pending.len(), 0);
    }

    #[test]
    fn an_unknown_id_takes_nothing_and_leaves_the_rest() {
        let start = Instant::now();
        let mut pending = PendingConfirmations::default();
        pending.hold("a".to_string(), key(1), "frozen-a", start);

        assert_eq!(pending.take("b", start), None);
        assert_eq!(pending.len(), 1);
        assert_eq!(pending.take("a", start), Some("frozen-a"));
    }

    #[test]
    fn a_confirmation_is_good_for_ten_minutes_and_no_longer() {
        assert_eq!(CONFIRMATION_LIFETIME, Duration::from_secs(600));
        let start = Instant::now();

        let mut pending = PendingConfirmations::default();
        pending.hold("a".to_string(), key(1), "frozen-a", start);
        let just_inside = start + Duration::from_secs(599);
        assert_eq!(pending.take("a", just_inside), Some("frozen-a"));

        let mut pending = PendingConfirmations::default();
        pending.hold("a".to_string(), key(1), "frozen-a", start);
        assert_eq!(pending.take("a", start + CONFIRMATION_LIFETIME), None);
        assert_eq!(pending.len(), 0, "the expired value was dropped");
    }

    /// An expired confirmation is dropped by the next hold too, so a server
    /// that only ever prepares does not keep frozen prose forever.
    #[test]
    fn holding_a_new_confirmation_drops_the_expired_ones() {
        let start = Instant::now();
        let mut pending = PendingConfirmations::default();
        pending.hold("old".to_string(), key(1), "frozen-old", start);
        pending.hold(
            "new".to_string(),
            key(2),
            "frozen-new",
            start + CONFIRMATION_LIFETIME,
        );

        assert_eq!(pending.len(), 1);
        assert_eq!(
            pending.take("new", start + CONFIRMATION_LIFETIME),
            Some("frozen-new")
        );
    }

    #[test]
    fn a_new_confirmation_for_the_same_pull_request_replaces_the_old() {
        let start = Instant::now();
        let mut pending = PendingConfirmations::default();
        pending.hold("first".to_string(), key(1), "frozen-first", start);
        pending.hold("other".to_string(), key(2), "frozen-other", start);
        // The same pull request, spelt in another case: one canonical key.
        let respelt = PullRequestReference {
            owner: "ACME".to_string(),
            repo: "Api".to_string(),
            ..reference(1)
        };
        pending.hold("second".to_string(), respelt.key(), "frozen-second", start);

        assert_eq!(pending.len(), 2);
        assert_eq!(pending.take("first", start), None, "replaced");
        assert_eq!(pending.take("second", start), Some("frozen-second"));
        assert_eq!(
            pending.take("other", start),
            Some("frozen-other"),
            "another pull request's confirmation is untouched"
        );
    }

    #[test]
    fn the_thirty_third_confirmation_drops_the_oldest() {
        assert_eq!(MAX_PENDING, 32);
        let start = Instant::now();
        let mut pending = PendingConfirmations::default();
        for number in 1..=33u64 {
            pending.hold(format!("id-{number}"), key(number), number, start);
            assert!(pending.len() <= MAX_PENDING);
        }

        assert_eq!(pending.len(), 32);
        assert_eq!(pending.take("id-1", start), None, "the oldest was dropped");
        for number in 2..=33u64 {
            assert_eq!(pending.take(&format!("id-{number}"), start), Some(number));
        }
    }

    #[test]
    fn cancelling_drops_only_the_named_confirmation() {
        let start = Instant::now();
        let mut pending = PendingConfirmations::default();
        pending.hold("a".to_string(), key(1), "frozen-a", start);
        pending.hold("b".to_string(), key(2), "frozen-b", start);

        pending.cancel("a");
        pending.cancel("a");
        pending.cancel("never-held");

        assert_eq!(pending.len(), 1);
        assert_eq!(pending.take("a", start), None);
        assert_eq!(pending.take("b", start), Some("frozen-b"));
    }

    // ---- The boundary ------------------------------------------------------

    #[test]
    fn the_boundary_admits_only_an_allowlisted_server_and_a_present_origin() {
        assert_eq!(admit(true, Some("http://localhost:4317")), Ok(()));

        for origin in [Some("http://localhost:4317"), None] {
            let Err(ReviewError::Forbidden(reason)) = admit(false, origin) else {
                panic!("a non-loopback bind must refuse review actions");
            };
            assert!(reason.contains("non-loopback"), "{reason}");
        }

        let Err(ReviewError::Forbidden(reason)) = admit(true, None) else {
            panic!("a request without an Origin must be refused");
        };
        assert!(reason.contains("Origin"), "{reason}");
    }

    /// `submit_review` is the desktop's native command: this module does not
    /// answer it, so it reaches the command table and is unknown there. The
    /// credential setters are not review actions at all.
    #[test]
    fn the_module_answers_exactly_its_eleven_commands() {
        for command in SHARED_COMMANDS.iter().chain(&SUBMISSION_COMMANDS) {
            assert!(is_review_command(command), "{command}");
        }
        assert_eq!(SHARED_COMMANDS.len() + SUBMISSION_COMMANDS.len(), 11);
        for command in [
            "submit_review",
            "set_github_token",
            "set_bitbucket_credentials",
            "get_review_progress",
            "",
        ] {
            assert!(!is_review_command(command), "{command}");
        }
    }

    // ---- The error envelopes ----------------------------------------------

    async fn envelope(error: ReviewError) -> (StatusCode, Value) {
        let response = error.into_response();
        let status = response.status();
        let body = response.into_body().collect().await.unwrap().to_bytes();
        (status, serde_json::from_slice(&body).unwrap())
    }

    fn draft(revision: u64) -> ReviewDraft {
        ReviewDraft {
            id: "draft-1".to_string(),
            reference: reference(7),
            revision,
            basis: CommitBasis {
                head: "0".repeat(40),
                base: "1".repeat(40),
            },
            decision: ReviewDecision::Comment,
            summary: "Private prose of the draft.".to_string(),
            items: Vec::new(),
        }
    }

    #[tokio::test]
    async fn a_refusal_is_answered_with_its_words_and_its_structure() {
        let (status, body) = envelope(ReviewError::Refusal(DraftMutationRefusal::Blocked {
            reason: BlockedReason::StaleCommits,
        }))
        .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(
            body,
            json!({
                "error": "review actions are blocked for this pull request (staleCommits)",
                "refusal": { "kind": "blocked", "reason": "staleCommits" }
            })
        );

        // A conflict carries the current draft in `refusal`, which is what the
        // composer adopts, and none of its prose in `error`.
        let (status, body) = envelope(ReviewError::Refusal(DraftMutationRefusal::StaleRevision {
            current: Box::new(draft(4)),
        }))
        .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(body["error"], "the draft changed since it was read");
        assert_eq!(body["refusal"]["kind"], "staleRevision");
        assert_eq!(
            body["refusal"]["current"],
            serde_json::to_value(draft(4)).unwrap()
        );
    }

    #[tokio::test]
    async fn plain_and_forbidden_errors_keep_the_plain_envelope() {
        let (status, body) = envelope(ReviewError::Plain("invalid arguments: x".to_string())).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(body, json!({ "error": "invalid arguments: x" }));

        let (status, body) = envelope(ReviewError::Forbidden("not here".to_string())).await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        assert_eq!(body, json!({ "error": "not here" }));
    }

    /// Every refusal has words of its own, and none of them is the draft.
    #[test]
    fn every_refusal_is_worded_without_draft_prose() {
        let refusals = [
            DraftMutationRefusal::StoreCorrupt {
                reason: "bad json".to_string(),
            },
            DraftMutationRefusal::StoreFailure {
                reason: "disk full".to_string(),
            },
            DraftMutationRefusal::Blocked {
                reason: BlockedReason::NotListed,
            },
            DraftMutationRefusal::NoDraft,
            DraftMutationRefusal::OperationUnfinished,
            DraftMutationRefusal::NoOperation,
            DraftMutationRefusal::OperationLive,
            DraftMutationRefusal::OperationFinished,
            DraftMutationRefusal::OperationNotEligible {
                reason: "the last write is uncertain".to_string(),
            },
            DraftMutationRefusal::StaleRevision {
                current: Box::new(draft(2)),
            },
            DraftMutationRefusal::ContentTooLarge,
            DraftMutationRefusal::StaleAnchor { at: 3 },
            DraftMutationRefusal::EmptyContent { at: Some(1) },
            DraftMutationRefusal::EmptyContent { at: None },
            DraftMutationRefusal::RevisionClaimed {
                current: Box::new(draft(2)),
            },
            DraftMutationRefusal::NoContent,
        ];
        let mut seen = std::collections::HashSet::new();
        for refusal in &refusals {
            let text = refusal_text(refusal);
            assert!(!text.trim().is_empty(), "{refusal:?}");
            assert!(!text.contains("Private prose"), "{text}");
            assert!(seen.insert(text.clone()), "two refusals share `{text}`");
        }
        assert_eq!(
            refusal_text(&DraftMutationRefusal::OperationNotEligible {
                reason: "the last write is uncertain".to_string()
            }),
            "the last write is uncertain",
            "the service's own sentence is passed on"
        );
    }

    // ---- The in-page submission sequence ------------------------------------
    //
    // A real freeze needs an authorised snapshot row and a cached detail,
    // which only `openspec-app`'s own tests can seed. The sequence is generic
    // over the service for that reason, and these tests model the service's
    // two operations and record what they were handed.

    /// What the fake froze: enough to tell one frozen value from every other.
    #[derive(Debug, Clone, PartialEq, Eq)]
    struct FakeFrozen {
        reference: PullRequestReference,
        revision: u64,
        /// Which freeze call produced it, counting from one.
        freeze_call: usize,
    }

    #[derive(Default)]
    struct FakeLog {
        /// The revision the fake's draft is at; a freeze of any other refuses.
        revision: u64,
        freezes: usize,
        submitted: Vec<FakeFrozen>,
        /// Refuse the next submission, as the service does when Start over
        /// replaced the draft while the question was open.
        refuse_submit: bool,
    }

    #[derive(Clone, Default)]
    struct FakeService {
        log: Arc<Mutex<FakeLog>>,
    }

    impl FakeService {
        fn at_revision(revision: u64) -> Self {
            let service = Self::default();
            service.log.lock().unwrap().revision = revision;
            service
        }

        fn submitted(&self) -> Vec<FakeFrozen> {
            self.log.lock().unwrap().submitted.clone()
        }

        fn freezes(&self) -> usize {
            self.log.lock().unwrap().freezes
        }
    }

    impl Submission for FakeService {
        type Frozen = FakeFrozen;

        fn freeze(
            &self,
            reference: &PullRequestReference,
            expected_revision: u64,
        ) -> Result<(NativeConfirmation, FakeFrozen), DraftMutationRefusal> {
            let mut log = self.log.lock().unwrap();
            if log.revision != expected_revision {
                return Err(DraftMutationRefusal::StaleRevision {
                    current: Box::new(draft(log.revision)),
                });
            }
            log.freezes += 1;
            Ok((
                NativeConfirmation {
                    reference: reference.clone(),
                    decision: ReviewDecision::Approve,
                    summary_present: true,
                    inline_comments: 2,
                    replies: 1,
                    frozen_revision: expected_revision,
                },
                FakeFrozen {
                    reference: reference.clone(),
                    revision: expected_revision,
                    freeze_call: log.freezes,
                },
            ))
        }

        fn submit(&self, frozen: FakeFrozen) -> Result<(), DraftMutationRefusal> {
            let mut log = self.log.lock().unwrap();
            if log.refuse_submit {
                return Err(DraftMutationRefusal::StaleRevision {
                    current: Box::new(draft(1)),
                });
            }
            log.submitted.push(frozen);
            Ok(())
        }
    }

    fn no_longer_open(result: Result<(), ReviewError>) {
        let Err(ReviewError::Plain(message)) = result else {
            panic!("expected the plain no-longer-open error, got {result:?}");
        };
        assert!(message.contains("no longer open"), "{message}");
        assert!(message.contains("Submit the review again"), "{message}");
    }

    #[tokio::test]
    async fn confirming_submits_exactly_the_frozen_value_once() {
        let svc = FakeService::at_revision(12);
        let pending = Pending::<FakeFrozen>::default();
        let now = Instant::now();

        let request = prepare(&svc, &pending, reference(7), 12, now)
            .await
            .unwrap();
        // A fresh random id in the UUID grammar, and the shared words.
        assert_eq!(request.id.len(), 36, "{}", request.id);
        assert_eq!(
            request.text,
            confirmation_text(&NativeConfirmation {
                reference: reference(7),
                decision: ReviewDecision::Approve,
                summary_present: true,
                inline_comments: 2,
                replies: 1,
                frozen_revision: 12,
            })
        );
        assert!(svc.submitted().is_empty(), "preparing submits nothing");

        // The draft moves on while the question is open; what is confirmed is
        // still the revision frozen when it was asked.
        svc.log.lock().unwrap().revision = 13;

        confirm(&svc, &pending, &request.id, now).await.unwrap();
        let frozen = FakeFrozen {
            reference: reference(7),
            revision: 12,
            freeze_call: 1,
        };
        let submitted_once = vec![frozen];
        assert_eq!(svc.submitted(), submitted_once);

        no_longer_open(confirm(&svc, &pending, &request.id, now).await);
        assert_eq!(
            svc.submitted(),
            submitted_once,
            "a second confirm sent nothing"
        );
    }

    #[tokio::test]
    async fn two_prepares_mint_different_ids() {
        let svc = FakeService::at_revision(1);
        let pending = Pending::<FakeFrozen>::default();
        let now = Instant::now();
        let first = prepare(&svc, &pending, reference(1), 1, now).await.unwrap();
        let second = prepare(&svc, &pending, reference(2), 1, now).await.unwrap();
        assert_ne!(first.id, second.id);
    }

    #[tokio::test]
    async fn cancelling_drops_the_frozen_value_and_submits_nothing() {
        let svc = FakeService::at_revision(3);
        let pending = Pending::<FakeFrozen>::default();
        let now = Instant::now();
        let request = prepare(&svc, &pending, reference(7), 3, now).await.unwrap();

        cancel(&pending, &request.id);
        cancel(&pending, &request.id);

        no_longer_open(confirm(&svc, &pending, &request.id, now).await);
        assert!(svc.submitted().is_empty());
        assert_eq!(locked(&pending).len(), 0);
    }

    #[tokio::test]
    async fn an_expired_or_unknown_confirmation_reaches_no_service_method() {
        let svc = FakeService::at_revision(3);
        let pending = Pending::<FakeFrozen>::default();
        let now = Instant::now();
        let request = prepare(&svc, &pending, reference(7), 3, now).await.unwrap();

        no_longer_open(confirm(&svc, &pending, "not-an-id", now).await);
        no_longer_open(confirm(&svc, &pending, &request.id, now + CONFIRMATION_LIFETIME).await);
        assert!(svc.submitted().is_empty());
    }

    #[tokio::test]
    async fn a_refused_freeze_holds_nothing_to_confirm() {
        let svc = FakeService::at_revision(12);
        let pending = Pending::<FakeFrozen>::default();

        let refused = prepare(&svc, &pending, reference(7), 11, Instant::now()).await;
        assert_eq!(
            refused,
            Err(ReviewError::Refusal(DraftMutationRefusal::StaleRevision {
                current: Box::new(draft(12))
            }))
        );
        assert_eq!(svc.freezes(), 0);
        assert_eq!(locked(&pending).len(), 0);
    }

    #[tokio::test]
    async fn a_second_prepare_for_the_pull_request_replaces_the_first() {
        let svc = FakeService::at_revision(5);
        let pending = Pending::<FakeFrozen>::default();
        let now = Instant::now();
        let first = prepare(&svc, &pending, reference(7), 5, now).await.unwrap();
        let second = prepare(&svc, &pending, reference(7), 5, now).await.unwrap();

        no_longer_open(confirm(&svc, &pending, &first.id, now).await);
        confirm(&svc, &pending, &second.id, now).await.unwrap();
        assert_eq!(
            svc.submitted(),
            [FakeFrozen {
                reference: reference(7),
                revision: 5,
                freeze_call: 2,
            }],
            "the second freeze's own value, not the first's"
        );
    }

    /// The service's acceptance checks still decide: a submission it refuses
    /// is answered as the structured refusal, and the freeze is spent.
    #[tokio::test]
    async fn a_submission_the_service_refuses_is_a_structured_refusal() {
        let svc = FakeService::at_revision(5);
        let pending = Pending::<FakeFrozen>::default();
        let now = Instant::now();
        let request = prepare(&svc, &pending, reference(7), 5, now).await.unwrap();
        svc.log.lock().unwrap().refuse_submit = true;

        assert_eq!(
            confirm(&svc, &pending, &request.id, now).await,
            Err(ReviewError::Refusal(DraftMutationRefusal::StaleRevision {
                current: Box::new(draft(1))
            }))
        );
        svc.log.lock().unwrap().refuse_submit = false;
        no_longer_open(confirm(&svc, &pending, &request.id, now).await);
        assert!(svc.submitted().is_empty());
    }

    // ---- The real service behind the commands -------------------------------

    fn service() -> (AppService, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        (AppService::bootstrap(dir.path().to_path_buf()), dir)
    }

    fn reference_json() -> Value {
        json!({ "provider": "github", "owner": "acme", "repo": "api", "number": 42 })
    }

    /// The boundary stands before argument parsing and before the service:
    /// even a malformed request is answered 403, and nothing is created.
    #[tokio::test]
    async fn a_refused_request_is_refused_before_anything_else() {
        let (svc, dir) = service();
        for (review, origin) in [
            (ReviewState::new(false), Some("http://evil.example")),
            (ReviewState::new(true), None),
        ] {
            for command in SHARED_COMMANDS.iter().chain(&SUBMISSION_COMMANDS) {
                let refused = invoke(&svc, &review, origin, command, json!({ "bogus": true }))
                    .await
                    .expect_err("the boundary refuses");
                assert!(
                    matches!(refused, ReviewError::Forbidden(_)),
                    "{command}: {refused:?}"
                );
            }
        }
        assert!(!dir.path().join("pull-request-actions.json").exists());
    }

    #[tokio::test]
    async fn malformed_arguments_are_a_plain_error() {
        let (svc, _dir) = service();
        let review = ReviewState::new(true);
        let origin = Some("http://localhost:4317");
        for command in SHARED_COMMANDS.iter().chain(&SUBMISSION_COMMANDS) {
            let refused = invoke(&svc, &review, origin, command, json!({ "bogus": true }))
                .await
                .expect_err("the arguments do not parse");
            let ReviewError::Plain(message) = refused else {
                panic!("{command}: expected a plain error, got {refused:?}");
            };
            assert!(message.starts_with("invalid arguments: "), "{message}");
        }
    }

    /// The edit's summary may be absent, as the desktop command takes it: the
    /// request parses and reaches the service, which has no draft to edit.
    #[tokio::test]
    async fn an_edit_without_a_summary_key_reaches_the_service() {
        let (svc, _dir) = service();
        let refused = invoke(
            &svc,
            &ReviewState::new(true),
            Some("http://localhost:4317"),
            "edit_review_draft",
            json!({
                "reference": reference_json(),
                "expectedRevision": 1,
                "decision": "requestChanges",
                "items": [
                    { "kind": "newReply", "body": "Agreed.", "target": "PRRT_1" },
                    { "kind": "newInline", "body": "Here.", "path": "a.rs", "side": "new", "line": 3 }
                ],
            }),
        )
        .await;
        assert_eq!(
            refused,
            Err(ReviewError::Refusal(DraftMutationRefusal::NoDraft))
        );
    }

    /// With no draft there is nothing to freeze, so nothing is held, and a
    /// confirmation that was never prepared sends nothing.
    #[tokio::test]
    async fn the_real_service_refuses_a_missing_draft_before_anything_is_held() {
        let (svc, _dir) = service();
        let review = ReviewState::new(true);
        let origin = Some("http://localhost:4317");

        let refused = invoke(
            &svc,
            &review,
            origin,
            "prepare_review_submission",
            json!({ "reference": reference_json(), "expectedRevision": 1 }),
        )
        .await;
        assert_eq!(
            refused,
            Err(ReviewError::Refusal(DraftMutationRefusal::NoDraft))
        );
        assert_eq!(locked(&review.pending).len(), 0);

        let confirmed = invoke(
            &svc,
            &review,
            origin,
            "confirm_review_submission",
            json!({ "id": "5f0c9a0e-0000-4000-8000-000000000000" }),
        )
        .await
        .map(|_| ());
        no_longer_open(confirmed);

        let cancelled = invoke(
            &svc,
            &review,
            origin,
            "cancel_review_submission",
            json!({ "id": "5f0c9a0e-0000-4000-8000-000000000000" }),
        )
        .await;
        assert_eq!(cancelled, Ok(Value::Null), "cancelling is idempotent");
    }
}
