//! Provider-neutral review-action vocabulary for pull-request reviews.
//!
//! What a reviewer may do on one pull request right now (the capabilities and
//! the reason every action is blocked for, hand-mirrored in `src/types.ts`
//! and pinned in `crates/openspec-app/tests/wire_shape.rs`), the
//! current-state authorisation gate every provider write passes, and the
//! check that an inline comment or a reply names something the cached detail
//! shows.
//!
//! Nothing here is persisted: a review has no draft and no journal. Every
//! comment, reply and decision is one immediate action
//! (`crate::pull_request_actions`), authorised by one call of the gate and
//! cleared again just before its request is sent. Neither the gate nor a
//! wire type returns a credential, token or fingerprint.

use crate::credential_store::{CredentialSource, ResolvedCredentialContext};
use crate::pull_request_detail::{
    file_path, CachedFile, DiffSide, PullRequestDetail, PullRequestReference,
};
use openspec_core::diff::REQUESTED_FILE_BYTES_LIMIT;
use openspec_core::{DiffContent, DiffFile};
use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------- capabilities

/// The five reviewer actions current state can offer, provider-neutrally:
/// commenting at all, the two decisions, and the two kinds of review comment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ReviewCapabilityName {
    /// Act on the pull request at all: a conversation comment, a thread's
    /// resolution, a merge, a close.
    Comment,
    /// Approve the pull request.
    Approve,
    /// Request changes on the pull request.
    RequestChanges,
    /// Comment on current lines of the diff.
    InlineComment,
    /// Reply to current replyable threads.
    Reply,
}

/// One action as the current state offers it: available, or unavailable with
/// the service's reason. The reason is `None` exactly when `available` is
/// true; the view renders availability from this one record and never
/// re-derives provider rules from a provider name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewCapability {
    pub name: ReviewCapabilityName,
    pub available: bool,
    /// Why the action is unavailable, in the service's own words; `None`
    /// while `available`.
    pub reason: Option<String>,
}

/// The head and base commits an action is authorised under: the cached
/// detail's, which an inline comment is pinned to and a merge is refused
/// against once the branch has moved.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitBasis {
    pub head: String,
    pub base: String,
}

// ---------------------------------------------------------------- blocked reasons

/// Why a review-action boundary refused, structured for the caller to word
/// and for tests to pin: the authorisation gate's failed checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BlockedReason {
    /// The pull request left its provider's current snapshot.
    NotListed,
    /// No cached detail read under the current credential generation and
    /// fingerprint establishes the pull request's current commits.
    DetailRequired,
    /// The provider's commits changed against the ones the action was
    /// authorised under.
    StaleCommits,
    /// The only resolved credential is a legacy plaintext one, which reads
    /// but never authorises a review write.
    LegacyCredential,
    /// The resolved credential's fingerprint or generation differs from the
    /// one the snapshot was read under, or the action was authorised under.
    CredentialChanged,
    /// The resolved credential's stable actor differs from the one the
    /// action was authorised under.
    ActorChanged,
    /// The requested action is not currently a capability.
    DecisionUnavailable,
}

/// The identity one action is authorised under, compared again immediately
/// before its provider request. It holds the credential fingerprint's
/// one-way digest and the provider's stable actor id, never a credential, and
/// it never leaves the service: no wire type, event or log carries it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionAuthorisationStamp {
    /// The resolved credential's fingerprint digest, as 64 lowercase hex
    /// characters.
    pub fingerprint: String,
    /// The provider's stable authenticated actor id: GitHub's account node
    /// id, or BitBucket's account id or UUID.
    pub actor: String,
}

/// The five actions current state offers, each with its availability and,
/// when unavailable, the gate's own sentence. The gate is asked exactly as
/// an action would ask it, so a capability shown here is one an action may
/// act on.
pub(crate) fn current_capabilities(state: &CurrentState) -> Vec<ReviewCapability> {
    const NAMES: [ReviewCapabilityName; 5] = [
        ReviewCapabilityName::Comment,
        ReviewCapabilityName::Approve,
        ReviewCapabilityName::RequestChanges,
        ReviewCapabilityName::InlineComment,
        ReviewCapabilityName::Reply,
    ];
    NAMES
        .iter()
        .map(|&name| match authorise_action(state, &[name]) {
            Ok(_) => ReviewCapability {
                name,
                available: true,
                reason: None,
            },
            Err(reason) => ReviewCapability {
                name,
                available: false,
                reason: Some(worded(reason)),
            },
        })
        .collect()
}

/// What the windows read of one pull request's review actions: what the
/// current state permits, and the reason every action is blocked for when it
/// permits none (`pull-request-actions`: *Current State Authorises Every
/// Action*).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewActionState {
    /// The canonical pull-request reference.
    pub reference: PullRequestReference,
    /// The five provider-neutral capabilities current state reports.
    pub capabilities: Vec<ReviewCapability>,
    /// The structured reason commenting is currently blocked for, or `None`
    /// while the gate permits it.
    pub blocked_reason: Option<BlockedReason>,
}

// ------------------------------------------------------------ action notices

/// One review-action invalidation: an action took effect on the canonical
/// pull request, so every view of it is stale. It carries only the
/// reference, never prose or a credential-derived value. It rides a
/// broadcast of its own, mapped to its wire form by
/// `events::action_envelope` (`pull-request-actions`: *An Action Reaches
/// Every Review Surface*); the terminal subscribes to nothing here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionInvalidation {
    pub reference: PullRequestReference,
}

