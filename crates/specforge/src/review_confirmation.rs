//! The desktop's submission of one review (`pull-request-actions`: *A
//! Submission Freezes One Exact Draft Revision*).
//!
//! The service freezes one exact draft revision as a private [`ReviewFreeze`]
//! — a Rust-only value that never crosses IPC — and this module hands that
//! value straight back to the service, which re-authorises current state,
//! re-checks that the frozen draft UUID is still current, and atomically
//! persists the operation before its first write; those rules live in
//! `AppService` and are tested there. The reviewer's press of Submit in the
//! Finish-review sheet is the decision: no operating-system prompt asks it
//! again. The browser skin still asks in the page against a freeze the web
//! server holds itself (`crates/specforge-web/src/review.rs`).

use openspec_app::review_actions::{DraftMutationRefusal, NativeConfirmation, ReviewFreeze};
use openspec_app::{AppService, PullRequestReference};
use serde::Serialize;

/// What the submission command answers: `Accepted`, once the operation was
/// durably persisted and its run began (it may have submitted or paused).
/// The frontend's `ReviewConfirmationOutcome` also spells `"cancelled"`,
/// which only the browser's in-page question produces, in TypeScript.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ReviewConfirmationOutcome {
    Accepted,
}

/// The service operations the confirmation sequence needs. [`AppService`] is
/// the only production implementation; the tests below substitute one that
/// models the durable facts the shell must respect without a live provider.
pub(crate) trait ReviewActions {
    /// The private frozen revision acceptance must hand back unchanged.
    type Frozen;

    /// Validate and freeze `expected_revision`, returning the non-secret
    /// summary (unused here) and the private frozen value.
    fn freeze(
        &self,
        reference: &PullRequestReference,
        expected_revision: u64,
    ) -> Result<(NativeConfirmation, Self::Frozen), DraftMutationRefusal>;

    /// Accept the frozen value exactly once and start its operation.
    fn submit(&self, frozen: Self::Frozen) -> Result<(), DraftMutationRefusal>;
}

impl ReviewActions for AppService {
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

/// Freeze one draft revision and submit exactly that freeze. A freeze
/// refusal sends nothing; acceptance passes exactly the value `freeze`
/// returned — never a re-read or a newer revision.
pub(crate) fn freeze_and_submit<A: ReviewActions>(
    actions: &A,
    reference: &PullRequestReference,
    expected_revision: u64,
) -> Result<ReviewConfirmationOutcome, DraftMutationRefusal> {
    let (_, frozen) = actions.freeze(reference, expected_revision)?;
    actions.submit(frozen)?;
    Ok(ReviewConfirmationOutcome::Accepted)
}

#[cfg(test)]
mod tests {
    use super::*;
    use openspec_app::events::PullRequestProvider;
    use openspec_app::review_actions::{CommitBasis, DraftItem, ReviewDecision, ReviewDraft};
    use std::cell::RefCell;

    fn reference() -> PullRequestReference {
        PullRequestReference {
            provider: PullRequestProvider::Github,
            owner: "acme".to_string(),
            repo: "api".to_string(),
            number: 7,
        }
    }

    /// The confirmation summary a frozen revision 12 would carry.
    fn confirmation(revision: u64) -> NativeConfirmation {
        NativeConfirmation {
            reference: reference(),
            decision: ReviewDecision::RequestChanges,
            summary_present: true,
            inline_comments: 2,
            replies: 1,
            frozen_revision: revision,
        }
    }

    /// A current draft as a refusal's `staleRevision` carries it.
    fn draft(id: &str, revision: u64) -> ReviewDraft {
        ReviewDraft {
            id: id.to_string(),
            reference: reference(),
            revision,
            basis: CommitBasis {
                head: "head".to_string(),
                base: "base".to_string(),
            },
            decision: ReviewDecision::Comment,
            summary: String::new(),
            items: Vec::<DraftItem>::new(),
        }
    }

    /// The durable facts the shell sequence must respect, modelled without a
    /// live service: the current draft identity and revision, the operation
    /// journal (at most one operation per frozen revision) and the provider
    /// request count.
    #[derive(Default)]
    struct FakeActions {
        state: RefCell<FakeState>,
    }

    #[derive(Default)]
    struct FakeState {
        draft_id: String,
        revision: u64,
        /// One entry per accepted operation, naming its frozen revision.
        journal: Vec<u64>,
        /// One entry per provider run a persisted operation would start.
        requests: usize,
    }

    struct FakeFreeze {
        draft_id: String,
        revision: u64,
    }

