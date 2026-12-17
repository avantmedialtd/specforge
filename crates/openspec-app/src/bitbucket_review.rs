//! The BitBucket review protocol, over the pull request's own comment and
//! approval endpoints (`pull-request-actions`: *BitBucket Submission Is
//! Sequential and Durably Partial*; design D6): the snapshot-derived paths,
//! the one-at-a-time content writes, the commit guard every write stands
//! behind, and the bounded comments read a lost write reconciles through.
//!
//! Every path is built from the trusted snapshot row's canonical
//! reference — never from a reply's link — and points only beneath
//! BitBucket's API, as 3.1's transport itself re-checks. A write carries
//! no redirect and no ambient proxy, and the credential rides in its
//! header alone.
//!
//! BitBucket has no pending review and no expected-head condition: a
//! content write is immediate. The module therefore refuses to send one
//! without reading the pull request immediately before it and proving
//! both remote commits are the frozen basis, and it reads them again
//! after every successful or ambiguous write before the caller may
//! continue. A before-read that proves another commit sends nothing; an
//! after-read that proves one reports the write as a confirmed or
//! uncertain partial effect of a stale basis; an after-read that proves
//! nothing leaves it unverified. In no case does this module repeat a
//! write by itself (`pull-request-actions`: *Interrupted Operations
//! Reconcile Without Automatic Mutation*).
//!
//! BitBucket publishes the frozen Markdown verbatim. A lost answer is
//! reconciled against the actor, body and target on at most ten 100-object
//! pages of comments. Only a complete read can prove a unique match or
//! absence; multiple matches or an incomplete read pause the operation.
//!
//! The selected decision — approve or request changes — is the
//! operation's last write, and it is markerless: BitBucket records it on
//! the recorded actor's own participant entry, not in a comment. Before
//! it is attempted or retried, the pull request is read for that entry,
//! matched by the actor's stable identifier: a matching state confirms
//! the step without another POST, a proved absence leaves a repeat to an
//! explicit Resume, and any state that proves neither — a contradicting
//! or unreadable entry — sends nothing. Its own answer and a participant
//! read after a lost one stand over the same commit guard as every
//! content write, and a row that is the actor's own authorship exposes
//! no decision at all: it sends no request here, capability gate or
//! none.

use serde::Deserialize;
use serde_json::{json, Value};

use crate::bitbucket::{encode, BitbucketLimits, API_BASE};
use crate::github_review::Page;
use crate::pull_request_detail::{DiffSide, PullRequestReference};
use crate::review_action_io::{
    page_objects, ActionFlow, ActionIo, ActionVerdict, BitbucketAuthority, BitbucketTransport,
    CredentialRefused,
};
use crate::review_actions::{BlockedReason, CommitBasis, DraftItem, ReviewDecision, RowProvenance};

/// BitBucket's largest comment page, as every read asks it.
pub const COMMENT_PAGE_LEN: u32 = 100;

// ---- the paths ----

/// The pull request's own resource beneath BitBucket's API, from the
/// canonical reference the trusted snapshot row named: owner and
/// repository as path segments, the number as the last. Nothing else
/// spells a destination.
pub fn pull_request_url(reference: &PullRequestReference) -> String {
    format!(
        "{API_BASE}/repositories/{}/{}/pullrequests/{}",
        encode(&reference.owner),
        encode(&reference.repo),
        reference.number,
    )
}

/// The pull request's comments, one 100-object page at a time: the
/// write's own destination and the reconciliation read's first page.
pub fn comments_url(reference: &PullRequestReference) -> String {
    format!(
        "{}/comments?pagelen={COMMENT_PAGE_LEN}",
        pull_request_url(reference)
    )
}

/// The approval endpoint on the pull request's own resource: the
/// operation's last write.
pub fn approve_url(reference: &PullRequestReference) -> String {
    format!("{}/approve", pull_request_url(reference))
}

/// The request-changes endpoint on the pull request's own resource, the
/// approval endpoint's counterpart.
pub fn request_changes_url(reference: &PullRequestReference) -> String {
    format!("{}/request-changes", pull_request_url(reference))
}