// ------------------------------------------------------- the authorisation gate
//
// The service assembles [`CurrentState`] and passes it to the two entry
// points below; the gate is deliberately a pure fn of that input, because
// every action runs through one call of it (`pull-request-actions`: *Current
// State Authorises Every Action*). None of it serialises: a resolved
// credential shows up only as its source and the fingerprint's one-way
// digest, exactly the facts an [`ActionAuthorisationStamp`] holds. The
// provider-facing facts enter as neutral vocabulary: both providers'
// snapshot handles assemble [`SnapshotContext`] from their own private
// identity contexts, so the gate stays free of provider names.

/// One freshly resolved credential's action-relevant facts: where it came
/// from and the digest spelling of its stable fingerprint. The service
/// resolves it durably — transaction recovery first, under the settings
/// lock — and never from a process-local shortcut.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedCredential {
    /// Where the credential resolved from. A resolution always carries one
    /// of [`CredentialSource::Environment`], [`CredentialSource::Secure`]
    /// or [`CredentialSource::Legacy`].
    pub source: CredentialSource,
    /// The credential fingerprint's digest, as 64 lowercase hex digits —
    /// the fingerprint spelling a stamp records.
    pub fingerprint: String,
}

impl ResolvedCredential {
    /// The crate's resolved credential context as these two facts. The
    /// context type is crate-internal, so this is the only way current
    /// state is assembled: no other spelling of a resolution enters the
    /// gate.
    pub(crate) fn from_context(context: &ResolvedCredentialContext) -> Self {
        Self {
            source: context.source(),
            fingerprint: context.fingerprint().action_digest(),
        }
    }
}

/// Everything one authorisation-boundary call sees of current state, which
/// the service assembles and holds no lock while the gate reads it:
/// freshly resolved credential, the provider's enabled flag and snapshot's
/// identity context, and the cached detail's commits under that
/// fingerprint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CurrentState {
    /// The resolution this boundary starts from.
    pub resolved: Option<ResolvedCredential>,
    /// Whether the provider is enabled at this instant. Disabled providers
    /// keep no current snapshot, so both answers deny.
    pub enabled: bool,
    /// The provider snapshot's identity context, with the row the canonical
    /// reference names. `None` when the snapshot is stale or read under no
    /// credential: no current state lists anything.
    pub snapshot: Option<SnapshotContext>,
    /// The cached detail's head and base commits, when the cache still
    /// holds a detail read under the current credential generation and
    /// fingerprint. `detailRequired` blocks every boundary this gap
    /// reaches.
    pub commits: Option<CommitBasis>,
}

/// One provider snapshot's identity context, assembled by the provider
/// module so the gate derives every capability from it provider-neutrally.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotContext {
    /// The fingerprint digest the current rows were read under. One read
    /// under an earlier credential can never combine with the replacement
    /// credential's actor: the gate refuses it as `credentialChanged`.
    pub fingerprint: String,
    /// The snapshot's stable authenticated actor id — GitHub's viewer node
    /// id, BitBucket's account uuid or account id. `None` fails closed,
    /// per provider: no row of this snapshot is actionable.
    pub actor: Option<String>,
    /// The row the canonical reference names, as the snapshot lists it:
    /// `None` when nothing lists the pull request, and [`SnapshotRow`]
    /// when it is listed — trusted or not.
    pub row: Option<SnapshotRow>,
}

/// A listed row's trust in the snapshot that listed it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SnapshotRow {
    /// The row carries every trusted remote identifier its provider needs
    /// to act on it.
    Trusted {
        provenance: RowProvenance,
        /// The row author's stable id, when the provider carries one.
        author: Option<String>,
    },
    /// The row is listed, but its provider's trusted remote identifiers are
    /// not established for it: readable, and actionable by nothing.
    Untrusted,
}

/// Whether a listed row is open to review by the actor, or is the actor's
/// own authorship — the fold-in of the decision rules' self-review limits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowProvenance {
    /// Open for review; the row's author is known and comparable.
    ReviewRequested,
    /// Authored by the credential's own account: comment only.
    Authored,
}

/// What a granted action carries: the stamp of the identity it was
/// authorised under, and the commits the cached detail holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthorisationGranted {
    /// The identity current state supplied, which the action's request is
    /// cleared against again.
    pub stamp: ActionAuthorisationStamp,
    /// The cached detail's commits; `None` only for a request's clearance,
    /// which asserts nothing about commits.
    pub basis: Option<CommitBasis>,
}

/// One action's boundary: everything must be current, and the wanted actions
/// must be the current capabilities. The stamp is derived from this very
/// resolution and the snapshot's stable actor, and the granted basis is the
/// cached detail's.
pub fn authorise_action(
    state: &CurrentState,
    wanted: &[ReviewCapabilityName],
) -> Result<AuthorisationGranted, BlockedReason> {
    let (fingerprint, snapshot, row) = listed(state)?;
    let basis = state.commits.clone().ok_or(BlockedReason::DetailRequired)?;
    let stamp = ActionAuthorisationStamp {
        fingerprint,
        actor: snapshot
            .actor
            .clone()
            .ok_or(BlockedReason::DecisionUnavailable)?,
    };
    let SnapshotRow::Trusted { provenance, author } = row else {
        return Err(BlockedReason::DecisionUnavailable);
    };
    // Whether this row is the actor's own authorship: an authored row
    // always is, and a review-requested row whose author cannot be proved
    // to be someone else runs the same comment-only rules rather than
    // letting an approval slip past unverified.
    let own = match provenance {
        RowProvenance::Authored => true,
        RowProvenance::ReviewRequested => match author.as_deref() {
            None => true,
            Some(author) => author == stamp.actor.as_str(),
        },
    };
    for name in wanted {
        match name {
            ReviewCapabilityName::Approve | ReviewCapabilityName::RequestChanges => {
                if own {
                    return Err(BlockedReason::DecisionUnavailable);
                }
            }
            // Commentary records no decision: an own-authorship row offers
            // it all the same.
            ReviewCapabilityName::Comment
            | ReviewCapabilityName::InlineComment
            | ReviewCapabilityName::Reply => {}
        }
    }
    Ok(AuthorisationGranted {
        stamp,
        basis: Some(basis),
    })
}

