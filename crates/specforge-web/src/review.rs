//! Review actions on the web transport: the browser skin's whole provider-write
//! surface, in one file (`pull-request-actions`: *Pull-Request Reviews in the
//! Desktop App and the Browser Skin*, *Browser Review Actions Hold to the
//! Trusted Boundary*).
//!
//! The invoke handler consults this module **before** the general command
//! table, so `dispatch.rs` has no arm for either name below and still answers
//! `unknown command` for them if it is ever called directly.
//!
//! Two commands, the desktop's, with the same names, camelCase arguments and
//! results: `get_review_action_state`, and `act_on_pull_request`, one
//! immediate action (a comment on lines, a reply, an approval or a request
//! for changes, a conversation comment, a thread or pull-request action).
//! Each runs its `AppService` method on the blocking pool. Nothing is held
//! between requests: a review has no draft and no confirmation step.
//!
//! The boundary ([`admit`]; `pull-request-actions`: *Browser Review Actions
//! Hold to the Trusted Boundary*): both commands are answered only by a server
//! whose trust mode is the allowlist (a loopback bind, which includes Tailscale
//! Serve) and only for a request that carries an `Origin` the authority guard
//! could check. Anything else is answered 403 before a service method runs. A
//! non-loopback bind accepts any authority and is unauthenticated; handing it
//! provider writes would let anyone on that network review as the configured
//! account.
//!
//! Refusals stay structured: a [`PullRequestActionRefusal`] is answered
//! `{ "error": <text>, "refusal": <the refusal> }`, as the desktop rejects
//! with it. Every other error keeps the plain `{ "error": <text> }` envelope.

use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use openspec_app::pull_request_actions::{PullRequestAction, PullRequestActionRefusal};
use openspec_app::{AppService, PullRequestReference};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// The review-action commands, the ones the desktop app has under the same
/// names.
pub(crate) const REVIEW_COMMANDS: [&str; 2] = ["act_on_pull_request", "get_review_action_state"];

/// Whether `command` is one this module answers.
pub(crate) fn is_review_command(command: &str) -> bool {
    REVIEW_COMMANDS.contains(&command)
}

/// What the invoke handler needs to answer review actions: whether this
/// server's trust boundary permits them at all.
#[derive(Clone)]
pub(crate) struct ReviewState {
    /// Whether the authority guard runs the allowlist, which is to say the
    /// server is bound to loopback. Under the any-authority mode of an
    /// explicit network bind this is false and every review action is refused.
    allowlisted: bool,
}

impl ReviewState {
    pub(crate) fn new(allowlisted: bool) -> Self {
        Self { allowlisted }
    }
}

/// Why a review-action command was not answered with a result.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum ReviewError {
    /// The boundary refused: 403, before any service method ran.
    Forbidden(String),
    /// Malformed arguments or a read that ended unexpectedly: 422 with the
    /// plain `{ error }` envelope.
    Plain(String),
    /// An action was refused or may not have taken effect: 422 with
    /// `{ error, refusal }`, the refusal as the desktop rejects with it.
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

/// The boundary every review-action command stands behind
/// (`pull-request-actions`: *Browser Review Actions Hold to the Trusted
/// Boundary*). A refusal here is an HTTP 403, where a refusal by the service
/// is a 422 carrying the structured refusal.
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
    run(svc, command, args).await
}