/// The endpoint a decision writes: approve or request changes. A comment
/// decision has no endpoint of its own — its content writes are the
/// operation.
fn decision_url(reference: &PullRequestReference, decision: ReviewDecision) -> Option<String> {
    match decision {
        ReviewDecision::Approve => Some(approve_url(reference)),
        ReviewDecision::RequestChanges => Some(request_changes_url(reference)),
        ReviewDecision::Comment => None,
    }
}

// ---- the commit guard ----

/// What one read of the pull request's commits answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommitRead {
    /// Both remote commits, as the resource named them.
    Read {
        /// The source branch's head commit.
        head: String,
        /// The destination branch's commit.
        base: String,
    },
    RateLimited {
        /// A delay the reply asked for; `None` leaves the provider's own
        /// existing default.
        delay_secs: Option<u64>,
        /// The reply named a secondary rate limit, which holds every
        /// request of its provider, not only this one's.
        secondary: bool,
    },
    /// The provider refused the credential: the run stops.
    Permission(CredentialRefused),
    /// The clearance refused: nothing was sent.
    Refused(BlockedReason),
    /// Anything else the reply or its body named: no proof of the
    /// commits.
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

fn parse_commits(flow: ActionFlow) -> CommitRead {
    match flow {
        ActionFlow::Sent(ActionVerdict::Read { body }) => parse_commits_data(&body),
        ActionFlow::Sent(ActionVerdict::RateLimited {
            delay_secs,
            secondary,
        }) => CommitRead::RateLimited {
            delay_secs,
            secondary,
        },
        ActionFlow::Sent(ActionVerdict::Permission { insufficient }) => {
            CommitRead::Permission(insufficient)
        }
        ActionFlow::Refused { reason } => CommitRead::Refused(reason),
        _ => CommitRead::Unresolved,
    }
}