/// One provider request's immediate clearance: identity only. The action's
/// gate already asserted commits and capabilities, and the provider protocol
/// checks commits itself wherever it must; this is what every request
/// repeats, the bare forbiddances that must never slip past: a fresh
/// environment/secure resolution, the enabled flag, the current snapshot read
/// under that fingerprint, a listed row, and the stamp's fingerprint and
/// actor.
pub fn authorise_request(
    state: &CurrentState,
    stamp: &ActionAuthorisationStamp,
) -> Result<AuthorisationGranted, BlockedReason> {
    let (fingerprint, snapshot, _) = listed(state)?;
    if stamp.fingerprint != fingerprint {
        return Err(BlockedReason::CredentialChanged);
    }
    if snapshot.actor.as_deref() != Some(stamp.actor.as_str()) {
        return Err(BlockedReason::ActorChanged);
    }
    Ok(AuthorisationGranted {
        stamp: stamp.clone(),
        basis: None,
    })
}

/// The checks both boundaries share, answering the resolution's fingerprint,
/// the current snapshot and the row the reference names in it.
fn listed(state: &CurrentState) -> Result<(String, &SnapshotContext, &SnapshotRow), BlockedReason> {
    // 1. A fresh resolution must yield an environment or secure-store
    //    credential. A legacy plaintext credential keeps reads working but
    //    authorises no review write, and nothing resolved is nothing to
    //    authorise with; this outranks every other failure, whatever other
    //    state has gone stale meanwhile.
    let resolved = state
        .resolved
        .as_ref()
        .filter(|resolved| {
            matches!(
                resolved.source,
                CredentialSource::Environment | CredentialSource::Secure
            )
        })
        .ok_or(BlockedReason::LegacyCredential)?;

    // 2. The provider must be enabled, with a snapshot whose current rows
    //    were read under this same fingerprint. A snapshot read under an
    //    earlier credential is not current and never combines with the
    //    replacement credential's actor; `None` (stale, or read under no
    //    credential) lists nothing.
    let snapshot = state
        .snapshot
        .as_ref()
        .filter(|_| state.enabled)
        .ok_or(BlockedReason::NotListed)?;
    if snapshot.fingerprint != resolved.fingerprint {
        return Err(BlockedReason::CredentialChanged);
    }

    // 3. The pull request must still be listed in that snapshot.
    let row = snapshot.row.as_ref().ok_or(BlockedReason::NotListed)?;
    Ok((resolved.fingerprint.clone(), snapshot, row))
}

#[cfg(test)]
mod authorisation_tests {
    use super::*;
    use crate::credential_store::{BitbucketCredential, GithubCredential};

    /// A stable author id different from the actor every fixture acts as.
    const OTHER_AUTHOR: &str = "U_author9";

    fn github_resolved(token: &str) -> ResolvedCredential {
        ResolvedCredential::from_context(
            &GithubCredential::new(token.to_string(), CredentialSource::Secure)
                .context()
                .clone(),
        )
    }

    fn github_resolved_legacy() -> ResolvedCredential {
        ResolvedCredential::from_context(
            &GithubCredential::new(String::from("tok-plain"), CredentialSource::Legacy)
                .context()
                .clone(),
        )
    }

    fn bitbucket_resolved(username: &str, token: &str) -> ResolvedCredential {
        ResolvedCredential::from_context(
            &BitbucketCredential::new(
                username.to_string(),
                token.to_string(),
                CredentialSource::Secure,
            )
            .context()
            .clone(),
        )
    }

    fn basis() -> CommitBasis {
        CommitBasis {
            head: "c".repeat(40),
            base: "b".repeat(40),
        }
    }

    fn state(
        resolved: Option<ResolvedCredential>,
        snapshot: Option<SnapshotContext>,
        commits: Option<CommitBasis>,
    ) -> CurrentState {
        CurrentState {
            resolved,
            enabled: true,
            snapshot,
            commits,
        }
    }

    /// A current snapshot freshly read under `resolved`: one stable actor,
    /// and `row` as listed for the canonical reference.
    fn current_snapshot(
        resolved: &ResolvedCredential,
        actor: Option<&str>,
        row: Option<SnapshotRow>,
    ) -> SnapshotContext {
        SnapshotContext {
            fingerprint: resolved.fingerprint.clone(),
            actor: actor.map(str::to_string),
            row,
        }
    }

    fn trusted_review_requested(author: Option<&str>) -> SnapshotRow {
        SnapshotRow::Trusted {
            provenance: RowProvenance::ReviewRequested,
            author: author.map(str::to_string),
        }
    }

