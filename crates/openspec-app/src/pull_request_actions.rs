//! Immediate pull-request actions (`pull-request-actions`: *Immediate
//! Pull-Request Actions*): resolving or reopening one review thread,
//! merging, closing or reopening the pull request itself, adding, editing
//! or deleting one conversation comment (*Conversation Comment Actions*),
//! commenting on lines of the diff, replying to a review thread (*Review
//! Comments Post at Once*), and approving or requesting changes (*The
//! Review Decision Is Its Own Action*).
//!
//! Nothing is drafted, frozen or journalled. One action is one provider
//! request, sent at once through the cleared transports
//! (`crate::review_action_io`): a fresh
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

use crate::bitbucket::{encode, API_BASE};
use crate::events::PullRequestProvider;
use crate::pull_request_detail::{ConversationEntry, DiffSide, PullRequestReference};
use crate::review_action_io::{permission_reason, ActionFlow, ActionVerdict, CredentialRefused};
use crate::review_actions::{BlockedReason, CommitBasis, ReviewCapabilityName};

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

/// What a reviewer decides about a pull request. A plain comment is no
/// decision: it is posted as a comment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ReviewDecision {
    Approve,
    RequestChanges,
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
    /// Comment on one line of the diff as last read, or on the lines from
    /// `start_line` to `line` of one side within one hunk. `path` is the
    /// file's current identity: its new path, or its old path when deleted.
    AddInlineComment {
        path: String,
        side: DiffSide,
        line: u32,
        #[serde(default)]
        start_line: Option<u32>,
        body: String,
    },
    /// Reply to one review thread the pull request as last read reports
    /// replyable.
    ReplyToThread { thread_id: String, body: String },
    /// Approve the pull request or request changes on it. GitHub takes a
    /// note with either and needs one to request changes; BitBucket's
    /// decisions carry none.
    SubmitReview {
        decision: ReviewDecision,
        #[serde(default)]
        body: Option<String>,
    },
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

    /// The capability current state must offer for this action: the two
    /// decisions and the two kinds of review comment have their own, and
    /// everything else needs only that the reviewer may act at all.
    pub fn capability(&self) -> ReviewCapabilityName {
        match self {
            Self::AddInlineComment { .. } => ReviewCapabilityName::InlineComment,
            Self::ReplyToThread { .. } => ReviewCapabilityName::Reply,
            Self::SubmitReview {
                decision: ReviewDecision::Approve,
                ..
            } => ReviewCapabilityName::Approve,
            Self::SubmitReview {
                decision: ReviewDecision::RequestChanges,
                ..
            } => ReviewCapabilityName::RequestChanges,
            _ => ReviewCapabilityName::Comment,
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
        | PullRequestAction::EditComment { body, .. }
        | PullRequestAction::AddInlineComment { body, .. }
        | PullRequestAction::ReplyToThread { body, .. }
        | PullRequestAction::SubmitReview {
            body: Some(body), ..
        } => body,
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
    /// The line, range or thread is not one the pull request as last read
    /// shows, or the thread takes no reply; nothing was sent.
    StaleAnchor,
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
    /// GitHub took the reply into the account's pending review, where
    /// nobody else sees it until that review is submitted on GitHub.
    HeldPending,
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

/// Posts one review that is submitted at once: a single comment on lines of
/// the diff, pinned to the commit the reviewer saw, or a decision with its
/// note. With no `event` GitHub would keep the review pending, so the event
/// is always sent.
pub const ADD_REVIEW_MUTATION: &str = r#"mutation SpecForgeAddReview($input: AddPullRequestReviewInput!) {
  addPullRequestReview(input: $input) { pullRequestReview { id state } }
}"#;

/// Replies to one review thread by its node id. With no review named the
/// reply is published at once, unless the account holds a pending review on
/// the pull request, which GitHub then adds it to: the answer's `state` says
/// which.
pub const ADD_THREAD_REPLY_MUTATION: &str = r#"mutation SpecForgeAddThreadReply($input: AddPullRequestReviewThreadReplyInput!) {
  addPullRequestReviewThreadReply(input: $input) { comment { id state } }
}"#;