fn parse_commits_data(body: &[u8]) -> CommitRead {
    let Ok(text) = std::str::from_utf8(body) else {
        return CommitRead::Unresolved;
    };
    let Ok(value) = serde_json::from_str::<Value>(text) else {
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

// ---- the comments read ----

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct PostedComment {
    pub id: u64,
    #[serde(default)]
    deleted: bool,
    content: Option<Content>,
    user: Option<Author>,
    parent: Option<Parent>,
    inline: Option<Anchor>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
struct Content {
    raw: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
struct Author {
    uuid: Option<String>,
    account_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
struct Parent {
    id: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
struct Anchor {
    path: String,
    from: Option<u32>,
    to: Option<u32>,
    start_from: Option<u32>,
    start_to: Option<u32>,
}

impl PostedComment {
    /// `None` means the API omitted information needed to rule out a match.
    /// Replies can inherit an inline anchor; the parent identifies the thread.
    pub(crate) fn matches(
        &self,
        actor: &str,
        body: &str,
        item: Option<&DraftItem>,
        legacy_prefix: Option<&str>,
    ) -> Option<bool> {
        if self.deleted {
            return Some(false);
        }
        let raw = &self.content.as_ref()?.raw;
        if raw != body
            && !legacy_prefix.is_some_and(|prefix| raw.strip_prefix(prefix) == Some(body))
        {
            return Some(false);
        }
        let placed = match item {
            None => self.parent.is_none() && self.inline.is_none(),
            Some(DraftItem::PlacedReply { target, .. }) => {
                self.parent.as_ref().map(|parent| parent.id) == Some(target.parse().ok()?)
            }
            Some(DraftItem::PlacedInline {
                path,
                side,
                line,
                start_line,
                ..
            }) => {
                self.parent.is_none()
                    && self.inline.as_ref().is_some_and(|anchor| {
                        let (end, start) = match side {
                            DiffSide::Old => (anchor.from, anchor.start_from),
                            DiffSide::New => (anchor.to, anchor.start_to),
                        };
                        anchor.path == *path && end == Some(*line) && start == *start_line
                    })
            }
            _ => return None,
        };
        if !placed {
            return Some(false);
        }
        let user = self.user.as_ref()?;
        let uuid = user.uuid.as_deref().filter(|id| !id.is_empty());
        let account = user.account_id.as_deref().filter(|id| !id.is_empty());
        match (uuid, account) {
            (None, None) => None,
            _ => Some(uuid == Some(actor) || account == Some(actor)),
        }
    }
}

/// What one page read of the pull request's comments answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommentsRead {
    /// One 100-object page: each comment's id, author, target and body, and the
    /// next page's API link when the connection named one.
    Page(Page<PostedComment>),
    RateLimited {
        delay_secs: Option<u64>,
        secondary: bool,
    },
    Permission(CredentialRefused),
    Refused(BlockedReason),
    /// No whole page this read can structure: over its object bound, a
    /// comment without its id or with a body typed otherwise, or a
    /// continuation the credential may not follow.
    Unresolved,
}

fn parse_comments(flow: ActionFlow) -> CommentsRead {
    match flow {
        ActionFlow::Sent(ActionVerdict::Read { body }) => parse_comments_data(&body),
        ActionFlow::Sent(ActionVerdict::RateLimited {
            delay_secs,
            secondary,
        }) => CommentsRead::RateLimited {
            delay_secs,
            secondary,
        },
        ActionFlow::Sent(ActionVerdict::Permission { insufficient }) => {
            CommentsRead::Permission(insufficient)
        }
        ActionFlow::Refused { reason } => CommentsRead::Refused(reason),
        _ => CommentsRead::Unresolved,
    }
}

fn parse_comments_data(body: &[u8]) -> CommentsRead {
    #[derive(Deserialize)]
    struct CommentsPage {
        values: Vec<PostedComment>,
        next: Option<String>,
    }
    let Ok(CommentsPage { values, next }) = serde_json::from_slice(body) else {
        return CommentsRead::Unresolved;
    };
    // An untrusted continuation cannot be followed or treated as the end.
    if page_objects(values.len()).is_none()
        || next
            .as_deref()
            .is_some_and(|link| !crate::bitbucket_detail::followable(link))
    {
        return CommentsRead::Unresolved;
    }
    CommentsRead::Page(Page {
        nodes: values,
        next,
    })
}

// ---- the content writes ----

/// One inline comment's write: the frozen path, one line of one side, and
/// the exact Markdown. BitBucket anchors the new side with `to` and
/// the old with `from`, and a single line carries exactly one of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InlineVariables {
    /// The file path, as the frozen draft named it.
    pub path: String,
    /// The line the comment rides, the last of a range.
    pub line: u32,
    /// Which side of the diff the line is on.
    pub side: DiffSide,
    /// A range's first line, on the same side; `None` for one line.
    pub start_line: Option<u32>,
    /// The frozen Markdown.
    pub body: String,
}

impl From<&InlineVariables> for Value {
    fn from(variables: &InlineVariables) -> Self {
        let mut inline = serde_json::Map::new();
        inline.insert("path".to_string(), json!(variables.path));
        let (end, start) = match variables.side {
            DiffSide::Old => ("from", "start_from"),
            DiffSide::New => ("to", "start_to"),
        };
        inline.insert(end.to_string(), json!(variables.line));
        if let Some(first) = variables.start_line {
            inline.insert(start.to_string(), json!(first));
        }
        json!({ "content": { "raw": variables.body }, "inline": inline })
    }
}

/// One reply's write: the thread's root comment — a BitBucket comment id,
/// which its `parent` object takes as the number it is — and the
/// exact Markdown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplyVariables {
    /// The thread's root comment id, as the trusted detail named it.
    pub in_reply_to: u64,
    /// The frozen Markdown.
    pub body: String,
}

impl From<&ReplyVariables> for Value {
    fn from(variables: &ReplyVariables) -> Self {
        json!({
            "content": { "raw": variables.body },
            "parent": { "id": variables.in_reply_to },
        })
    }
}

/// One summary's write: the review's only general comment, its
/// exact Markdown and nothing else. The operation posts it only when
/// the frozen summary is non-empty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SummaryVariables {
    /// The frozen Markdown.
    pub body: String,
}

impl From<&SummaryVariables> for Value {
    fn from(variables: &SummaryVariables) -> Self {
        json!({ "content": { "raw": variables.body } })
    }
}

/// What one content write's own answer named.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WriteOutcome {
    /// The provider confirmed the comment and named its stable id.
    Written {
        /// The comment's stable id, the ledger records.
        comment_id: String,
    },
    RateLimited {
        delay_secs: Option<u64>,
        secondary: bool,
    },
    Permission(CredentialRefused),
    /// The provider refused the write's anchor as unprocessable.
    Stale,
    Refused(BlockedReason),
    /// The answer named no stable id: the write may have landed, and only
    /// a comments read may decide it.
    Unresolved,
}

impl WriteOutcome {
    /// Whether the write's own answer is one that may have landed, which
    /// the after-read must be made for.
    fn may_have_landed(&self) -> bool {
        matches!(self, Self::Written { .. } | Self::Unresolved)
    }
}

fn parse_written(flow: ActionFlow) -> WriteOutcome {
    match flow {
        ActionFlow::Sent(ActionVerdict::Read { body }) => parse_written_data(&body),
        ActionFlow::Sent(ActionVerdict::RateLimited {
            delay_secs,
            secondary,
        }) => WriteOutcome::RateLimited {
            delay_secs,
            secondary,
        },
        ActionFlow::Sent(ActionVerdict::Permission { insufficient }) => {
            WriteOutcome::Permission(insufficient)
        }
        ActionFlow::Sent(ActionVerdict::Stale) => WriteOutcome::Stale,
        ActionFlow::Refused { reason } => WriteOutcome::Refused(reason),
        _ => WriteOutcome::Unresolved,
    }
}

fn parse_written_data(body: &[u8]) -> WriteOutcome {
    let Ok(text) = std::str::from_utf8(body) else {
        return WriteOutcome::Unresolved;
    };
    let Ok(value) = serde_json::from_str::<Value>(text) else {
        return WriteOutcome::Unresolved;
    };
    match value.get("id").and_then(Value::as_u64) {
        Some(id) => WriteOutcome::Written {
            comment_id: id.to_string(),
        },
        None => WriteOutcome::Unresolved,
    }
}

/// What one guarded content write came to: the commit readings stand
/// around the write, and every write that may have landed carries the
/// reading its caller must weigh before anything follows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WriteRun {
    /// The before-read proved the frozen basis, and the write — or the
    /// after-read of one that may have landed — proved it again. `outcome`
    /// is what the write's own answer named.
    Sent(WriteOutcome),
    /// Nothing was sent: the before-read did not prove the frozen basis,
    /// and [`CommitRead`] carries exactly what it answered.
    NotSent(CommitRead),
    /// The write may have landed, and the after-read proved a commit
    /// other than the frozen basis: a partial effect of a stale basis,
    /// confirmed or uncertain as `outcome` says.
    BasisMoved {
        outcome: WriteOutcome,
        /// The after-read, proved different.
        after: CommitRead,
    },
    /// The write may have landed, and the after-read could not prove the
    /// commits either way: the effect stands unverified, and nothing
    /// further may follow this run.
    Unverified {
        outcome: WriteOutcome,
        /// The after-read, proved nothing.
        after: CommitRead,
    },
}