    fn stamp_of(resolved: &ResolvedCredential, actor: &str) -> ActionAuthorisationStamp {
        ActionAuthorisationStamp {
            fingerprint: resolved.fingerprint.clone(),
            actor: actor.to_string(),
        }
    }

    /// Everything current: a secure credential, an enabled provider, a
    /// snapshot read under it with a trusted review-requested row by
    /// another author, and cached commits.
    fn all_current(
        token: &str,
        actor: &str,
        author: Option<&str>,
    ) -> (ResolvedCredential, CurrentState) {
        let resolved = github_resolved(token);
        let snapshot = current_snapshot(
            &resolved,
            Some(actor),
            Some(trusted_review_requested(author)),
        );
        (
            resolved.clone(),
            state(Some(resolved), Some(snapshot), Some(basis())),
        )
    }

    const COMMENT: [ReviewCapabilityName; 1] = [ReviewCapabilityName::Comment];
    const CONTENT: [ReviewCapabilityName; 3] = [
        ReviewCapabilityName::Comment,
        ReviewCapabilityName::InlineComment,
        ReviewCapabilityName::Reply,
    ];
    const APPROVE: [ReviewCapabilityName; 1] = [ReviewCapabilityName::Approve];

    #[test]
    fn creation_is_authorised_with_current_state_and_derives_a_new_stamp() {
        let (_, current) = all_current("tok-1", "U_viewer1", Some(OTHER_AUTHOR));
        let granted = authorise_action(&current, &CONTENT).unwrap();
        assert_eq!(granted.stamp.actor, "U_viewer1".to_string());
        assert_eq!(
            granted.stamp.fingerprint,
            github_resolved("tok-1").fingerprint
        );
        assert_eq!(granted.stamp.fingerprint.len(), 64);
        assert!(
            granted.stamp.fingerprint.chars().all(|character| {
                character.is_ascii_digit() || ('a'..='f').contains(&character)
            }),
            "the digest spelling a stamp persists is 64 lowercase hex digits"
        );
        assert_eq!(granted.basis, Some(basis()));
    }

    #[test]
    fn a_legacy_credential_reads_but_never_authorises() {
        let legacy = github_resolved_legacy();
        let current = state(
            Some(legacy),
            Some(SnapshotContext {
                fingerprint: "a".repeat(64),
                actor: Some("U_viewer1".to_string()),
                row: Some(trusted_review_requested(Some(OTHER_AUTHOR))),
            }),
            Some(basis()),
        );
        assert_eq!(
            authorise_action(&current, &COMMENT),
            Err(BlockedReason::LegacyCredential)
        );
    }

    #[test]
    fn no_resolved_credential_cannot_authorise_either() {
        let current = state(None, None, None);
        assert_eq!(
            authorise_request(&current, &stamp_of(&github_resolved("tok-1"), "U_viewer1")),
            Err(BlockedReason::LegacyCredential)
        );
    }

    #[test]
    fn a_disabled_provider_or_missing_snapshot_lists_nothing() {
        let (_, current) = all_current("tok-1", "U_viewer1", Some(OTHER_AUTHOR));
        let mut disabled = current.clone();
        disabled.enabled = false;
        assert_eq!(
            authorise_action(&disabled, &COMMENT),
            Err(BlockedReason::NotListed)
        );
        let mut snapshot_gone = current.clone();
        snapshot_gone.snapshot = None;
        assert_eq!(
            authorise_action(&snapshot_gone, &COMMENT),
            Err(BlockedReason::NotListed)
        );
    }

    #[test]
    fn a_snapshot_read_under_a_former_credential_is_not_fresh_state() {
        let resolved = github_resolved("tok-2");
        let mut former = current_snapshot(
            &resolved,
            Some("U_viewer1"),
            Some(trusted_review_requested(Some(OTHER_AUTHOR))),
        );
        former.fingerprint = github_resolved("tok-1").fingerprint;
        let current = state(Some(resolved), Some(former), Some(basis()));
        // Neither a creation...
        assert_eq!(
            authorise_action(&current, &COMMENT),
            Err(BlockedReason::CredentialChanged)
        );
        // ...nor a fenced boundary: the old snapshot cannot stamp a new
        // credential in.
        assert_eq!(
            authorise_request(&current, &stamp_of(&github_resolved("tok-1"), "U_viewer1")),
            Err(BlockedReason::CredentialChanged)
        );
    }

    #[test]
    fn a_pull_request_off_the_current_snapshot_lists_nothing() {
        let resolved = github_resolved("tok-1");
        let snapshot = current_snapshot(&resolved, Some("U_viewer1"), None);
        let current = state(Some(resolved), Some(snapshot), Some(basis()));
        assert_eq!(
            authorise_action(&current, &COMMENT),
            Err(BlockedReason::NotListed)
        );
    }

    #[test]
    fn a_listed_row_without_trusted_ids_has_no_capability() {
        let resolved = github_resolved("tok-1");
        let snapshot = current_snapshot(&resolved, Some("U_viewer1"), Some(SnapshotRow::Untrusted));
        let current = state(Some(resolved), Some(snapshot), Some(basis()));
        assert_eq!(
            authorise_action(&current, &COMMENT),
            Err(BlockedReason::DecisionUnavailable)
        );
    }

    #[test]
    fn no_current_detail_establishes_no_commits() {
        let (_, current) = all_current("tok-1", "U_viewer1", Some(OTHER_AUTHOR));
        let mut commitless = current;
        commitless.commits = None;
        assert_eq!(
            authorise_action(&commitless, &COMMENT),
            Err(BlockedReason::DetailRequired)
        );
    }