/// The command table behind the boundary. Both arms run on the blocking
/// pool, as the desktop's commands do: each may resolve a credential, and an
/// action talks to a provider.
async fn run(svc: &AppService, command: &str, args: Value) -> Result<Value, ReviewError> {
    match command {
        "get_review_action_state" => {
            let a: ReferenceArg = parse(args)?;
            let svc = svc.clone();
            let state = tokio::task::spawn_blocking(move || svc.review_action_state(&a.reference))
                .await
                .map_err(|error| {
                    ReviewError::Plain(format!("the review state read ended unexpectedly: {error}"))
                })?;
            to_val(state)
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
        other => Err(ReviewError::Plain(format!("unknown command: {other}"))),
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

#[cfg(test)]
mod tests {
    use super::*;
    use http_body_util::BodyExt;
    use openspec_app::review_actions::BlockedReason;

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

    /// The retired draft and submission commands are not answered here, so
    /// they reach the command table and are unknown there. The credential
    /// setters are not review actions at all.
    #[test]
    fn the_module_answers_exactly_its_two_commands() {
        for command in REVIEW_COMMANDS {
            assert!(is_review_command(command), "{command}");
        }
        for command in [
            "submit_review",
            "create_review_draft",
            "edit_review_draft",
            "prepare_review_submission",
            "confirm_review_submission",
            "resume_review_operation",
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

    #[tokio::test]
    async fn a_refused_action_is_answered_with_its_words_and_its_structure() {
        let (status, body) = envelope(ReviewError::Action(PullRequestActionRefusal::Blocked {
            reason: BlockedReason::StaleCommits,
        }))
        .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(
            body,
            json!({
                "error": "the pull-request action was refused: blocked",
                "refusal": { "kind": "blocked", "reason": "staleCommits" }
            })
        );

        let (_, body) = envelope(ReviewError::Action(PullRequestActionRefusal::StaleAnchor)).await;
        assert_eq!(body["refusal"], json!({ "kind": "staleAnchor" }));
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

    // ---- The real service behind the commands -------------------------------

    fn service() -> (AppService, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        (AppService::bootstrap(dir.path().to_path_buf()), dir)
    }

    fn reference_json() -> Value {
        json!({ "provider": "github", "owner": "acme", "repo": "api", "number": 42 })
    }

    const ORIGIN: Option<&str> = Some("http://localhost:4317");

    /// The boundary stands before argument parsing and before the service:
    /// even a malformed request is answered 403.
    #[tokio::test]
    async fn a_refused_request_is_refused_before_anything_else() {
        let (svc, _dir) = service();
        for (review, origin) in [
            (ReviewState::new(false), Some("http://evil.example")),
            (ReviewState::new(true), None),
        ] {
            for command in REVIEW_COMMANDS {
                let refused = invoke(&svc, &review, origin, command, json!({ "bogus": true }))
                    .await
                    .expect_err("the boundary refuses");
                assert!(
                    matches!(refused, ReviewError::Forbidden(_)),
                    "{command}: {refused:?}"
                );
            }
        }
    }

    #[tokio::test]
    async fn malformed_arguments_are_a_plain_error() {
        let (svc, _dir) = service();
        let review = ReviewState::new(true);
        for command in REVIEW_COMMANDS {
            let refused = invoke(&svc, &review, ORIGIN, command, json!({ "bogus": true }))
                .await
                .expect_err("the arguments do not parse");
            let ReviewError::Plain(message) = refused else {
                panic!("{command}: expected a plain error, got {refused:?}");
            };
            assert!(message.starts_with("invalid arguments: "), "{message}");
        }
        let unknown = invoke(&svc, &review, ORIGIN, "submit_review", json!({})).await;
        assert_eq!(
            unknown,
            Err(ReviewError::Plain(
                "unknown command: submit_review".to_string()
            ))
        );
    }

    /// The state read answers a service with nothing configured: every
    /// capability unavailable, and the reason why.
    #[tokio::test]
    async fn the_state_read_answers_the_services_state() {
        let (svc, _dir) = service();
        let state = invoke(
            &svc,
            &ReviewState::new(true),
            ORIGIN,
            "get_review_action_state",
            json!({ "reference": reference_json() }),
        )
        .await
        .expect("the state is read");
        assert_eq!(state["reference"], reference_json());
        assert_eq!(state["blockedReason"], "legacyCredential");
        assert_eq!(state["capabilities"].as_array().unwrap().len(), 5);
    }

    /// Each kind of review action parses with the desktop's camelCase
    /// arguments and reaches the service, which refuses it here for want of
    /// a credential, with the structured refusal.
    #[tokio::test]
    async fn every_review_action_reaches_the_service_and_is_refused_structurally() {
        let (svc, _dir) = service();
        let review = ReviewState::new(true);
        for action in [
            json!({
                "kind": "addInlineComment", "path": "a.rs", "side": "new",
                "line": 3, "startLine": 2, "body": "Here."
            }),
            json!({ "kind": "replyToThread", "threadId": "PRRT_1", "body": "Agreed." }),
            json!({ "kind": "submitReview", "decision": "approve" }),
            json!({ "kind": "submitReview", "decision": "requestChanges", "body": "Fix it." }),
            json!({ "kind": "close" }),
        ] {
            let refused = invoke(
                &svc,
                &review,
                ORIGIN,
                "act_on_pull_request",
                json!({ "reference": reference_json(), "action": action }),
            )
            .await;
            assert_eq!(
                refused,
                Err(ReviewError::Action(PullRequestActionRefusal::Blocked {
                    reason: BlockedReason::LegacyCredential
                })),
                "{action}"
            );
        }
    }
}