// ---- the actor's participant state ----

/// The decision one participant entry can show for the recorded actor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParticipantState {
    /// The entry carries the actor's approval.
    Approved,
    /// The entry carries the actor's request for changes.
    ChangesRequested,
    /// The actor has an entry carrying neither decision, or no entry at
    /// all: the decision is proven absent.
    Absent,
}

impl ParticipantState {
    /// Whether this state is exactly `decision`'s. A comment has no
    /// participant state, so it matches none.
    pub fn matches(&self, decision: ReviewDecision) -> bool {
        matches!(
            (self, decision),
            (Self::Approved, ReviewDecision::Approve)
                | (Self::ChangesRequested, ReviewDecision::RequestChanges)
        )
    }
}

/// What one read of the pull request's participants answered about the
/// recorded actor's decision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParticipantRead {
    /// The actor's participant entry, or the proof it carries no
    /// decision.
    State(ParticipantState),
    RateLimited {
        /// A delay the reply asked for; `None` leaves the provider's own
        /// existing default.
        delay_secs: Option<u64>,
        /// The reply named a secondary rate limit, which holds every
        /// request of its provider, not only this one's.
        secondary: bool,
    },
    /// The provider refused the credential: the run stops.
    Permission(CredentialRefused),
    /// The clearance refused: nothing was sent.
    Refused(BlockedReason),
    /// No proof either way: a missing or malformed participant listing,
    /// an entry whose user cannot be identified, two entries for the
    /// actor, or a state whose fields contradict one another.
    Unresolved,
}

