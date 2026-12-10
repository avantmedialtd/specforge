//! Immediate pull-request actions (`pull-request-actions`: *Immediate
//! Pull-Request Actions*): resolving or reopening one review thread,
//! merging, closing or reopening the pull request itself, and adding,
//! editing or deleting one conversation comment (*Conversation Comment
//! Actions*).
//!
//! Unlike a review, none of these is drafted, frozen or journalled. One
//! action is one provider request, sent at once through the same cleared
//! transports a review's steps use (`crate::review_action_io`): a fresh
//! credential resolution and the identity gate before the header is
//! written, the provider's shared deadlines, and on BitBucket the official
//! host guard. A request that ends without a readable answer is reported as
//! uncertain and never repeated by itself; the reviewer refreshes and sees
//! what the provider holds.
//!
//! This module is the protocol half and is pure: which fixed GraphQL
//! document or BitBucket path an action sends, and what one reply means.
//! The service composes it with the gate and the transports.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::bitbucket_review::{pull_request_url, CommitRead};
use crate::events::PullRequestProvider;
use crate::github_review::request;
use crate::pull_request_detail::{ConversationEntry, PullRequestReference};
use crate::review_action_io::{permission_reason, ActionFlow, ActionVerdict, CredentialRefused};
use crate::review_actions::BlockedReason;
use crate::review_actions::CommitBasis;

/// How a merge combines the pull request's commits. BitBucket names the
/// third one fast-forward; GitHub names it rebase.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MergeMethod {
    /// A merge commit.
    Merge,
    /// One squashed commit.
    Squash,
    /// The commits replayed on the base: GitHub's rebase, BitBucket's
    /// fast-forward.
    Rebase,
}

/// One immediate action, as the frontend asks for it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum PullRequestAction {
    /// Mark one review thread resolved.
    ResolveThread { thread_id: String },
    /// Reopen one resolved review thread.
    UnresolveThread { thread_id: String },
    /// Merge the pull request.
    Merge { method: MergeMethod },
    /// Close the pull request without merging: BitBucket's decline.
    Close,
    /// Reopen a closed pull request. GitHub only.
    Reopen,
    /// Post one conversation comment. On BitBucket `reply_to` names the
    /// conversation comment it answers; GitHub's conversation has no
    /// threads, so there it must be absent.
    AddComment {
        body: String,
        #[serde(default)]
        reply_to: Option<String>,
    },
    /// Replace one conversation comment's body.
    EditComment { comment_id: String, body: String },
    /// Delete one conversation comment.
    DeleteComment { comment_id: String },
}

impl PullRequestAction {
    /// The thread this action is about, when it is about one.
    pub fn thread_id(&self) -> Option<&str> {
        match self {
            Self::ResolveThread { thread_id } | Self::UnresolveThread { thread_id } => {
                Some(thread_id)
            }
            _ => None,
        }
    }

    /// The conversation comment this action is about: the one it edits,
    /// deletes or answers.
    pub fn comment_id(&self) -> Option<&str> {
        match self {
            Self::AddComment { reply_to, .. } => reply_to.as_deref(),
            Self::EditComment { comment_id, .. } | Self::DeleteComment { comment_id } => {
                Some(comment_id)
            }
            _ => None,
        }
    }
}

/// Whether an action's comment body may be sent: refused when it is empty
/// after whitespace is ignored or longer than a review body may be. An
/// action without a body passes.
pub fn check_body(action: &PullRequestAction) -> Result<(), PullRequestActionRefusal> {
    let body = match action {
        PullRequestAction::AddComment { body, .. }
        | PullRequestAction::EditComment { body, .. } => body,
        _ => return Ok(()),
    };
    if body.trim().is_empty() {
        return Err(PullRequestActionRefusal::InvalidBody {
            reason: "a comment cannot be empty".to_string(),
        });
    }
    if body.len() > crate::review_actions::MAX_BODY_BYTES {
        return Err(PullRequestActionRefusal::InvalidBody {
            reason: "a comment can be at most 30 KiB".to_string(),
        });
    }
    Ok(())
}

/// Why an immediate action did not take effect, or may not have.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum PullRequestActionRefusal {
    /// The authorisation gate refused before anything was sent.
    Blocked { reason: BlockedReason },
    /// The thread is not in the pull request as last read.
    UnknownThread,
    /// The comment is not in the pull request's conversation as last read.
    UnknownComment,
    /// The comment is not one the reader may edit or delete.
    NotPermitted,
    /// The comment's body cannot be sent; nothing was.
    InvalidBody { reason: String },
    /// The provider offers no such action; nothing was sent.
    Unsupported { reason: String },
    /// The provider refused the credential, or its permission.
    Permission { reason: String },
    /// A rate limit holds requests back; nothing was sent, or the reply
    /// asked to wait. `until_unix` is when one may be sent again, when
    /// known.
    RateLimited { until_unix: Option<u64> },
    /// The provider answered and refused, in its own words.
    Provider { message: String },
    /// No readable answer arrived: the action may or may not have taken
    /// effect.
    Uncertain,
}

/// The most characters of a provider's message a refusal carries.
pub const PROVIDER_MESSAGE_CHARS: usize = 300;

/// A provider's message as a refusal carries it: control characters
/// dropped, whitespace runs folded, at most [`PROVIDER_MESSAGE_CHARS`].
/// The frontend renders it as text, never markup.
pub fn provider_message(raw: &str) -> String {
    let folded = raw
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    folded.chars().take(PROVIDER_MESSAGE_CHARS).collect()
}