/// The wire body one GitHub request carries: its fixed document beside its
/// variables object. The document is never edited at runtime, and a runtime
/// value is never spelt into it (`github-pull-requests`: *GitHub Privacy and
/// Safety*).
pub fn request(document: &str, variables: Value) -> String {
    json!({ "query": document, "variables": variables }).to_string()
}

/// The side of a line as GitHub's GraphQL names it.
fn github_side(side: DiffSide) -> &'static str {
    match side {
        DiffSide::Old => "LEFT",
        DiffSide::New => "RIGHT",
    }
}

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
        PullRequestAction::AddInlineComment {
            path,
            side,
            line,
            start_line,
            body,
        } => {
            let mut thread = json!({
                "path": path,
                "line": line,
                "side": github_side(*side),
                "body": body,
            });
            if let Some(start) = start_line {
                thread["startLine"] = json!(start);
                thread["startSide"] = json!(github_side(*side));
            }
            (
                request(
                    ADD_REVIEW_MUTATION,
                    json!({ "input": {
                        "pullRequestId": node()?,
                        "commitOID": head,
                        "event": "COMMENT",
                        "threads": [thread],
                    } }),
                ),
                "addPullRequestReview",
            )
        }
        PullRequestAction::ReplyToThread { thread_id, body } => (
            request(
                ADD_THREAD_REPLY_MUTATION,
                json!({ "input": { "pullRequestReviewThreadId": thread_id, "body": body } }),
            ),
            "addPullRequestReviewThreadReply",
        ),
        PullRequestAction::SubmitReview { decision, body } => {
            let mut input = json!({
                "pullRequestId": node()?,
                "commitOID": head,
                "event": match decision {
                    ReviewDecision::Approve => "APPROVE",
                    ReviewDecision::RequestChanges => "REQUEST_CHANGES",
                },
            });
            if let Some(body) = body {
                input["body"] = json!(body);
            }
            (
                request(ADD_REVIEW_MUTATION, json!({ "input": input })),
                "addPullRequestReview",
            )
        }
    })
}

/// What GitHub refuses before anything is authorised: a threaded reply,
/// which its conversation does not have, and a request for changes that
/// says nothing, which GitHub does not take.
pub fn github_precheck(action: &PullRequestAction) -> Result<(), PullRequestActionRefusal> {
    match action {
        PullRequestAction::AddComment {
            reply_to: Some(_), ..
        } => Err(github_threadless()),
        PullRequestAction::SubmitReview {
            decision: ReviewDecision::RequestChanges,
            body: None,
        } => Err(PullRequestActionRefusal::InvalidBody {
            reason: "GitHub needs a note to request changes".to_string(),
        }),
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
        // A reply GitHub answered as pending went into the account's
        // pending review, and is published only when that is submitted.
        Some(Value::Object(answer))
            if answer
                .get("comment")
                .and_then(|comment| comment.get("state"))
                .and_then(Value::as_str)
                == Some("PENDING") =>
        {
            Err(PullRequestActionRefusal::HeldPending)
        }
        Some(Value::Object(_)) => Ok(()),
        _ => Err(PullRequestActionRefusal::Uncertain),
    }
}

// ---- BitBucket ----