/// Whether one participant entry belongs to `actor`: exactly one of its
/// user's stable identifiers — `account_id` or `uuid` — equals the stamp's
/// identifier, whichever of the two the recorded actor is. `None` marks
/// an entry whose user cannot be identified at all.
fn participant_is_actor(participant: &Value, actor: &str) -> Option<bool> {
    let user = participant.get("user")?;
    if !user.is_object() {
        return None;
    }
    let field = |key: &str| {
        user.get(key)
            .and_then(Value::as_str)
            .filter(|value| !value.is_empty())
    };
    Some(field("account_id") == Some(actor) || field("uuid") == Some(actor))
}

/// One participant entry's decision, or `None` when its fields name none
/// in a trusted shape: a contradiction or an unknown state is never an
/// absence.
fn participant_decision(participant: &Value) -> Option<ParticipantState> {
    let approved = match participant.get("approved") {
        None | Some(Value::Null) => None,
        Some(Value::Bool(approved)) => Some(*approved),
        Some(_) => return None,
    };
    let state = match participant.get("state") {
        None | Some(Value::Null) => None,
        Some(Value::String(state)) => Some(state.as_str()),
        Some(_) => return None,
    };
    match (approved, state) {
        (Some(true), Some("changes_requested")) => None,
        (Some(false), Some("approved")) => None,
        (_, Some("approved")) => Some(ParticipantState::Approved),
        (_, Some("changes_requested")) => Some(ParticipantState::ChangesRequested),
        (_, Some(_)) => None,
        (Some(true), None) => Some(ParticipantState::Approved),
        (None | Some(false), None) => Some(ParticipantState::Absent),
    }
}

fn parse_participant_read(flow: ActionFlow, actor: &str) -> ParticipantRead {
    match flow {
        ActionFlow::Sent(ActionVerdict::Read { body }) => parse_participant_data(&body, actor),
        ActionFlow::Sent(ActionVerdict::RateLimited {
            delay_secs,
            secondary,
        }) => ParticipantRead::RateLimited {
            delay_secs,
            secondary,
        },
        ActionFlow::Sent(ActionVerdict::Permission { insufficient }) => {
            ParticipantRead::Permission(insufficient)
        }
        ActionFlow::Refused { reason } => ParticipantRead::Refused(reason),
        _ => ParticipantRead::Unresolved,
    }
}

fn parse_participant_data(body: &[u8], actor: &str) -> ParticipantRead {
    let Ok(text) = std::str::from_utf8(body) else {
        return ParticipantRead::Unresolved;
    };
    let Ok(value) = serde_json::from_str::<Value>(text) else {
        return ParticipantRead::Unresolved;
    };
    let Some(participants) = value.get("participants").and_then(Value::as_array) else {
        return ParticipantRead::Unresolved;
    };
    let mut found: Option<ParticipantState> = None;
    let mut unidentifiable = false;
    for participant in participants {
        match participant_is_actor(participant, actor) {
            Some(true) => {
                let Some(state) = participant_decision(participant) else {
                    return ParticipantRead::Unresolved;
                };
                if found.replace(state).is_some() {
                    // Two entries for one actor: no single state to trust.
                    return ParticipantRead::Unresolved;
                }
            }
            Some(false) => {}
            None => unidentifiable = true,
        }
    }
    match found {
        Some(state) if !unidentifiable => ParticipantRead::State(state),
        None if !unidentifiable => ParticipantRead::State(ParticipantState::Absent),
        _ => ParticipantRead::Unresolved,
    }
}