    #[test]
    fn a_snapshot_without_a_stable_actor_fences_the_stamp_and_offers_nothing() {
        let resolved = github_resolved("tok-1");
        let snapshot = current_snapshot(
            &resolved,
            None,
            Some(trusted_review_requested(Some(OTHER_AUTHOR))),
        );
        let current = state(Some(resolved), Some(snapshot), Some(basis()));
        // Fenced: the snapshot names no actor the recorded stamp could
        // verify.
        assert_eq!(
            authorise_request(&current, &stamp_of(&github_resolved("tok-1"), "U_viewer1")),
            Err(BlockedReason::ActorChanged)
        );
        // Creation: nothing derives a stamp from.
        assert_eq!(
            authorise_action(&current, &COMMENT),
            Err(BlockedReason::DecisionUnavailable)
        );
    }

    #[test]
    fn own_authorship_never_offers_approve_or_request_changes() {
        for row in [
            SnapshotRow::Trusted {
                provenance: RowProvenance::Authored,
                author: None,
            },
            SnapshotRow::Untrusted,
            trusted_review_requested(Some("U_viewer1")),
        ] {
            let resolved = github_resolved("tok-1");
            let snapshot = current_snapshot(&resolved, Some("U_viewer1"), Some(row));
            let current = state(Some(resolved), Some(snapshot), Some(basis()));
            assert_eq!(
                authorise_action(&current, &APPROVE),
                Err(BlockedReason::DecisionUnavailable),
                "an own or unverifiable row cannot be approved"
            );
        }
    }

    #[test]
    fn another_authors_review_requested_row_offers_every_decision() {
        let (_, current) = all_current("tok-1", "U_viewer1", Some(OTHER_AUTHOR));
        for wanted in [&COMMENT[..], &APPROVE[..], &CONTENT[..]] {
            let granted = authorise_action(&current, wanted).unwrap();
            assert_eq!(granted.stamp.actor, "U_viewer1".to_string());
        }
    }

    /// Action state lists all five actions, each exactly as the gate answers
    /// it: what an own pull request cannot do carries the gate's sentence,
    /// and what it can carries none.
    #[test]
    fn current_capabilities_list_every_action_as_the_gate_answers_it() {
        let resolved = github_resolved("tok-1");
        let snapshot = current_snapshot(
            &resolved,
            Some("U_viewer1"),
            Some(trusted_review_requested(Some("U_viewer1"))),
        );
        let own = state(Some(resolved), Some(snapshot), Some(basis()));
        let unavailable =
            Some("this decision is not offered by the provider's current capability".to_string());
        let offered = |name| ReviewCapability {
            name,
            available: true,
            reason: None,
        };
        assert_eq!(
            current_capabilities(&own),
            vec![
                offered(ReviewCapabilityName::Comment),
                ReviewCapability {
                    name: ReviewCapabilityName::Approve,
                    available: false,
                    reason: unavailable.clone(),
                },
                ReviewCapability {
                    name: ReviewCapabilityName::RequestChanges,
                    available: false,
                    reason: unavailable,
                },
                offered(ReviewCapabilityName::InlineComment),
                offered(ReviewCapabilityName::Reply),
            ]
        );
    }

    #[test]
    fn an_unprovably_foreign_author_runs_comment_only() {
        let (_, current) = all_current("tok-1", "U_viewer1", None);
        assert_eq!(
            authorise_action(&current, &COMMENT).unwrap().basis,
            Some(basis())
        );
        assert_eq!(
            authorise_action(&current, &APPROVE),
            Err(BlockedReason::DecisionUnavailable)
        );
    }

    #[test]
    fn bitbucket_identifies_the_same_neutral_capacity() {
        // BitBucket lists the actor's own authored rows: comment only, never
        // an approval — the neutral gate derives it from the assembled
        // provenance, not from a provider name.
        let resolved = bitbucket_resolved("ada", "tok-bb-1");
        let snapshot = current_snapshot(
            &resolved,
            Some("bb-uuid-1"),
            Some(SnapshotRow::Trusted {
                provenance: RowProvenance::Authored,
                author: None,
            }),
        );
        let current = state(Some(resolved), Some(snapshot), Some(basis()));
        assert_eq!(
            authorise_action(&current, &COMMENT).unwrap().basis,
            Some(basis())
        );
        assert_eq!(
            authorise_action(&current, &APPROVE),
            Err(BlockedReason::DecisionUnavailable)
        );
        assert_eq!(
            authorise_action(&current, &[ReviewCapabilityName::RequestChanges]),
            Err(BlockedReason::DecisionUnavailable)
        );
    }

    #[test]
    fn a_request_clearance_needs_only_listed_identity() {
        let (_, current) = all_current("tok-1", "U_viewer1", Some(OTHER_AUTHOR));
        let stamp = stamp_of(&github_resolved("tok-1"), "U_viewer1");
        assert_eq!(
            authorise_request(&current, &stamp).unwrap(),
            AuthorisationGranted { stamp, basis: None }
        );

        // It asserts nothing about commits or capabilities: those were
        // decided when the action was authorised.
        let mut raced = current;
        raced.commits = None;
        assert_eq!(
            authorise_request(&raced, &stamp_of(&github_resolved("tok-1"), "U_viewer1")).unwrap(),
            AuthorisationGranted {
                stamp: stamp_of(&github_resolved("tok-1"), "U_viewer1"),
                basis: None,
            }
        );
        let untrusted = {
            let resolved = github_resolved("tok-1");
            let snapshot =
                current_snapshot(&resolved, Some("U_viewer1"), Some(SnapshotRow::Untrusted));
            state(Some(resolved.clone()), Some(snapshot), Some(basis()))
        };
        assert_eq!(
            authorise_request(
                &untrusted,
                &stamp_of(&github_resolved("tok-1"), "U_viewer1")
            )
            .unwrap(),
            AuthorisationGranted {
                stamp: stamp_of(&github_resolved("tok-1"), "U_viewer1"),
                basis: None,
            }
        );
    }