/// The pull request's own resource beneath BitBucket's API, from the
/// canonical reference the trusted snapshot row named: owner and repository
/// as path segments, the number as the last. Nothing else spells a
/// destination.
pub fn pull_request_url(reference: &PullRequestReference) -> String {
    format!(
        "{API_BASE}/repositories/{}/{}/pullrequests/{}",
        encode(&reference.owner),
        encode(&reference.repo),
        reference.number,
    )
}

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
        PullRequestAction::AddInlineComment {
            path,
            side,
            line,
            start_line,
            body,
        } => {
            // BitBucket anchors the new side with `to` and the old with
            // `from`; a range adds its first line on the same side.
            let (end, start) = match side {
                DiffSide::Old => ("from", "start_from"),
                DiffSide::New => ("to", "start_to"),
            };
            let mut inline = json!({ "path": path });
            inline[end] = json!(line);
            if let Some(first) = start_line {
                inline[start] = json!(first);
            }
            (
                BitbucketMethod::Post,
                format!("{base}/comments"),
                json!({ "content": { "raw": body }, "inline": inline }).to_string(),
            )
        }
        PullRequestAction::ReplyToThread { thread_id, body } => {
            // A thread's id is its root comment's number.
            if thread_id.is_empty() || !thread_id.bytes().all(|b| b.is_ascii_digit()) {
                return Err(PullRequestActionRefusal::UnknownThread);
            }
            let parent = thread_id
                .parse::<u64>()
                .map_err(|_| PullRequestActionRefusal::UnknownThread)?;
            (
                BitbucketMethod::Post,
                format!("{base}/comments"),
                json!({ "content": { "raw": body }, "parent": { "id": parent } }).to_string(),
            )
        }
        PullRequestAction::SubmitReview { body: Some(_), .. } => {
            return Err(PullRequestActionRefusal::Unsupported {
                reason: "BitBucket's approval and request for changes carry no note".to_string(),
            })
        }
        PullRequestAction::SubmitReview {
            decision,
            body: None,
        } => (
            BitbucketMethod::Post,
            match decision {
                ReviewDecision::Approve => format!("{base}/approve"),
                ReviewDecision::RequestChanges => format!("{base}/request-changes"),
            },
            "{}".to_string(),
        ),
    })
}

/// What one read of a BitBucket pull request's commits answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommitRead {
    /// Both remote commits, as the resource named them.
    Read {
        /// The source branch's head commit.
        head: String,
        /// The destination branch's commit.
        base: String,
    },
    /// The provider is limiting requests.
    RateLimited,
    /// The provider refused the credential.
    Permission(CredentialRefused),
    /// The clearance refused: nothing was sent.
    Refused(BlockedReason),
    /// Anything else the reply or its body named: no proof of the commits.
    Unresolved,
}

impl CommitRead {
    /// Whether the read proves both remote commits are exactly `basis`.
    pub fn matches(&self, basis: &CommitBasis) -> bool {
        matches!(
            self,
            Self::Read { head, base } if head == &basis.head && base == &basis.base
        )
    }
}

/// What a GET of the pull request's own resource says its commits are.
pub fn read_bitbucket_commits(flow: ActionFlow) -> CommitRead {
    let body = match flow {
        ActionFlow::Sent(ActionVerdict::Read { body }) => body,
        ActionFlow::Sent(ActionVerdict::RateLimited { .. }) => return CommitRead::RateLimited,
        ActionFlow::Sent(ActionVerdict::Permission { insufficient }) => {
            return CommitRead::Permission(insufficient)
        }
        ActionFlow::Refused { reason } => return CommitRead::Refused(reason),
        _ => return CommitRead::Unresolved,
    };
    let Ok(value) = serde_json::from_slice::<Value>(&body) else {
        return CommitRead::Unresolved;
    };
    let head = value.pointer("/source/commit/hash").and_then(Value::as_str);
    let base = value
        .pointer("/destination/commit/hash")
        .and_then(Value::as_str);
    match (head, base) {
        (Some(head), Some(base)) => CommitRead::Read {
            head: head.to_string(),
            base: base.to_string(),
        },
        _ => CommitRead::Unresolved,
    }
}

/// Whether `action` is pinned to the commits last read by a read of the
/// live ones first: BitBucket's merge takes no expected head, and its
/// comments no commit, so a merge and a comment on lines of the diff are
/// sent only while the pull request still stands on the commits the
/// reviewer saw.
pub fn bitbucket_needs_commit_guard(action: &PullRequestAction) -> bool {
    matches!(
        action,
        PullRequestAction::Merge { .. } | PullRequestAction::AddInlineComment { .. }
    )
}