/// The body of a flow that produced an answer to read, or the refusal a
/// flow without one stands for.
fn unread_refusal(flow: ActionFlow) -> Result<Vec<u8>, PullRequestActionRefusal> {
    match flow {
        ActionFlow::Sent(ActionVerdict::Read { body }) => Ok(body),
        ActionFlow::Refused { reason } => Err(PullRequestActionRefusal::Blocked { reason }),
        ActionFlow::Deferred { until } => Err(PullRequestActionRefusal::RateLimited {
            until_unix: Some(until),
        }),
        ActionFlow::Sent(ActionVerdict::RateLimited { .. }) => {
            Err(PullRequestActionRefusal::RateLimited { until_unix: None })
        }
        ActionFlow::Sent(ActionVerdict::Permission { insufficient }) => {
            Err(PullRequestActionRefusal::Permission {
                reason: permission_reason(insufficient).to_string(),
            })
        }
        ActionFlow::Sent(ActionVerdict::Stale) => Err(PullRequestActionRefusal::Provider {
            message: "the provider could not process the request".to_string(),
        }),
        ActionFlow::Sent(ActionVerdict::Unresolved) | ActionFlow::OffHost => {
            Err(PullRequestActionRefusal::Uncertain)
        }
    }
}

// ---- GitHub ----

/// Resolves one review thread by its node id.
pub const RESOLVE_THREAD_MUTATION: &str = r#"mutation SpecForgeResolveThread($input: ResolveReviewThreadInput!) {
  resolveReviewThread(input: $input) { thread { id isResolved } }
}"#;

/// Reopens one resolved review thread by its node id.
pub const UNRESOLVE_THREAD_MUTATION: &str = r#"mutation SpecForgeUnresolveThread($input: UnresolveReviewThreadInput!) {
  unresolveReviewThread(input: $input) { thread { id isResolved } }
}"#;

/// Merges the pull request, only while its head is the commit the reviewer
/// saw.
pub const MERGE_MUTATION: &str = r#"mutation SpecForgeMerge($input: MergePullRequestInput!) {
  mergePullRequest(input: $input) { pullRequest { id state } }
}"#;

/// Closes the pull request without merging.
pub const CLOSE_MUTATION: &str = r#"mutation SpecForgeClose($input: ClosePullRequestInput!) {
  closePullRequest(input: $input) { pullRequest { id state } }
}"#;

/// Reopens a closed pull request.
pub const REOPEN_MUTATION: &str = r#"mutation SpecForgeReopen($input: ReopenPullRequestInput!) {
  reopenPullRequest(input: $input) { pullRequest { id state } }
}"#;

/// Posts one comment on the pull request's conversation.
pub const ADD_COMMENT_MUTATION: &str = r#"mutation SpecForgeAddComment($input: AddCommentInput!) {
  addComment(input: $input) { commentEdge { node { id } } }
}"#;

/// Replaces one conversation comment's body.
pub const UPDATE_COMMENT_MUTATION: &str = r#"mutation SpecForgeUpdateComment($input: UpdateIssueCommentInput!) {
  updateIssueComment(input: $input) { issueComment { id } }
}"#;

/// Replaces one submitted review's summary.
pub const UPDATE_REVIEW_MUTATION: &str = r#"mutation SpecForgeUpdateReview($input: UpdatePullRequestReviewInput!) {
  updatePullRequestReview(input: $input) { pullRequestReview { id } }
}"#;

/// Deletes one conversation comment.
pub const DELETE_COMMENT_MUTATION: &str = r#"mutation SpecForgeDeleteComment($input: DeleteIssueCommentInput!) {
  deleteIssueComment(input: $input) { clientMutationId }
}"#;

/// What a conversation entry an action names is on GitHub, as the cached
/// detail says: a comment, or a submitted review's summary. It decides which
/// edit document applies, never the caller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConversationTarget {
    Comment,
    ReviewSummary,
}

/// One GitHub action's wire body and the `data` field its answer sits
/// under. `pull_request_node` is the snapshot's trusted node id, `head` the
/// cached detail's head commit and `target` what a comment action's entry
/// is; a thread action needs none of them.
pub fn github_request(
    action: &PullRequestAction,
    pull_request_node: Option<&str>,
    head: &str,
    target: ConversationTarget,
) -> Result<(String, &'static str), PullRequestActionRefusal> {
    let node = || {
        pull_request_node.ok_or(PullRequestActionRefusal::Blocked {
            reason: BlockedReason::NotListed,
        })
    };
    Ok(match action {
        PullRequestAction::ResolveThread { thread_id } => (
            request(
                RESOLVE_THREAD_MUTATION,
                json!({ "input": { "threadId": thread_id } }),
            ),
            "resolveReviewThread",
        ),
        PullRequestAction::UnresolveThread { thread_id } => (
            request(
                UNRESOLVE_THREAD_MUTATION,
                json!({ "input": { "threadId": thread_id } }),
            ),
            "unresolveReviewThread",
        ),
        PullRequestAction::Merge { method } => (
            request(
                MERGE_MUTATION,
                json!({ "input": {
                    "pullRequestId": node()?,
                    "mergeMethod": match method {
                        MergeMethod::Merge => "MERGE",
                        MergeMethod::Squash => "SQUASH",
                        MergeMethod::Rebase => "REBASE",
                    },
                    "expectedHeadOid": head,
                } }),
            ),
            "mergePullRequest",
        ),
        PullRequestAction::Close => (
            request(
                CLOSE_MUTATION,
                json!({ "input": { "pullRequestId": node()? } }),
            ),
            "closePullRequest",
        ),
        PullRequestAction::Reopen => (
            request(
                REOPEN_MUTATION,
                json!({ "input": { "pullRequestId": node()? } }),
            ),
            "reopenPullRequest",
        ),
        PullRequestAction::AddComment {
            reply_to: Some(_), ..
        } => return Err(github_threadless()),
        PullRequestAction::AddComment {
            body,
            reply_to: None,
        } => (
            request(
                ADD_COMMENT_MUTATION,
                json!({ "input": { "subjectId": node()?, "body": body } }),
            ),
            "addComment",
        ),
        PullRequestAction::EditComment { comment_id, body } => match target {
            ConversationTarget::Comment => (
                request(
                    UPDATE_COMMENT_MUTATION,
                    json!({ "input": { "id": comment_id, "body": body } }),
                ),
                "updateIssueComment",
            ),
            ConversationTarget::ReviewSummary => (
                request(
                    UPDATE_REVIEW_MUTATION,
                    json!({ "input": { "pullRequestReviewId": comment_id, "body": body } }),
                ),
                "updatePullRequestReview",
            ),
        },
        PullRequestAction::DeleteComment { comment_id } => match target {
            ConversationTarget::Comment => (
                request(
                    DELETE_COMMENT_MUTATION,
                    json!({ "input": { "id": comment_id } }),
                ),
                "deleteIssueComment",
            ),
            ConversationTarget::ReviewSummary => {
                return Err(PullRequestActionRefusal::NotPermitted)
            }
        },
    })
}