// ---- the decision ----

/// What one decision POST's own answer named.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DecisionAnswer {
    /// The answer named the requested decision on the actor's participant
    /// entry.
    Applied,
    RateLimited {
        delay_secs: Option<u64>,
        secondary: bool,
    },
    Permission(CredentialRefused),
    /// The provider refused the decision's request as unprocessable.
    Stale,
    Refused(BlockedReason),
    /// A 2xx naming no matching decision, or anything else that cannot
    /// prove one: the write may have landed.
    Unresolved,
}

fn parse_decision_answer(flow: ActionFlow, decision: ReviewDecision) -> DecisionAnswer {
    match flow {
        ActionFlow::Sent(ActionVerdict::Read { body }) => parse_decision_data(&body, decision),
        ActionFlow::Sent(ActionVerdict::RateLimited {
            delay_secs,
            secondary,
        }) => DecisionAnswer::RateLimited {
            delay_secs,
            secondary,
        },
        ActionFlow::Sent(ActionVerdict::Permission { insufficient }) => {
            DecisionAnswer::Permission(insufficient)
        }
        ActionFlow::Sent(ActionVerdict::Stale) => DecisionAnswer::Stale,
        ActionFlow::Refused { reason } => DecisionAnswer::Refused(reason),
        _ => DecisionAnswer::Unresolved,
    }
}

fn parse_decision_data(body: &[u8], decision: ReviewDecision) -> DecisionAnswer {
    let Ok(text) = std::str::from_utf8(body) else {
        return DecisionAnswer::Unresolved;
    };
    let Ok(value) = serde_json::from_str::<Value>(text) else {
        return DecisionAnswer::Unresolved;
    };
    match participant_decision(&value) {
        Some(state) if state.matches(decision) => DecisionAnswer::Applied,
        _ => DecisionAnswer::Unresolved,
    }
}

/// What one decision attempt came to. Every answer that may have landed
/// carries the commit reading after it, so its caller can stop, record a
/// confirmed or uncertain partial effect and never repeat the POST
/// (`pull-request-actions`: *BitBucket Submission Is Sequential and
/// Durably Partial*).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DecisionRun {
    /// The recorded actor's participant state already matched the
    /// requested decision before any POST: the step stands confirmed
    /// without another write.
    AlreadyApplied,
    /// The POST's own answer named the requested decision, and the commit
    /// read after it proved the frozen basis.
    Sent,
    /// The POST's answer was lost or ambiguous, and the participant read
    /// after it proved the requested decision: confirmed without
    /// repeating the POST.
    Reconciled,
    /// Nothing was sent: the commit read before the decision did not prove
    /// the frozen basis. No participant or decision request followed.
    NotSent(CommitRead),
    /// Nothing was sent: the participant read did not prove the decision
    /// absent — a contradicting state, an unreadable listing, a rate
    /// limit or a refusal.
    NotAttempted(ParticipantRead),
    /// Nothing was sent: the row is the actor's own authorship, whose
    /// only capability is a comment.
    Unavailable,
    /// The POST did not land: its own answer named a rate limit, a
    /// refusal, a permission failure or a stale anchor.
    Refused(DecisionAnswer),
    /// The POST may have landed, and the participant read proved the
    /// decision absent: nothing is repeated here, and another attempt is
    /// eligible only after an explicit Resume. The commit read after the
    /// answer travels whole.
    Absent {
        /// The commit read after the lost answer.
        after: CommitRead,
    },
    /// The POST's effect may be present, and the commit read after it
    /// proved a different basis: a confirmed (`answer` applied) or
    /// uncertain partial effect of a stale basis, kept and never
    /// repeated.
    BasisMoved {
        /// What the POST's own or reconciling read named.
        answer: DecisionAnswer,
        /// The after-read, proved different.
        after: CommitRead,
    },
    /// The effect is known from `answer`, but the commit read after it
    /// proved nothing: nothing further may follow, and the decision is
    /// never repeated.
    Unverified {
        /// What the POST's own or reconciling read named.
        answer: DecisionAnswer,
        /// The after-read, proved nothing.
        after: CommitRead,
    },
}