    #[test]
    fn a_request_clearance_still_asserts_listed_identity() {
        let (_, current) = all_current("tok-1", "U_viewer1", Some(OTHER_AUTHOR));
        let stamp = stamp_of(&github_resolved("tok-1"), "U_viewer1");
        // Row absent: not listed, whatever else is current.
        let resolved = github_resolved("tok-1");
        let snapshot = current_snapshot(&resolved, Some("U_viewer1"), None);
        let unlisted = state(Some(resolved.clone()), Some(snapshot), Some(basis()));
        assert_eq!(
            authorise_request(&unlisted, &stamp),
            Err(BlockedReason::NotListed)
        );
        // A replaced credential, even for the same actor: fenced.
        assert_eq!(
            authorise_request(&current, &stamp_of(&github_resolved("tok-2"), "U_viewer1")),
            Err(BlockedReason::CredentialChanged)
        );
        // Actor changed: fenced.
        let mut changed = current.clone();
        changed
            .snapshot
            .as_mut()
            .expect("current carries a snapshot")
            .actor = Some("U_viewer2".to_string());
        assert_eq!(
            authorise_request(&changed, &stamp),
            Err(BlockedReason::ActorChanged)
        );
        // Disabled: nothing is listed, whatever the rows were.
        let mut disabled = current.clone();
        disabled.enabled = false;
        assert_eq!(
            authorise_request(&disabled, &stamp),
            Err(BlockedReason::NotListed)
        );
        // And nothing resolved authorises nothing.
        assert_eq!(
            authorise_request(&state(None, None, None), &stamp),
            Err(BlockedReason::LegacyCredential)
        );
    }

    #[test]
    fn legacy_refusal_outranks_every_lesser_block() {
        let legacy = github_resolved_legacy();
        let mut disabled = state(
            Some(legacy),
            Some(SnapshotContext {
                fingerprint: "a".repeat(64),
                actor: Some("U_viewer1".to_string()),
                row: Some(trusted_review_requested(Some(OTHER_AUTHOR))),
            }),
            Some(basis()),
        );
        disabled.enabled = false;
        assert_eq!(
            authorise_action(&disabled, &COMMENT),
            Err(BlockedReason::LegacyCredential)
        );
    }
}

// ---------------------------------------------------------------- anchors
//
// What an inline comment or a reply must name before anything is sent: a
// line, or a range of lines, the cached detail shows, or a thread it reports
// replyable.

/// The 30 KiB (30 × 1024 bytes) UTF-8 bound on a comment body
/// (`pull-request-actions`: *Review Comments Post at Once*).
pub(crate) const MAX_BODY_BYTES: usize = 30 * 1024;

/// Whether `path` names `file`'s current identity: its new path, or its old
/// path when deleted. A renamed file's old path is not its identity — only
/// the new one is (`pull-request-viewer`: *Changed Files in the
/// Pull-Request View*, keyed the same way).
fn file_identity(file: &DiffFile, path: &str) -> bool {
    file_path(file) == Some(path)
}

/// Whether the current file can show `side` line `line` — or, with a
/// `start_line`, every line of that side from it to `line` within one hunk,
/// the start strictly before the end — using the same content as
/// `PullRequestDetails::file`: eager hunks, budget-withheld hunks within the
/// per-file ceiling, or a kept file read. The budgeted wire detail stays
/// unchanged; unread patchless, binary and oversized files supply no anchor.
pub(crate) fn line_shown(
    detail: &PullRequestDetail,
    files: &[CachedFile],
    path: &str,
    side: DiffSide,
    start_line: Option<u32>,
    line: u32,
) -> bool {
    let first = start_line.unwrap_or(line);
    if start_line.is_some() && first >= line {
        return false;
    }
    let Some((index, file)) = detail
        .files
        .iter()
        .enumerate()
        .find(|(_, file)| file_identity(file, path))
    else {
        return false;
    };
    let hunks = match &file.content {
        DiffContent::Hunks { hunks } => Some(hunks),
        DiffContent::Withheld => files.get(index).and_then(|cached| {
            match (&cached.withheld, &cached.fetch, &cached.fetched) {
                (Some(hunks), _, _)
                    if cached.patch.map_or(0, |patch| patch.len) <= REQUESTED_FILE_BYTES_LIMIT =>
                {
                    Some(hunks)
                }
                (None, Some(_), Some(DiffContent::Hunks { hunks })) => Some(hunks),
                _ => None,
            }
        }),
        _ => None,
    };
    let Some(hunks) = hunks else { return false };
    // Each number is looked for in turn and the walk stops at the first one
    // the hunk lacks, so a range wider than the hunk ends within it.
    hunks.iter().any(|hunk| {
        (first..=line).all(|wanted| {
            hunk.lines.iter().any(|shown| {
                let number = match side {
                    DiffSide::Old => shown.old_no,
                    DiffSide::New => shown.new_no,
                };
                number == Some(wanted)
            })
        })
    })
}