/// What GitHub refuses before anything is authorised: a threaded reply,
/// which its conversation does not have.
pub fn github_precheck(action: &PullRequestAction) -> Result<(), PullRequestActionRefusal> {
    match action {
        PullRequestAction::AddComment {
            reply_to: Some(_), ..
        } => Err(github_threadless()),
        _ => Ok(()),
    }
}

/// Whether `action` may change `entry`, the cached conversation entry it
/// names. A reply only answers it. An edit or a delete follows GitHub's own
/// flags there; on BitBucket, which states none, the comment must be the
/// actor's own and not deleted.
pub fn may_change(
    action: &PullRequestAction,
    entry: &ConversationEntry,
    provider: PullRequestProvider,
    actor: &str,
) -> bool {
    let comment = &entry.comment;
    let own = || !comment.deleted && comment.author_ids.iter().any(|id| id == actor);
    match (action, provider) {
        (PullRequestAction::EditComment { .. }, PullRequestProvider::Github) => {
            comment.viewer_can_edit
        }
        (PullRequestAction::DeleteComment { .. }, PullRequestProvider::Github) => {
            comment.viewer_can_delete
        }
        (
            PullRequestAction::EditComment { .. } | PullRequestAction::DeleteComment { .. },
            PullRequestProvider::Bitbucket,
        ) => own(),
        _ => true,
    }
}

/// The refusal of a threaded reply on GitHub, whose conversation has none.
fn github_threadless() -> PullRequestActionRefusal {
    PullRequestActionRefusal::Unsupported {
        reason: "GitHub's conversation has no threaded replies".to_string(),
    }
}

/// What one GitHub reply to an action means. A reply whose `errors` name a
/// rate limit or a permission refusal is that; any other error is the
/// provider's refusal in its first error's words; a reply whose `data`
/// holds the action's `field` as an object took effect; anything else is
/// uncertain.
pub fn read_github(flow: ActionFlow, field: &str) -> Result<(), PullRequestActionRefusal> {
    let body = unread_refusal(flow)?;
    let Ok(value) = serde_json::from_slice::<Value>(&body) else {
        return Err(PullRequestActionRefusal::Uncertain);
    };
    if let Some(errors) = value.get("errors").and_then(Value::as_array) {
        if let Some(first) = errors.first() {
            let kind = first
                .get("type")
                .or_else(|| first.pointer("/extensions/code"))
                .and_then(Value::as_str)
                .unwrap_or("");
            return Err(match kind {
                "RATE_LIMITED" => PullRequestActionRefusal::RateLimited { until_unix: None },
                "UNAUTHENTICATED" | "UNAUTHORIZED" => PullRequestActionRefusal::Permission {
                    reason: permission_reason(CredentialRefused::CredentialRefused).to_string(),
                },
                "FORBIDDEN" | "INSUFFICIENT_SCOPES" | "INSUFFICIENT_SCOPE" => {
                    PullRequestActionRefusal::Permission {
                        reason: permission_reason(CredentialRefused::NotPermitted).to_string(),
                    }
                }
                _ => PullRequestActionRefusal::Provider {
                    message: provider_message(
                        first
                            .get("message")
                            .and_then(Value::as_str)
                            .unwrap_or("GitHub refused the request"),
                    ),
                },
            });
        }
    }
    match value.pointer(&format!("/data/{field}")) {
        Some(Value::Object(_)) => Ok(()),
        _ => Err(PullRequestActionRefusal::Uncertain),
    }
}

// ---- BitBucket ----

/// The HTTP method one BitBucket action sends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BitbucketMethod {
    Post,
    Put,
    Delete,
}