/// Whether a guarded BitBucket action may go ahead, from one read of the
/// pull request's live commits made just before it: a push in between
/// refuses as stale commits, and a read that proves nothing refuses too.
/// Nothing is sent on any refusal.
pub fn bitbucket_commit_guard(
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
        CommitRead::RateLimited => Err(PullRequestActionRefusal::RateLimited { until_unix: None }),
        CommitRead::Permission(refused) => Err(PullRequestActionRefusal::Permission {
            reason: permission_reason(*refused).to_string(),
        }),
        CommitRead::Refused(reason) => Err(PullRequestActionRefusal::Blocked { reason: *reason }),
        CommitRead::Unresolved => Err(PullRequestActionRefusal::Provider {
            message: "the pull request's current commits could not be read, so nothing was sent"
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
            bitbucket_commit_guard(&read("h1", "b1"), Some(&basis)),
            Ok(())
        );
        for moved in [read("h2", "b1"), read("h1", "b2")] {
            assert_eq!(
                bitbucket_commit_guard(&moved, Some(&basis)),
                Err(PullRequestActionRefusal::Blocked {
                    reason: BlockedReason::StaleCommits
                })
            );
        }
        assert_eq!(
            bitbucket_commit_guard(&read("h1", "b1"), None),
            Err(PullRequestActionRefusal::Blocked {
                reason: BlockedReason::DetailRequired
            })
        );
        assert_eq!(
            bitbucket_commit_guard(&CommitRead::RateLimited, Some(&basis)),
            Err(PullRequestActionRefusal::RateLimited { until_unix: None })
        );
        assert_eq!(
            bitbucket_commit_guard(
                &CommitRead::Permission(CredentialRefused::NotPermitted),
                Some(&basis)
            ),
            Err(PullRequestActionRefusal::Permission {
                reason: permission_reason(CredentialRefused::NotPermitted).to_string()
            })
        );
        assert_eq!(
            bitbucket_commit_guard(
                &CommitRead::Refused(BlockedReason::CredentialChanged),
                Some(&basis)
            ),
            Err(PullRequestActionRefusal::Blocked {
                reason: BlockedReason::CredentialChanged
            })
        );
        assert!(matches!(
            bitbucket_commit_guard(&CommitRead::Unresolved, Some(&basis)),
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
        assert_eq!(limit, 30_720, "30 KiB");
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

    // ---- review comments and the decision ----

    fn inline(side: DiffSide, start_line: Option<u32>, line: u32) -> PullRequestAction {
        PullRequestAction::AddInlineComment {
            path: "src/api.ts".to_string(),
            side,
            line,
            start_line,
            body: "Why?".to_string(),
        }
    }

    fn reply(thread: &str) -> PullRequestAction {
        PullRequestAction::ReplyToThread {
            thread_id: thread.to_string(),
            body: "Agreed.".to_string(),
        }
    }

    fn decide(decision: ReviewDecision, body: Option<&str>) -> PullRequestAction {
        PullRequestAction::SubmitReview {
            decision,
            body: body.map(str::to_string),
        }
    }

    #[test]
    fn review_actions_cross_the_wire_in_camel_case() {
        let ranged: PullRequestAction = serde_json::from_value(json!({
            "kind": "addInlineComment", "path": "src/api.ts", "side": "new",
            "line": 27, "startLine": 24, "body": "Why?"
        }))
        .unwrap();
        assert_eq!(ranged, inline(DiffSide::New, Some(24), 27));
        let single: PullRequestAction = serde_json::from_value(json!({
            "kind": "addInlineComment", "path": "src/api.ts", "side": "old", "line": 3, "body": "Why?"
        }))
        .unwrap();
        assert_eq!(single, inline(DiffSide::Old, None, 3));
        let answered: PullRequestAction = serde_json::from_value(
            json!({ "kind": "replyToThread", "threadId": "PRRT_1", "body": "Agreed." }),
        )
        .unwrap();
        assert_eq!(answered, reply("PRRT_1"));
        let approved: PullRequestAction =
            serde_json::from_value(json!({ "kind": "submitReview", "decision": "approve" }))
                .unwrap();
        assert_eq!(approved, decide(ReviewDecision::Approve, None));
        let changes: PullRequestAction = serde_json::from_value(
            json!({ "kind": "submitReview", "decision": "requestChanges", "body": "Fix it." }),
        )
        .unwrap();
        assert_eq!(
            changes,
            decide(ReviewDecision::RequestChanges, Some("Fix it."))
        );
        assert_eq!(
            serde_json::to_value(PullRequestActionRefusal::StaleAnchor).unwrap(),
            json!({ "kind": "staleAnchor" })
        );
        assert_eq!(
            serde_json::to_value(PullRequestActionRefusal::HeldPending).unwrap(),
            json!({ "kind": "heldPending" })
        );
    }

    #[test]
    fn each_action_asks_for_its_own_capability() {
        assert_eq!(
            inline(DiffSide::New, None, 1).capability(),
            ReviewCapabilityName::InlineComment
        );
        assert_eq!(reply("1").capability(), ReviewCapabilityName::Reply);
        assert_eq!(
            decide(ReviewDecision::Approve, None).capability(),
            ReviewCapabilityName::Approve
        );
        assert_eq!(
            decide(ReviewDecision::RequestChanges, None).capability(),
            ReviewCapabilityName::RequestChanges
        );
        for action in [
            PullRequestAction::Close,
            add("b", None),
            PullRequestAction::ResolveThread {
                thread_id: "1".to_string(),
            },
        ] {
            assert_eq!(action.capability(), ReviewCapabilityName::Comment);
        }
    }

    #[test]
    fn a_review_comment_needs_a_body_and_a_decision_takes_none_or_a_real_one() {
        let invalid = |action: &PullRequestAction| {
            matches!(
                check_body(action),
                Err(PullRequestActionRefusal::InvalidBody { .. })
            )
        };
        let mut blank = inline(DiffSide::New, None, 1);
        if let PullRequestAction::AddInlineComment { body, .. } = &mut blank {
            *body = " \n".to_string();
        }
        assert!(invalid(&blank));
        assert_eq!(check_body(&inline(DiffSide::New, None, 1)), Ok(()));
        assert!(invalid(&PullRequestAction::ReplyToThread {
            thread_id: "1".to_string(),
            body: String::new(),
        }));
        assert_eq!(check_body(&reply("1")), Ok(()));
        assert_eq!(check_body(&decide(ReviewDecision::Approve, None)), Ok(()));
        assert_eq!(
            check_body(&decide(ReviewDecision::Approve, Some("Nice."))),
            Ok(())
        );
        assert!(invalid(&decide(ReviewDecision::Approve, Some("  "))));
        let long = "x".repeat(crate::review_actions::MAX_BODY_BYTES + 1);
        assert!(invalid(&decide(
            ReviewDecision::RequestChanges,
            Some(&long)
        )));
    }

    #[test]
    fn a_github_comment_on_lines_is_one_review_submitted_at_the_head_read() {
        let (body, field) = github_request(
            &inline(DiffSide::New, Some(24), 27),
            Some("PR_1"),
            "abc123",
            ConversationTarget::Comment,
        )
        .unwrap();
        assert_eq!(field, "addPullRequestReview");
        let sent = wire(&body);
        assert_eq!(sent["query"], ADD_REVIEW_MUTATION);
        assert_eq!(
            sent["variables"]["input"],
            json!({
                "pullRequestId": "PR_1",
                "commitOID": "abc123",
                "event": "COMMENT",
                "threads": [{
                    "path": "src/api.ts", "line": 27, "side": "RIGHT",
                    "startLine": 24, "startSide": "RIGHT", "body": "Why?"
                }]
            })
        );
        let (body, _) = github_request(
            &inline(DiffSide::Old, None, 3),
            Some("PR_1"),
            "abc123",
            ConversationTarget::Comment,
        )
        .unwrap();
        assert_eq!(
            wire(&body)["variables"]["input"]["threads"],
            json!([{ "path": "src/api.ts", "line": 3, "side": "LEFT", "body": "Why?" }])
        );
    }

    #[test]
    fn a_github_reply_names_its_thread_and_no_review() {
        let (body, field) = github_request(
            &reply("PRRT_1"),
            None,
            "abc123",
            ConversationTarget::Comment,
        )
        .unwrap();
        assert_eq!(field, "addPullRequestReviewThreadReply");
        let sent = wire(&body);
        assert_eq!(sent["query"], ADD_THREAD_REPLY_MUTATION);
        assert_eq!(
            sent["variables"]["input"],
            json!({ "pullRequestReviewThreadId": "PRRT_1", "body": "Agreed." })
        );
    }

    #[test]
    fn a_github_decision_is_a_review_of_its_event_with_its_note() {
        let (body, field) = github_request(
            &decide(ReviewDecision::Approve, None),
            Some("PR_1"),
            "abc123",
            ConversationTarget::Comment,
        )
        .unwrap();
        assert_eq!(field, "addPullRequestReview");
        assert_eq!(
            wire(&body)["variables"]["input"],
            json!({ "pullRequestId": "PR_1", "commitOID": "abc123", "event": "APPROVE" })
        );
        let (body, _) = github_request(
            &decide(ReviewDecision::RequestChanges, Some("Fix it.")),
            Some("PR_1"),
            "abc123",
            ConversationTarget::Comment,
        )
        .unwrap();
        assert_eq!(
            wire(&body)["variables"]["input"],
            json!({
                "pullRequestId": "PR_1", "commitOID": "abc123",
                "event": "REQUEST_CHANGES", "body": "Fix it."
            })
        );
        for action in [
            decide(ReviewDecision::Approve, None),
            inline(DiffSide::New, None, 1),
        ] {
            assert_eq!(
                github_request(&action, None, "abc123", ConversationTarget::Comment),
                Err(PullRequestActionRefusal::Blocked {
                    reason: BlockedReason::NotListed
                })
            );
        }
    }

    #[test]
    fn github_takes_no_request_for_changes_without_a_note() {
        assert!(matches!(
            github_precheck(&decide(ReviewDecision::RequestChanges, None)),
            Err(PullRequestActionRefusal::InvalidBody { .. })
        ));
        assert_eq!(
            github_precheck(&decide(ReviewDecision::RequestChanges, Some("Fix it."))),
            Ok(())
        );
        assert_eq!(
            github_precheck(&decide(ReviewDecision::Approve, None)),
            Ok(())
        );
    }

    #[test]
    fn a_github_reply_held_in_a_pending_review_says_so() {
        let answer = |state: &str| {
            read(json!({ "data": { "addPullRequestReviewThreadReply": {
                "comment": { "id": "C_1", "state": state }
            } } }))
        };
        assert_eq!(
            read_github(answer("PENDING"), "addPullRequestReviewThreadReply"),
            Err(PullRequestActionRefusal::HeldPending)
        );
        assert_eq!(
            read_github(answer("SUBMITTED"), "addPullRequestReviewThreadReply"),
            Ok(())
        );
        // A review's own answer has no comment and took effect.
        assert_eq!(
            read_github(
                read(json!({ "data": { "addPullRequestReview": {
                    "pullRequestReview": { "id": "R_1", "state": "COMMENTED" }
                } } })),
                "addPullRequestReview"
            ),
            Ok(())
        );
    }

    #[test]
    fn bitbucket_review_comments_post_to_the_pull_requests_comments() {
        let base = "https://api.bitbucket.org/2.0/repositories/acme/api/pullrequests/7";
        let sent = |action: &PullRequestAction| {
            let (method, url, body) = bitbucket_request(action, &reference()).unwrap();
            assert_eq!(method, BitbucketMethod::Post);
            assert_eq!(url, format!("{base}/comments"));
            wire(&body)
        };
        assert_eq!(
            sent(&inline(DiffSide::New, Some(24), 27)),
            json!({
                "content": { "raw": "Why?" },
                "inline": { "path": "src/api.ts", "to": 27, "start_to": 24 }
            })
        );
        assert_eq!(
            sent(&inline(DiffSide::Old, Some(2), 3)),
            json!({
                "content": { "raw": "Why?" },
                "inline": { "path": "src/api.ts", "from": 3, "start_from": 2 }
            })
        );
        assert_eq!(
            sent(&inline(DiffSide::New, None, 27)),
            json!({ "content": { "raw": "Why?" }, "inline": { "path": "src/api.ts", "to": 27 } })
        );
        assert_eq!(
            sent(&reply("41")),
            json!({ "content": { "raw": "Agreed." }, "parent": { "id": 41 } })
        );
        for id in ["", "+41", "PRRT_1", "99999999999999999999999"] {
            assert_eq!(
                bitbucket_request(&reply(id), &reference()),
                Err(PullRequestActionRefusal::UnknownThread),
                "{id}"
            );
        }
    }

    #[test]
    fn a_bitbucket_decision_is_its_own_endpoint_and_carries_no_note() {
        let base = "https://api.bitbucket.org/2.0/repositories/acme/api/pullrequests/7";
        assert_eq!(
            bitbucket_request(&decide(ReviewDecision::Approve, None), &reference()).unwrap(),
            (
                BitbucketMethod::Post,
                format!("{base}/approve"),
                "{}".to_string()
            )
        );
        assert_eq!(
            bitbucket_request(&decide(ReviewDecision::RequestChanges, None), &reference()).unwrap(),
            (
                BitbucketMethod::Post,
                format!("{base}/request-changes"),
                "{}".to_string()
            )
        );
        assert!(matches!(
            bitbucket_request(
                &decide(ReviewDecision::Approve, Some("Nice.")),
                &reference()
            ),
            Err(PullRequestActionRefusal::Unsupported { .. })
        ));
    }

    #[test]
    fn a_commit_read_names_both_commits_or_proves_nothing() {
        assert_eq!(
            read_bitbucket_commits(read(json!({
                "source": { "commit": { "hash": "h1" } },
                "destination": { "commit": { "hash": "b1" } }
            }))),
            CommitRead::Read {
                head: "h1".to_string(),
                base: "b1".to_string()
            }
        );
        for partial in [
            json!({ "source": { "commit": { "hash": "h1" } } }),
            json!({ "destination": { "commit": { "hash": "b1" } } }),
            json!({}),
        ] {
            assert_eq!(
                read_bitbucket_commits(read(partial)),
                CommitRead::Unresolved
            );
        }
        assert_eq!(
            read_bitbucket_commits(ActionFlow::Sent(ActionVerdict::Read {
                body: b"not json".to_vec()
            })),
            CommitRead::Unresolved
        );
        assert_eq!(
            read_bitbucket_commits(ActionFlow::Sent(ActionVerdict::RateLimited {
                delay_secs: None,
                secondary: false
            })),
            CommitRead::RateLimited
        );
        assert_eq!(
            read_bitbucket_commits(ActionFlow::Sent(ActionVerdict::Permission {
                insufficient: CredentialRefused::NotPermitted
            })),
            CommitRead::Permission(CredentialRefused::NotPermitted)
        );
        assert_eq!(
            read_bitbucket_commits(ActionFlow::Refused {
                reason: BlockedReason::NotListed
            }),
            CommitRead::Refused(BlockedReason::NotListed)
        );
        assert_eq!(
            read_bitbucket_commits(ActionFlow::OffHost),
            CommitRead::Unresolved
        );
    }

    #[test]
    fn a_merge_and_a_comment_on_lines_are_pinned_to_the_commits_read() {
        assert!(bitbucket_needs_commit_guard(&PullRequestAction::Merge {
            method: MergeMethod::Merge
        }));
        assert!(bitbucket_needs_commit_guard(&inline(
            DiffSide::New,
            None,
            1
        )));
        for action in [
            reply("1"),
            decide(ReviewDecision::Approve, None),
            PullRequestAction::Close,
            add("b", None),
        ] {
            assert!(!bitbucket_needs_commit_guard(&action), "{action:?}");
        }
    }

    #[test]
    fn a_bitbucket_pull_request_is_named_by_encoded_segments() {
        let mut odd = reference();
        odd.owner = "ac me".to_string();
        assert_eq!(
            pull_request_url(&odd),
            "https://api.bitbucket.org/2.0/repositories/ac%20me/api/pullrequests/7"
        );
    }
}