    impl FakeActions {
        fn with_draft(revision: u64) -> Self {
            Self {
                state: RefCell::new(FakeState {
                    draft_id: "draft-1".to_string(),
                    revision,
                    ..FakeState::default()
                }),
            }
        }

        fn journal(&self) -> Vec<u64> {
            self.state.borrow().journal.clone()
        }

        fn requests(&self) -> usize {
            self.state.borrow().requests
        }
    }

    impl ReviewActions for FakeActions {
        type Frozen = FakeFreeze;

        fn freeze(
            &self,
            _reference: &PullRequestReference,
            expected_revision: u64,
        ) -> Result<(NativeConfirmation, FakeFreeze), DraftMutationRefusal> {
            let state = self.state.borrow();
            if state.revision != expected_revision {
                return Err(DraftMutationRefusal::StaleRevision {
                    current: Box::new(draft(&state.draft_id, state.revision)),
                });
            }
            Ok((
                confirmation(expected_revision),
                FakeFreeze {
                    draft_id: state.draft_id.clone(),
                    revision: expected_revision,
                },
            ))
        }

        fn submit(&self, frozen: FakeFreeze) -> Result<(), DraftMutationRefusal> {
            let mut state = self.state.borrow_mut();
            // Start over replaced the draft after the freeze.
            if state.draft_id != frozen.draft_id {
                return Err(DraftMutationRefusal::StaleRevision {
                    current: Box::new(draft(&state.draft_id, state.revision)),
                });
            }
            // One revision confirms into at most one operation.
            if state.journal.contains(&frozen.revision) {
                return Err(DraftMutationRefusal::OperationFinished);
            }
            state.journal.push(frozen.revision);
            state.requests += 1;
            Ok(())
        }
    }

    #[test]
    fn submitting_starts_exactly_the_frozen_revision() {
        let actions = FakeActions::with_draft(12);
        let outcome = freeze_and_submit(&actions, &reference(), 12).unwrap();
        assert_eq!(outcome, ReviewConfirmationOutcome::Accepted);
        assert_eq!(
            actions.journal(),
            [12],
            "the operation persists the revision that was frozen"
        );
        assert_eq!(actions.requests(), 1);
    }

    #[test]
    fn two_submissions_cannot_create_duplicate_operations() {
        let actions = FakeActions::with_draft(12);
        let first = freeze_and_submit(&actions, &reference(), 12);
        let second = freeze_and_submit(&actions, &reference(), 12);
        assert_eq!(first, Ok(ReviewConfirmationOutcome::Accepted));
        assert_eq!(second, Err(DraftMutationRefusal::OperationFinished));
        assert_eq!(actions.journal(), [12], "exactly one operation");
        assert_eq!(actions.requests(), 1, "exactly one provider run");
    }

    #[test]
    fn a_refused_freeze_sends_nothing() {
        let actions = FakeActions::with_draft(12);
        let outcome = freeze_and_submit(&actions, &reference(), 11);
        assert!(matches!(
            outcome,
            Err(DraftMutationRefusal::StaleRevision { .. })
        ));
        assert!(actions.journal().is_empty());
        assert_eq!(actions.requests(), 0);
    }

    /// The real service refuses a freeze with no current draft: nothing is
    /// persisted and nothing is sent.
    #[test]
    fn the_real_service_refuses_a_missing_draft() {
        let dir = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(dir.path().to_path_buf());
        let outcome = freeze_and_submit(&svc, &reference(), 1);
        assert_eq!(outcome, Err(DraftMutationRefusal::NoDraft));
    }

    /// The command's only new wire value stays paired with the frontend
    /// contract: the camel-case spelling in `src/types.ts` is what
    /// `serde(rename_all = "camelCase")` produces.
    #[test]
    fn the_confirmation_outcome_spelling_matches_typescript() {
        assert_eq!(
            serde_json::to_string(&ReviewConfirmationOutcome::Accepted).unwrap(),
            "\"accepted\""
        );
        let types = include_str!("../../../src/types.ts");
        assert!(
            types.contains("export type ReviewConfirmationOutcome = \"cancelled\" | \"accepted\""),
            "src/types.ts no longer pins the confirmation outcome"
        );
    }

    /// The desktop asks nothing between Submit and the operation: no dialog
    /// is built anywhere in this module's production half.
    #[test]
    fn the_desktop_shows_no_submission_dialog() {
        let source = include_str!("review_confirmation.rs");
        let production = source.split("mod tests").next().unwrap_or(source);
        assert!(!production.contains(".dialog()"));
        assert!(!production.contains("tauri_plugin_dialog"));
    }
}