// ---- the sender ----

/// One BitBucket review step's sender: 3.1's transport, whose every
/// request is cleared, admitted, re-checked and sent under the discipline
/// it owns, and nothing here may reconstruct (`crate::review_action_io`).
pub struct BitbucketReviewSender<'a> {
    sender: BitbucketTransport<'a>,
}

impl<'a> BitbucketReviewSender<'a> {
    /// One sender over `limits` and `io`, whose requests `authority`
    /// clears exactly as 3.1's transport does, while `enabled` holds.
    pub fn new(
        limits: &'a BitbucketLimits,
        io: &'a dyn ActionIo,
        enabled: &'a dyn Fn() -> bool,
        authority: &'a dyn BitbucketAuthority,
    ) -> Self {
        Self {
            sender: BitbucketTransport::new(limits, io, enabled, authority),
        }
    }

    /// One read of the pull request's two remote commits: the guard's own
    /// ask, made immediately before every write and again after every
    /// write that may have landed.
    pub fn commits(&self, reference: &PullRequestReference) -> CommitRead {
        parse_commits(self.sender.get(&pull_request_url(reference)))
    }

    /// One page of the pull request's comments: the first page from the
    /// reference's own path, a later one only from the page link the
    /// previous reply named.
    pub fn comment_page(
        &self,
        reference: &PullRequestReference,
        after: Option<&str>,
    ) -> CommentsRead {
        let url = match after {
            Some(link) => link.to_string(),
            None => comments_url(reference),
        };
        parse_comments(self.sender.get(&url))
    }

    /// One read of the pull request's participants for `actor`, whose
    /// stable identifier the operation stamp recorded: the decision's
    /// presence, absence or ambiguity before any POST, and its
    /// reconciliation after a lost one.
    pub fn participant_state(
        &self,
        reference: &PullRequestReference,
        actor: &str,
    ) -> ParticipantRead {
        parse_participant_read(self.sender.get(&pull_request_url(reference)), actor)
    }

    /// The operation's last write: the selected decision, applied only
    /// when no earlier read proved it present, and only for a row the
    /// capability gate opened. A matching participant state confirms the
    /// step without a POST; a proved absence may be attempted; a
    /// contradicting or unreadable state sends nothing. The same commit
    /// guard stands before it as before every content write, and its own
    /// answer or a participant read after a lost one stands over the
    /// after-read.
    ///
    /// A `Comment` decision has no endpoint and a `RowProvenance::Authored`
    /// row exposes only commenting: both send no request at all.
    pub fn decide(
        &self,
        reference: &PullRequestReference,
        basis: &CommitBasis,
        actor: &str,
        decision: ReviewDecision,
        provenance: RowProvenance,
    ) -> DecisionRun {
        if provenance == RowProvenance::Authored {
            return DecisionRun::Unavailable;
        }
        // A comment decision has no endpoint: its content writes are the
        // operation, and nothing is read or sent for it.
        let Some(url) = decision_url(reference, decision) else {
            return DecisionRun::Unavailable;
        };
        let before = self.commits(reference);
        if !before.matches(basis) {
            return DecisionRun::NotSent(before);
        }
        let state = match self.participant_state(reference, actor) {
            ParticipantRead::State(state) => state,
            other => return DecisionRun::NotAttempted(other),
        };
        if state.matches(decision) {
            return DecisionRun::AlreadyApplied;
        }
        if state != ParticipantState::Absent {
            // The other decision stands recorded: applying this one would
            // silently overwrite a state the operation never read as its
            // own, so nothing mutates.
            return DecisionRun::NotAttempted(ParticipantRead::State(state));
        }
        let answer = parse_decision_answer(self.sender.post(&url, "{}".to_string()), decision);
        match answer {
            DecisionAnswer::Applied => self.settle(reference, basis, answer, false),
            DecisionAnswer::Unresolved => match self.participant_state(reference, actor) {
                ParticipantRead::State(state) if state.matches(decision) => {
                    // The lost POST landed: the participant read confirms
                    // it without another request.
                    self.settle(reference, basis, DecisionAnswer::Applied, true)
                }
                ParticipantRead::State(ParticipantState::Absent) => DecisionRun::Absent {
                    // The answer proved nothing and the state proves the
                    // decision absent; the commit read still stands after
                    // the mutation attempt.
                    after: self.commits(reference),
                },
                _ => DecisionRun::Unverified {
                    answer,
                    after: self.commits(reference),
                },
            },
            other => DecisionRun::Refused(other),
        }
    }