/// One BitBucket action's method, URL beneath the pull request's own
/// resource, and JSON body for a POST. A thread's id is its root comment's
/// number; anything else is refused before a URL is built.
pub fn bitbucket_request(
    action: &PullRequestAction,
    reference: &PullRequestReference,
) -> Result<(BitbucketMethod, String, String), PullRequestActionRefusal> {
    let base = pull_request_url(reference);
    let thread_url = |thread_id: &str| {
        if thread_id.is_empty() || !thread_id.bytes().all(|b| b.is_ascii_digit()) {
            return Err(PullRequestActionRefusal::UnknownThread);
        }
        Ok(format!("{base}/comments/{thread_id}/resolve"))
    };
    // A conversation comment is named by its number, as a thread is.
    let comment_number = |comment_id: &str| {
        if comment_id.is_empty() || !comment_id.bytes().all(|b| b.is_ascii_digit()) {
            return Err(PullRequestActionRefusal::UnknownComment);
        }
        comment_id
            .parse::<u64>()
            .map_err(|_| PullRequestActionRefusal::UnknownComment)
    };
    Ok(match action {
        PullRequestAction::ResolveThread { thread_id } => (
            BitbucketMethod::Post,
            thread_url(thread_id)?,
            "{}".to_string(),
        ),
        PullRequestAction::UnresolveThread { thread_id } => (
            BitbucketMethod::Delete,
            thread_url(thread_id)?,
            String::new(),
        ),
        PullRequestAction::Merge { method } => (
            BitbucketMethod::Post,
            format!("{base}/merge"),
            json!({ "merge_strategy": match method {
                MergeMethod::Merge => "merge_commit",
                MergeMethod::Squash => "squash",
                MergeMethod::Rebase => "fast_forward",
            } })
            .to_string(),
        ),
        PullRequestAction::Close => (
            BitbucketMethod::Post,
            format!("{base}/decline"),
            "{}".to_string(),
        ),
        PullRequestAction::Reopen => {
            return Err(PullRequestActionRefusal::Unsupported {
                reason: "BitBucket cannot reopen a declined pull request".to_string(),
            })
        }
        PullRequestAction::AddComment { body, reply_to } => {
            let mut json = json!({ "content": { "raw": body } });
            if let Some(parent) = reply_to {
                json["parent"] = json!({ "id": comment_number(parent)? });
            }
            (
                BitbucketMethod::Post,
                format!("{base}/comments"),
                json.to_string(),
            )
        }
        PullRequestAction::EditComment { comment_id, body } => (
            BitbucketMethod::Put,
            format!("{base}/comments/{}", comment_number(comment_id)?),
            json!({ "content": { "raw": body } }).to_string(),
        ),
        PullRequestAction::DeleteComment { comment_id } => (
            BitbucketMethod::Delete,
            format!("{base}/comments/{}", comment_number(comment_id)?),
            String::new(),
        ),
    })
}

/// Whether a BitBucket merge may go ahead, from one read of the pull
/// request's live commits made just before it. BitBucket's merge takes no
/// expected head, so this read is what pins it to the commits last read: a
/// push in between refuses as stale commits, and a read that proves nothing
/// refuses too. Nothing is merged on any refusal.
pub fn bitbucket_merge_guard(
    read: &CommitRead,
    basis: Option<&CommitBasis>,
) -> Result<(), PullRequestActionRefusal> {
    let Some(basis) = basis else {
        return Err(PullRequestActionRefusal::Blocked {
            reason: BlockedReason::DetailRequired,
        });
    };
    match read {
        CommitRead::Read { .. } if read.matches(basis) => Ok(()),
        CommitRead::Read { .. } => Err(PullRequestActionRefusal::Blocked {
            reason: BlockedReason::StaleCommits,
        }),
        CommitRead::RateLimited { .. } => {
            Err(PullRequestActionRefusal::RateLimited { until_unix: None })
        }
        CommitRead::Permission(refused) => Err(PullRequestActionRefusal::Permission {
            reason: permission_reason(*refused).to_string(),
        }),
        CommitRead::Refused(reason) => Err(PullRequestActionRefusal::Blocked { reason: *reason }),
        CommitRead::Unresolved => Err(PullRequestActionRefusal::Provider {
            message: "the pull request's current commits could not be read, so nothing was merged"
                .to_string(),
        }),
    }
}