/// Whether `target` names one thread the current detail reports replyable.
pub(crate) fn replyable_thread(detail: &PullRequestDetail, target: &str) -> bool {
    detail
        .threads
        .iter()
        .any(|thread| thread.id == *target && thread.replyable)
}

/// A blocked reason worded for the reviewer, one sentence a status view can
/// show without a Debug spelling.
pub(crate) fn worded(reason: BlockedReason) -> String {
    match reason {
        BlockedReason::NotListed => {
            "the pull request is no longer listed by its provider".to_string()
        }
        BlockedReason::DetailRequired => {
            "the pull request's detail has not been read under the current credential yet"
                .to_string()
        }
        BlockedReason::StaleCommits => {
            "the pull request's commits changed against the reviewed basis".to_string()
        }
        BlockedReason::LegacyCredential => {
            "only a legacy plaintext credential was found, which cannot authorise a review"
                .to_string()
        }
        BlockedReason::CredentialChanged => {
            "the credential changed since the review was authorised".to_string()
        }
        BlockedReason::ActorChanged => {
            "the authenticated actor changed since the review was authorised".to_string()
        }
        BlockedReason::DecisionUnavailable => {
            "this decision is not offered by the provider's current capability".to_string()
        }
    }
}

#[cfg(test)]
mod wording_tests {
    use super::*;

    /// Every blocked reason has its own sentence for the reviewer, exactly
    /// as a status view shows it.
    #[test]
    fn every_blocked_reason_is_worded_exactly() {
        for (reason, words) in [
            (
                BlockedReason::NotListed,
                "the pull request is no longer listed by its provider",
            ),
            (
                BlockedReason::DetailRequired,
                "the pull request's detail has not been read under the current credential yet",
            ),
            (
                BlockedReason::StaleCommits,
                "the pull request's commits changed against the reviewed basis",
            ),
            (
                BlockedReason::LegacyCredential,
                "only a legacy plaintext credential was found, which cannot authorise a review",
            ),
            (
                BlockedReason::CredentialChanged,
                "the credential changed since the review was authorised",
            ),
            (
                BlockedReason::ActorChanged,
                "the authenticated actor changed since the review was authorised",
            ),
            (
                BlockedReason::DecisionUnavailable,
                "this decision is not offered by the provider's current capability",
            ),
        ] {
            assert_eq!(worded(reason), words, "{reason:?}");
        }
    }
}

#[cfg(test)]
mod anchor_tests {
    use super::*;
    use crate::events::PullRequestProvider;
    use crate::pull_request_detail::ReviewThread;
    use crate::pull_requests::PullRequestSummary;

    /// A detail with one replyable thread, `PRRT_1`, and no changed file.
    fn detail() -> PullRequestDetail {
        PullRequestDetail {
            reference: PullRequestReference {
                provider: PullRequestProvider::Github,
                owner: "acme".to_string(),
                repo: "api".to_string(),
                number: 7,
            },
            row: PullRequestSummary {
                id: 7,
                title: "PR 7".to_string(),
                repo_full_name: "acme/api".to_string(),
                source_branch: "feature".to_string(),
                destination_branch: "main".to_string(),
                url: "https://github.com/acme/api/pull/7".to_string(),
                draft: false,
                updated_at_unix: 1_700_000_000,
                review: None,
                open_tasks: 0,
                author: None,
                checks: None,
                conflicting: false,
                unresolved_threads: 1,
                source_repo_full_name: "acme/api".to_string(),
                head_commit: None,
                commits: None,
                comments: None,
            },
            head_branch: "feature".to_string(),
            base_branch: "main".to_string(),
            head_commit: "head".to_string(),
            base_commit: "base".to_string(),
            author: None,
            description: String::new(),
            conversation: Vec::new(),
            checks: Vec::new(),
            threads: vec![ReviewThread {
                id: "PRRT_1".to_string(),
                path: "src/api.ts".to_string(),
                side: DiffSide::New,
                line: Some(3),
                start_side: None,
                start_line: None,
                original_line: None,
                original_start_line: None,
                resolved: false,
                outdated: false,
                replyable: true,
                comments: Vec::new(),
            }],
            files: Vec::new(),
            unlisted_files: 0,
            read_at_unix: 1_700_000_000,
            no_longer_listed: false,
            state: crate::pull_request_detail::PullRequestState::Open,
            reviewers: Vec::new(),
            awaited_reviewers: Vec::new(),
            awaited_teams: 0,
            omitted_comments: 0,
            omitted_threads: 0,
            provider_viewed: Vec::new(),
        }
    }