    /// The commit read after a decision whose effect is known from
    /// `answer`, and the run it permits: the frozen basis continues, a
    /// proved other basis is a partial effect, and an unproved one is
    /// unverified.
    fn settle(
        &self,
        reference: &PullRequestReference,
        basis: &CommitBasis,
        answer: DecisionAnswer,
        reconciled: bool,
    ) -> DecisionRun {
        let after = self.commits(reference);
        if after.matches(basis) {
            if reconciled {
                DecisionRun::Reconciled
            } else {
                DecisionRun::Sent
            }
        } else if matches!(after, CommitRead::Read { .. }) {
            DecisionRun::BasisMoved { answer, after }
        } else {
            DecisionRun::Unverified { answer, after }
        }
    }

    /// One inline comment, behind the commit guard: nothing sends unless
    /// both remote commits are the frozen basis immediately before it,
    /// and the after-read stands over any answer that may have landed.
    pub fn write_inline(
        &self,
        reference: &PullRequestReference,
        basis: &CommitBasis,
        variables: &InlineVariables,
    ) -> WriteRun {
        self.guarded(reference, basis, || {
            self.sender
                .post(&comments_url(reference), Value::from(variables).to_string())
        })
    }

    /// One reply, behind the same guard.
    pub fn write_reply(
        &self,
        reference: &PullRequestReference,
        basis: &CommitBasis,
        variables: &ReplyVariables,
    ) -> WriteRun {
        self.guarded(reference, basis, || {
            self.sender
                .post(&comments_url(reference), Value::from(variables).to_string())
        })
    }

    /// The non-empty summary, behind the same guard: one general comment
    /// with no anchor and no parent.
    pub fn write_summary(
        &self,
        reference: &PullRequestReference,
        basis: &CommitBasis,
        variables: &SummaryVariables,
    ) -> WriteRun {
        self.guarded(reference, basis, || {
            self.sender
                .post(&comments_url(reference), Value::from(variables).to_string())
        })
    }

    /// The read-write-read discipline every content write shares.
    fn guarded<W>(
        &self,
        reference: &PullRequestReference,
        basis: &CommitBasis,
        write: W,
    ) -> WriteRun
    where
        W: FnOnce() -> ActionFlow,
    {
        let before = self.commits(reference);
        if !before.matches(basis) {
            // Another commit — or no proof of one — stops before the
            // write: nothing is sent under a basis no longer read.
            return WriteRun::NotSent(before);
        }
        let outcome = parse_written(write());
        if !outcome.may_have_landed() {
            return WriteRun::Sent(outcome);
        }
        let after = self.commits(reference);
        if after.matches(basis) {
            return WriteRun::Sent(outcome);
        }
        if matches!(after, CommitRead::Read { .. }) {
            WriteRun::BasisMoved { outcome, after }
        } else {
            WriteRun::Unverified { outcome, after }
        }
    }
}

#[cfg(test)]
mod tests;