/// What one BitBucket reply to an action means: any whole 2xx took effect.
/// A refusal BitBucket words in a 4xx body is not read, so it is reported
/// as uncertain with the pull request's page as the place to look.
pub fn read_bitbucket(flow: ActionFlow) -> Result<(), PullRequestActionRefusal> {
    unread_refusal(flow).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::events::PullRequestProvider;

    fn reference() -> PullRequestReference {
        PullRequestReference {
            provider: PullRequestProvider::Bitbucket,
            owner: "acme".to_string(),
            repo: "api".to_string(),
            number: 7,
        }
    }

    fn read(body: Value) -> ActionFlow {
        ActionFlow::Sent(ActionVerdict::Read {
            body: body.to_string().into_bytes(),
        })
    }

    fn wire(body: &str) -> Value {
        serde_json::from_str(body).unwrap()
    }

    #[test]
    fn a_thread_action_names_the_thread_and_its_document() {
        let (body, field) = github_request(
            &PullRequestAction::ResolveThread {
                thread_id: "PRRT_1".to_string(),
            },
            None,
            "",
            ConversationTarget::Comment,
        )
        .unwrap();
        let body = wire(&body);
        assert_eq!(field, "resolveReviewThread");
        assert_eq!(body["query"], RESOLVE_THREAD_MUTATION);
        assert_eq!(body["variables"]["input"]["threadId"], "PRRT_1");

        let (body, field) = github_request(
            &PullRequestAction::UnresolveThread {
                thread_id: "PRRT_2".to_string(),
            },
            None,
            "",
            ConversationTarget::Comment,
        )
        .unwrap();
        let body = wire(&body);
        assert_eq!(field, "unresolveReviewThread");
        assert_eq!(body["query"], UNRESOLVE_THREAD_MUTATION);
        assert_eq!(body["variables"]["input"]["threadId"], "PRRT_2");
    }

    #[test]
    fn a_merge_is_pinned_to_the_head_the_reviewer_saw() {
        for (method, wire_method) in [
            (MergeMethod::Merge, "MERGE"),
            (MergeMethod::Squash, "SQUASH"),
            (MergeMethod::Rebase, "REBASE"),
        ] {
            let (body, field) = github_request(
                &PullRequestAction::Merge { method },
                Some("PR_9"),
                "abc123",
                ConversationTarget::Comment,
            )
            .unwrap();
            let body = wire(&body);
            assert_eq!(field, "mergePullRequest");
            assert_eq!(body["query"], MERGE_MUTATION);
            let input = &body["variables"]["input"];
            assert_eq!(input["pullRequestId"], "PR_9");
            assert_eq!(input["mergeMethod"], wire_method);
            assert_eq!(input["expectedHeadOid"], "abc123");
        }
    }

    #[test]
    fn close_and_reopen_name_the_pull_request() {
        for (action, document, field) in [
            (PullRequestAction::Close, CLOSE_MUTATION, "closePullRequest"),
            (
                PullRequestAction::Reopen,
                REOPEN_MUTATION,
                "reopenPullRequest",
            ),
        ] {
            let (body, its_field) =
                github_request(&action, Some("PR_9"), "h", ConversationTarget::Comment).unwrap();
            let body = wire(&body);
            assert_eq!(its_field, field);
            assert_eq!(body["query"], document);
            assert_eq!(body["variables"]["input"]["pullRequestId"], "PR_9");
        }
    }

    #[test]
    fn a_pull_request_action_without_a_trusted_node_sends_nothing() {
        for action in [
            PullRequestAction::Merge {
                method: MergeMethod::Merge,
            },
            PullRequestAction::Close,
            PullRequestAction::Reopen,
        ] {
            assert_eq!(
                github_request(&action, None, "h", ConversationTarget::Comment),
                Err(PullRequestActionRefusal::Blocked {
                    reason: BlockedReason::NotListed
                })
            );
        }
    }

    #[test]
    fn a_github_answer_under_the_field_took_effect() {
        let flow = read(
            json!({ "data": { "resolveReviewThread": { "thread": { "id": "T", "isResolved": true } } } }),
        );
        assert_eq!(read_github(flow, "resolveReviewThread"), Ok(()));
    }

    #[test]
    fn a_github_answer_without_the_field_is_uncertain() {
        for body in [
            json!({ "data": { "resolveReviewThread": null } }),
            json!({ "data": { "other": {} } }),
            json!({}),
        ] {
            assert_eq!(
                read_github(read(body), "resolveReviewThread"),
                Err(PullRequestActionRefusal::Uncertain)
            );
        }
        let garbled = ActionFlow::Sent(ActionVerdict::Read {
            body: b"not json".to_vec(),
        });
        assert_eq!(
            read_github(garbled, "x"),
            Err(PullRequestActionRefusal::Uncertain)
        );
    }

    #[test]
    fn a_github_error_is_refused_in_its_own_words_or_by_its_kind() {
        let refused = read(json!({ "errors": [{ "type": "UNPROCESSABLE",
            "message": "Pull request is not mergeable\n\u{7}" }] }));
        assert_eq!(
            read_github(refused, "mergePullRequest"),
            Err(PullRequestActionRefusal::Provider {
                message: "Pull request is not mergeable".to_string()
            })
        );
        let limited = read(json!({ "errors": [{ "type": "RATE_LIMITED", "message": "x" }] }));
        assert_eq!(
            read_github(limited, "f"),
            Err(PullRequestActionRefusal::RateLimited { until_unix: None })
        );
        let forbidden = read(json!({ "errors": [{ "type": "FORBIDDEN", "message": "x" }] }));
        assert_eq!(
            read_github(forbidden, "f"),
            Err(PullRequestActionRefusal::Permission {
                reason: permission_reason(CredentialRefused::NotPermitted).to_string()
            })
        );
        let scopes =
            read(json!({ "errors": [{ "extensions": { "code": "INSUFFICIENT_SCOPES" } }] }));
        assert_eq!(
            read_github(scopes, "f"),
            Err(PullRequestActionRefusal::Permission {
                reason: permission_reason(CredentialRefused::NotPermitted).to_string()
            })
        );
        let unauthenticated = read(json!({ "errors": [{ "type": "UNAUTHENTICATED" }] }));
        assert_eq!(
            read_github(unauthenticated, "f"),
            Err(PullRequestActionRefusal::Permission {
                reason: permission_reason(CredentialRefused::CredentialRefused).to_string()
            })
        );
        let wordless = read(json!({ "errors": [{ "type": "NOT_FOUND" }] }));
        assert_eq!(
            read_github(wordless, "f"),
            Err(PullRequestActionRefusal::Provider {
                message: "GitHub refused the request".to_string()
            })
        );
    }

    #[test]
    fn an_empty_error_list_reads_the_data() {
        let flow =
            read(json!({ "errors": [], "data": { "closePullRequest": { "pullRequest": {} } } }));
        assert_eq!(read_github(flow, "closePullRequest"), Ok(()));
    }

    #[test]
    fn flows_without_an_answer_map_to_their_refusals() {
        assert_eq!(
            read_bitbucket(ActionFlow::Refused {
                reason: BlockedReason::CredentialChanged
            }),
            Err(PullRequestActionRefusal::Blocked {
                reason: BlockedReason::CredentialChanged
            })
        );
        assert_eq!(
            read_bitbucket(ActionFlow::Deferred { until: 42 }),
            Err(PullRequestActionRefusal::RateLimited {
                until_unix: Some(42)
            })
        );
        assert_eq!(
            read_bitbucket(ActionFlow::Sent(ActionVerdict::RateLimited {
                delay_secs: Some(3),
                secondary: false
            })),
            Err(PullRequestActionRefusal::RateLimited { until_unix: None })
        );
        assert_eq!(
            read_bitbucket(ActionFlow::Sent(ActionVerdict::Permission {
                insufficient: CredentialRefused::CredentialRefused
            })),
            Err(PullRequestActionRefusal::Permission {
                reason: permission_reason(CredentialRefused::CredentialRefused).to_string()
            })
        );
        assert!(matches!(
            read_bitbucket(ActionFlow::Sent(ActionVerdict::Stale)),
            Err(PullRequestActionRefusal::Provider { .. })
        ));
        assert_eq!(
            read_bitbucket(ActionFlow::Sent(ActionVerdict::Unresolved)),
            Err(PullRequestActionRefusal::Uncertain)
        );
        assert_eq!(
            read_bitbucket(ActionFlow::OffHost),
            Err(PullRequestActionRefusal::Uncertain)
        );
        assert_eq!(
            read_bitbucket(ActionFlow::Sent(ActionVerdict::Read { body: Vec::new() })),
            Ok(())
        );
    }

    #[test]
    fn bitbucket_actions_send_their_own_paths() {
        let base = "https://api.bitbucket.org/2.0/repositories/acme/api/pullrequests/7";
        let resolve = PullRequestAction::ResolveThread {
            thread_id: "123".to_string(),
        };
        assert_eq!(
            bitbucket_request(&resolve, &reference()).unwrap(),
            (
                BitbucketMethod::Post,
                format!("{base}/comments/123/resolve"),
                "{}".to_string()
            )
        );
        let reopen_thread = PullRequestAction::UnresolveThread {
            thread_id: "123".to_string(),
        };
        assert_eq!(
            bitbucket_request(&reopen_thread, &reference()).unwrap(),
            (
                BitbucketMethod::Delete,
                format!("{base}/comments/123/resolve"),
                String::new()
            )
        );
        for (method, strategy) in [
            (MergeMethod::Merge, "merge_commit"),
            (MergeMethod::Squash, "squash"),
            (MergeMethod::Rebase, "fast_forward"),
        ] {
            let (verb, url, body) =
                bitbucket_request(&PullRequestAction::Merge { method }, &reference()).unwrap();
            assert_eq!(verb, BitbucketMethod::Post);
            assert_eq!(url, format!("{base}/merge"));
            assert_eq!(wire(&body)["merge_strategy"], strategy);
        }
        assert_eq!(
            bitbucket_request(&PullRequestAction::Close, &reference()).unwrap(),
            (
                BitbucketMethod::Post,
                format!("{base}/decline"),
                "{}".to_string()
            )
        );
    }

    #[test]
    fn a_bitbucket_thread_id_must_be_a_comment_number() {
        for id in ["", "12a", "../1", "1/2", "PRRT_1"] {
            assert_eq!(
                bitbucket_request(
                    &PullRequestAction::ResolveThread {
                        thread_id: id.to_string()
                    },
                    &reference()
                ),
                Err(PullRequestActionRefusal::UnknownThread),
                "{id}"
            );
        }
    }

    #[test]
    fn bitbucket_cannot_reopen_a_pull_request() {
        assert!(matches!(
            bitbucket_request(&PullRequestAction::Reopen, &reference()),
            Err(PullRequestActionRefusal::Unsupported { .. })
        ));
    }

    #[test]
    fn a_bitbucket_merge_goes_ahead_only_on_the_commits_last_read() {
        let basis = CommitBasis {
            head: "h1".to_string(),
            base: "b1".to_string(),
        };
        let read = |head: &str, base: &str| CommitRead::Read {
            head: head.to_string(),
            base: base.to_string(),
        };
        assert_eq!(
            bitbucket_merge_guard(&read("h1", "b1"), Some(&basis)),
            Ok(())
        );
        for moved in [read("h2", "b1"), read("h1", "b2")] {
            assert_eq!(
                bitbucket_merge_guard(&moved, Some(&basis)),
                Err(PullRequestActionRefusal::Blocked {
                    reason: BlockedReason::StaleCommits
                })
            );
        }
        assert_eq!(
            bitbucket_merge_guard(&read("h1", "b1"), None),
            Err(PullRequestActionRefusal::Blocked {
                reason: BlockedReason::DetailRequired
            })
        );
        assert_eq!(
            bitbucket_merge_guard(
                &CommitRead::RateLimited {
                    delay_secs: None,
                    secondary: false
                },
                Some(&basis)
            ),
            Err(PullRequestActionRefusal::RateLimited { until_unix: None })
        );
        assert_eq!(
            bitbucket_merge_guard(
                &CommitRead::Permission(CredentialRefused::NotPermitted),
                Some(&basis)
            ),
            Err(PullRequestActionRefusal::Permission {
                reason: permission_reason(CredentialRefused::NotPermitted).to_string()
            })
        );
        assert_eq!(
            bitbucket_merge_guard(
                &CommitRead::Refused(BlockedReason::CredentialChanged),
                Some(&basis)
            ),
            Err(PullRequestActionRefusal::Blocked {
                reason: BlockedReason::CredentialChanged
            })
        );
        assert!(matches!(
            bitbucket_merge_guard(&CommitRead::Unresolved, Some(&basis)),
            Err(PullRequestActionRefusal::Provider { .. })
        ));
    }

    #[test]
    fn a_provider_message_is_folded_and_bounded() {
        assert_eq!(provider_message("  a\tb\n\nc\u{0}d  "), "a b c d");
        let long = "x".repeat(PROVIDER_MESSAGE_CHARS + 50);
        assert_eq!(
            provider_message(&long).chars().count(),
            PROVIDER_MESSAGE_CHARS
        );
    }

    #[test]
    fn only_thread_actions_name_a_thread() {
        assert_eq!(
            PullRequestAction::ResolveThread {
                thread_id: "a".to_string()
            }
            .thread_id(),
            Some("a")
        );
        assert_eq!(
            PullRequestAction::UnresolveThread {
                thread_id: "b".to_string()
            }
            .thread_id(),
            Some("b")
        );
        assert_eq!(PullRequestAction::Close.thread_id(), None);
        assert_eq!(PullRequestAction::Reopen.thread_id(), None);
        assert_eq!(
            PullRequestAction::Merge {
                method: MergeMethod::Squash
            }
            .thread_id(),
            None
        );
    }

    #[test]
    fn the_wire_spells_camel_case() {
        let action: PullRequestAction =
            serde_json::from_value(json!({ "kind": "resolveThread", "threadId": "T" })).unwrap();
        assert_eq!(
            action,
            PullRequestAction::ResolveThread {
                thread_id: "T".to_string()
            }
        );
        let merge: PullRequestAction =
            serde_json::from_value(json!({ "kind": "merge", "method": "squash" })).unwrap();
        assert_eq!(
            merge,
            PullRequestAction::Merge {
                method: MergeMethod::Squash
            }
        );
        let refusal = serde_json::to_value(PullRequestActionRefusal::RateLimited {
            until_unix: Some(1),
        })
        .unwrap();
        assert_eq!(refusal, json!({ "kind": "rateLimited", "untilUnix": 1 }));
    }

    // ---- conversation comments (*Conversation Comment Actions*) ----

    fn add(body: &str, reply_to: Option<&str>) -> PullRequestAction {
        PullRequestAction::AddComment {
            body: body.to_string(),
            reply_to: reply_to.map(str::to_string),
        }
    }

    fn edit(id: &str, body: &str) -> PullRequestAction {
        PullRequestAction::EditComment {
            comment_id: id.to_string(),
            body: body.to_string(),
        }
    }

    fn delete(id: &str) -> PullRequestAction {
        PullRequestAction::DeleteComment {
            comment_id: id.to_string(),
        }
    }

    #[test]
    fn comment_actions_cross_the_wire_in_camel_case() {
        let added: PullRequestAction =
            serde_json::from_value(json!({ "kind": "addComment", "body": "Hi" })).unwrap();
        assert_eq!(added, add("Hi", None));
        let reply: PullRequestAction =
            serde_json::from_value(json!({ "kind": "addComment", "body": "Hi", "replyTo": "41" }))
                .unwrap();
        assert_eq!(reply, add("Hi", Some("41")));
        let edited: PullRequestAction = serde_json::from_value(
            json!({ "kind": "editComment", "commentId": "IC_1", "body": "B" }),
        )
        .unwrap();
        assert_eq!(edited, edit("IC_1", "B"));
        let deleted: PullRequestAction =
            serde_json::from_value(json!({ "kind": "deleteComment", "commentId": "IC_1" }))
                .unwrap();
        assert_eq!(deleted, delete("IC_1"));
        for (refusal, wire) in [
            (
                PullRequestActionRefusal::UnknownComment,
                json!({ "kind": "unknownComment" }),
            ),
            (
                PullRequestActionRefusal::NotPermitted,
                json!({ "kind": "notPermitted" }),
            ),
            (
                PullRequestActionRefusal::InvalidBody {
                    reason: "r".to_string(),
                },
                json!({ "kind": "invalidBody", "reason": "r" }),
            ),
        ] {
            assert_eq!(serde_json::to_value(refusal).unwrap(), wire);
        }
    }

    #[test]
    fn a_comment_action_names_its_comment() {
        assert_eq!(add("b", None).comment_id(), None);
        assert_eq!(add("b", Some("41")).comment_id(), Some("41"));
        assert_eq!(edit("IC_1", "b").comment_id(), Some("IC_1"));
        assert_eq!(delete("IC_2").comment_id(), Some("IC_2"));
        assert_eq!(PullRequestAction::Close.comment_id(), None);
        assert_eq!(
            PullRequestAction::ResolveThread {
                thread_id: "T".to_string()
            }
            .comment_id(),
            None
        );
        assert_eq!(add("b", Some("41")).thread_id(), None);
    }

    #[test]
    fn a_body_must_hold_something_and_fit() {
        let limit = crate::review_actions::MAX_BODY_BYTES;
        let empty = Err(PullRequestActionRefusal::InvalidBody {
            reason: "a comment cannot be empty".to_string(),
        });
        let large = Err(PullRequestActionRefusal::InvalidBody {
            reason: "a comment can be at most 30 KiB".to_string(),
        });
        assert_eq!(check_body(&add(" \n\t", None)), empty);
        assert_eq!(check_body(&edit("1", "")), empty);
        assert_eq!(check_body(&add(&"a".repeat(limit), None)), Ok(()));
        assert_eq!(check_body(&add(&"a".repeat(limit + 1), None)), large);
        assert_eq!(check_body(&edit("1", &"a".repeat(limit + 1))), large);
        // Bytes, not characters: 'é' is two.
        assert_eq!(check_body(&add(&"é".repeat(limit / 2 + 1), None)), large);
        assert_eq!(check_body(&delete("1")), Ok(()));
        assert_eq!(check_body(&PullRequestAction::Close), Ok(()));
    }

    #[test]
    fn github_comment_documents_name_their_target() {
        let (body, field) = github_request(
            &add("Hi", None),
            Some("PR_9"),
            "",
            ConversationTarget::Comment,
        )
        .unwrap();
        assert_eq!(field, "addComment");
        let body = wire(&body);
        assert_eq!(body["query"], ADD_COMMENT_MUTATION);
        assert_eq!(
            body["variables"]["input"],
            json!({ "subjectId": "PR_9", "body": "Hi" })
        );

        let (body, field) =
            github_request(&edit("IC_1", "B"), None, "", ConversationTarget::Comment).unwrap();
        assert_eq!(field, "updateIssueComment");
        let body = wire(&body);
        assert_eq!(body["query"], UPDATE_COMMENT_MUTATION);
        assert_eq!(
            body["variables"]["input"],
            json!({ "id": "IC_1", "body": "B" })
        );

        let (body, field) = github_request(
            &edit("PRR_1", "B"),
            None,
            "",
            ConversationTarget::ReviewSummary,
        )
        .unwrap();
        assert_eq!(field, "updatePullRequestReview");
        let body = wire(&body);
        assert_eq!(body["query"], UPDATE_REVIEW_MUTATION);
        assert_eq!(
            body["variables"]["input"],
            json!({ "pullRequestReviewId": "PRR_1", "body": "B" })
        );

        let (body, field) =
            github_request(&delete("IC_1"), None, "", ConversationTarget::Comment).unwrap();
        assert_eq!(field, "deleteIssueComment");
        let body = wire(&body);
        assert_eq!(body["query"], DELETE_COMMENT_MUTATION);
        assert_eq!(body["variables"]["input"], json!({ "id": "IC_1" }));
    }

    #[test]
    fn github_refuses_a_reply_a_summary_delete_and_an_unlisted_add() {
        let threadless = Err(PullRequestActionRefusal::Unsupported {
            reason: "GitHub's conversation has no threaded replies".to_string(),
        });
        assert_eq!(
            github_precheck(&add("Hi", Some("IC_1"))),
            threadless.clone().map(|_: ()| ())
        );
        assert_eq!(github_precheck(&add("Hi", None)), Ok(()));
        assert_eq!(github_precheck(&PullRequestAction::Close), Ok(()));
        assert_eq!(
            github_request(
                &add("Hi", Some("IC_1")),
                Some("PR_9"),
                "",
                ConversationTarget::Comment
            )
            .map(|_| ()),
            threadless
        );
        assert_eq!(
            github_request(
                &delete("PRR_1"),
                None,
                "",
                ConversationTarget::ReviewSummary
            ),
            Err(PullRequestActionRefusal::NotPermitted)
        );
        assert_eq!(
            github_request(&add("Hi", None), None, "", ConversationTarget::Comment),
            Err(PullRequestActionRefusal::Blocked {
                reason: BlockedReason::NotListed
            })
        );
    }

    #[test]
    fn a_deleted_github_comment_reads_as_done() {
        let flow = read(json!({ "data": { "deleteIssueComment": { "clientMutationId": null } } }));
        assert_eq!(read_github(flow, "deleteIssueComment"), Ok(()));
    }

    #[test]
    fn bitbucket_comment_requests_sit_beneath_the_pull_request() {
        let base = pull_request_url(&reference());
        let (method, url, body) = bitbucket_request(&add("Hi", None), &reference()).unwrap();
        assert_eq!(
            (method, url),
            (BitbucketMethod::Post, format!("{base}/comments"))
        );
        assert_eq!(wire(&body), json!({ "content": { "raw": "Hi" } }));

        let (method, url, body) = bitbucket_request(&add("Hi", Some("41")), &reference()).unwrap();
        assert_eq!(
            (method, url),
            (BitbucketMethod::Post, format!("{base}/comments"))
        );
        assert_eq!(
            wire(&body),
            json!({ "content": { "raw": "Hi" }, "parent": { "id": 41 } })
        );

        let (method, url, body) = bitbucket_request(&edit("41", "B"), &reference()).unwrap();
        assert_eq!(
            (method, url),
            (BitbucketMethod::Put, format!("{base}/comments/41"))
        );
        assert_eq!(wire(&body), json!({ "content": { "raw": "B" } }));

        assert_eq!(
            bitbucket_request(&delete("41"), &reference()).unwrap(),
            (
                BitbucketMethod::Delete,
                format!("{base}/comments/41"),
                String::new()
            )
        );
    }

    #[test]
    fn a_bitbucket_comment_is_named_by_its_number() {
        // `+41` parses as a u64: only the digit check refuses it.
        for id in ["", "4a", "../41", "-1", "+41", "99999999999999999999999"] {
            for action in [add("Hi", Some(id)), edit(id, "B"), delete(id)] {
                assert_eq!(
                    bitbucket_request(&action, &reference()),
                    Err(PullRequestActionRefusal::UnknownComment),
                    "{action:?}"
                );
            }
        }
    }

    fn conversation_entry(
        review: bool,
        can_edit: bool,
        can_delete: bool,
        deleted: bool,
        author_ids: &[&str],
    ) -> ConversationEntry {
        ConversationEntry {
            review: review.then_some(crate::pull_request_detail::ReviewState::Commented),
            comment: crate::pull_request_detail::PullRequestComment {
                id: "1".to_string(),
                author: None,
                body: "b".to_string(),
                posted_at_unix: 0,
                url: None,
                minimized_reason: None,
                deleted,
                viewer_can_edit: can_edit,
                viewer_can_delete: can_delete,
                author_ids: author_ids.iter().map(|id| id.to_string()).collect(),
            },
            resolved: None,
        }
    }

    #[test]
    fn github_changes_follow_its_own_flags() {
        let github = PullRequestProvider::Github;
        let edit_only = conversation_entry(false, true, false, false, &["me"]);
        assert!(may_change(&edit("1", "b"), &edit_only, github, "me"));
        assert!(!may_change(&delete("1"), &edit_only, github, "me"));
        let delete_only = conversation_entry(false, false, true, false, &[]);
        assert!(!may_change(&edit("1", "b"), &delete_only, github, "me"));
        assert!(may_change(&delete("1"), &delete_only, github, "me"));
        // Answering needs no permission over the comment answered.
        let neither = conversation_entry(false, false, false, false, &[]);
        assert!(may_change(&add("b", Some("1")), &neither, github, "me"));
    }

    #[test]
    fn bitbucket_changes_only_the_actors_live_comments() {
        let bitbucket = PullRequestProvider::Bitbucket;
        // BitBucket's flags are a display stamp; authorship decides.
        let own = conversation_entry(false, false, false, false, &["{other}", "me"]);
        assert!(may_change(&edit("1", "b"), &own, bitbucket, "me"));
        assert!(may_change(&delete("1"), &own, bitbucket, "me"));
        let other = conversation_entry(false, true, true, false, &["{other}"]);
        assert!(!may_change(&edit("1", "b"), &other, bitbucket, "me"));
        assert!(!may_change(&delete("1"), &other, bitbucket, "me"));
        let gone = conversation_entry(false, false, false, true, &["me"]);
        assert!(!may_change(&edit("1", "b"), &gone, bitbucket, "me"));
        assert!(!may_change(&delete("1"), &gone, bitbucket, "me"));
        assert!(may_change(&add("b", Some("1")), &other, bitbucket, "me"));
    }
}