    /// A range is shown only when every line of its side from its start to
    /// its end is in one hunk, and its start comes strictly first.
    #[test]
    fn a_range_must_lie_within_one_hunk_of_its_side() {
        use openspec_core::diff::parse_hunks;

        let path = "src/range.rs";
        let mut hunks = parse_hunks(b"@@ -1,3 +1,4 @@\n a\n-b\n+B\n+C\n c\n");
        hunks.extend(parse_hunks(b"@@ -20,2 +21,2 @@\n x\n y\n"));
        let mut detail = detail();
        detail.files = vec![DiffFile {
            old_path: Some(path.to_string()),
            new_path: Some(path.to_string()),
            old_mode: None,
            new_mode: None,
            status: openspec_core::FileStatus::Modified,
            additions: Some(2),
            deletions: Some(1),
            content: DiffContent::Hunks { hunks },
        }];
        let shown = |side, start, line| line_shown(&detail, &[], path, side, start, line);
        assert!(shown(DiffSide::New, Some(1), 4), "the whole first hunk");
        assert!(shown(DiffSide::New, Some(2), 3), "the two added lines");
        assert!(
            shown(DiffSide::Old, Some(1), 3),
            "the old side of the first hunk"
        );
        assert!(shown(DiffSide::New, Some(21), 22), "the second hunk");
        assert!(!shown(DiffSide::New, Some(4), 21), "across two hunks");
        assert!(
            !shown(DiffSide::New, Some(3), 3),
            "a start that is not before the end"
        );
        assert!(!shown(DiffSide::New, Some(4), 3), "a start after the end");
        assert!(!shown(DiffSide::Old, Some(1), 4), "past the old side");
        assert!(shown(DiffSide::New, None, 4), "one line");
    }

    #[test]
    fn cached_inline_anchors_obey_the_preview_ceiling_and_side() {
        use crate::pull_request_detail::{FetchPaths, PatchDigest};
        use openspec_core::diff::parse_hunks;

        let path = "src/large.rs";
        let hunks = parse_hunks(b"@@ -9 +10 @@\n-old\n+new\n");
        let mut detail = detail();
        detail.files = vec![DiffFile {
            old_path: Some(path.to_string()),
            new_path: Some(path.to_string()),
            old_mode: None,
            new_mode: None,
            status: openspec_core::FileStatus::Modified,
            additions: Some(1),
            deletions: Some(1),
            content: DiffContent::Withheld,
        }];
        // Every cached source must supply the exact line on the exact side.
        let check = |cached: CachedFile, expected: bool| {
            let files = [cached];
            assert_eq!(
                line_shown(&detail, &files, path, DiffSide::Old, None, 9),
                expected
            );
            assert_eq!(
                line_shown(&detail, &files, path, DiffSide::New, None, 10),
                expected
            );
            assert!(!line_shown(&detail, &files, path, DiffSide::New, None, 9));
            assert!(!line_shown(&detail, &files, path, DiffSide::Old, None, 10));
            assert!(!line_shown(
                &detail,
                &files,
                "other.rs",
                DiffSide::New,
                None,
                10
            ));
        };
        for len in [
            0,
            REQUESTED_FILE_BYTES_LIMIT,
            REQUESTED_FILE_BYTES_LIMIT + 1,
        ] {
            check(
                CachedFile {
                    withheld: Some(hunks.clone()),
                    patch: Some(PatchDigest {
                        len,
                        sha256: [0; 32],
                    }),
                    ..Default::default()
                },
                len <= REQUESTED_FILE_BYTES_LIMIT,
            );
        }
        check(
            CachedFile {
                withheld: Some(hunks.clone()),
                ..Default::default()
            },
            true,
        );
        check(CachedFile::default(), false);
        let fetch = Some(FetchPaths {
            old: Some(path.to_string()),
            new: Some(path.to_string()),
        });
        for content in [
            DiffContent::Withheld,
            DiffContent::TooLarge,
            DiffContent::Binary,
            DiffContent::Hunks { hunks: Vec::new() },
            DiffContent::Hunks {
                hunks: hunks.clone(),
            },
        ] {
            let expected = matches!(&content, DiffContent::Hunks { hunks } if !hunks.is_empty());
            check(
                CachedFile {
                    fetch: fetch.clone(),
                    fetched: Some(content),
                    ..Default::default()
                },
                expected,
            );
        }
        check(
            CachedFile {
                fetch,
                fetched: None,
                ..Default::default()
            },
            false,
        );
        assert!(!line_shown(&detail, &[], path, DiffSide::New, None, 10));
    }

    #[test]
    fn a_reply_names_a_thread_the_detail_reports_replyable() {
        let mut detail = detail();
        assert!(replyable_thread(&detail, "PRRT_1"));
        assert!(!replyable_thread(&detail, "PRRT_gone"));
        detail.threads[0].replyable = false;
        assert!(!replyable_thread(&detail, "PRRT_1"));
    }

    /// A file the detail reports binary or too large shows no line,
    /// whatever a cached read of it holds.
    #[test]
    fn a_binary_or_oversized_file_shows_no_line() {
        use openspec_core::diff::parse_hunks;

        let path = "src/large.rs";
        let hunks = parse_hunks(b"@@ -9 +10 @@\n-old\n+new\n");
        let cached = [CachedFile {
            withheld: Some(hunks.clone()),
            ..Default::default()
        }];
        let shown = |content: DiffContent| {
            let mut detail = detail();
            detail.files = vec![DiffFile {
                old_path: Some(path.to_string()),
                new_path: Some(path.to_string()),
                old_mode: None,
                new_mode: None,
                status: openspec_core::FileStatus::Modified,
                additions: Some(1),
                deletions: Some(1),
                content,
            }];
            line_shown(&detail, &cached, path, DiffSide::New, None, 10)
        };
        assert!(!shown(DiffContent::Binary));
        assert!(!shown(DiffContent::TooLarge));
        // The same line of the same cached hunks is shown for a withheld
        // file, and for one whose hunks the detail carries.
        assert!(shown(DiffContent::Withheld));
        assert!(shown(DiffContent::Hunks { hunks }));
    }
}
