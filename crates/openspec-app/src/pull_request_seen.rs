//! The update badges' baselines (`spec-browser`: *Update Baselines Are Kept by
//! the Service*): how each pull request looked when the reader last saw it,
//! which is what a row is compared with to say that it is Updated
//! (`spec-browser`: *Pull-Request Update Badges*).
//!
//! They live in `pull-request-seen.json` in the shared configuration
//! directory, owned by `AppService` as the review progress is, and created by
//! the first write. The file is a JSON list of `[key, baseline]` pairs, oldest
//! first. Every call reads it afresh and every write replaces it atomically,
//! so a standalone `specforge-serve` beside the desktop app reads what the app
//! stored. A write holds `pull-request-seen.json.lock` from its read to its
//! replacement, against this process and any other, so neither loses a pair
//! the other stored meanwhile.
//!
//! A pull request listed for the first time is *seeded*: its pair is stored
//! only while the service holds none for its key, so a first observation
//! never replaces what a view that is showing the pull request acknowledged a
//! moment earlier, whichever of the two writes arrives first. A baseline the
//! tree fills in is *adopted*: stored only while the service still holds the
//! baseline it was made from, for the same reason.
//!
//! The service interprets neither part of a pair. What a key names and what a
//! baseline says are the frontend's (`src/pullRequestUpdates.ts`), which also
//! decides when a pull request has been seen. The service bounds them, keeps
//! their order and says what changed.

use std::io;
use std::path::PathBuf;

use openspec_core::config_file::{preserve_corrupt_config, read_if_present, write_atomic};
use serde::{Deserialize, Serialize};

use crate::file_lock::PathLock;

/// The longest key stored, in bytes. A key is `provider/owner/repo/number`.
pub const MAX_KEY_BYTES: usize = 512;
/// The longest baseline stored, in bytes.
pub const MAX_BASELINE_BYTES: usize = 256;
/// The most pairs stored. A write that would exceed it drops the oldest. Also
/// the most entries an update carries in any one of its lists: applying one
/// compares each entry with the pairs held, under the store's lock.
pub const MAX_PAIRS: usize = 2048;

/// A pull request's key and its baseline.
pub type SeenPair = (String, String);

/// A pull request's key, the baseline a new one was made from, and the new
/// one.
pub type SeenAdoption = (String, String, String);

/// What `update_pull_request_seen` is asked to do: keys to drop, pairs to
/// seed, each stored only while its key holds no baseline, baselines to
/// adopt, each stored only while its key still holds the baseline it was made
/// from, and pairs to set whatever is held. On the wire `{ "seed": [[key,
/// baseline]], "adopt": [[key, from, to]], "set": [[key, baseline]],
/// "remove": [key] }`, any list left out when empty.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PullRequestSeenUpdate {
    #[serde(default)]
    pub seed: Vec<SeenPair>,
    #[serde(default)]
    pub adopt: Vec<SeenAdoption>,
    #[serde(default)]
    pub set: Vec<SeenPair>,
    #[serde(default)]
    pub remove: Vec<String>,
}

/// What [`crate::events::EVENT_PULL_REQUEST_SEEN_CHANGED`] says an update
/// did: the pairs stored now that were not, a seed or an adoption that took
/// among them, and the keys stored no longer. On the wire `{ "set": [[key, baseline]],
/// "remove": [key] }`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PullRequestSeenChange {
    pub set: Vec<SeenPair>,
    pub remove: Vec<String>,
}

impl PullRequestSeenChange {
    /// Whether it sets nothing and removes nothing.
    pub fn is_empty(&self) -> bool {
        self.set.is_empty() && self.remove.is_empty()
    }
}

/// Refuses an update that carries a list, a key or a baseline out of bounds,
/// so that nothing of it is stored.
fn check(update: &PullRequestSeenUpdate) -> io::Result<()> {
    for entries in [
        update.seed.len(),
        update.adopt.len(),
        update.set.len(),
        update.remove.len(),
    ] {
        if entries > MAX_PAIRS {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("an update lists at most {MAX_PAIRS} entries of a kind"),
            ));
        }
    }
    let adopted = || update.adopt.iter();
    let keys = update.seed.iter().chain(&update.set).map(|(key, _)| key);
    for key in keys
        .chain(adopted().map(|(key, _, _)| key))
        .chain(&update.remove)
    {
        if key.is_empty() || key.len() > MAX_KEY_BYTES {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("a pull-request key is 1 to {MAX_KEY_BYTES} bytes"),
            ));
        }
    }
    let baselines = update.seed.iter().chain(&update.set).map(|(_, to)| to);
    for baseline in baselines
        .chain(adopted().map(|(_, from, _)| from))
        .chain(adopted().map(|(_, _, to)| to))
    {
        if baseline.len() > MAX_BASELINE_BYTES {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("a baseline is at most {MAX_BASELINE_BYTES} bytes"),
            ));
        }
    }
    Ok(())
}

/// `pairs` with `update` applied: the removals, then each seed whose key is
/// not held, then each adoption whose key holds the baseline it was made
/// from, then each set, an adopted or set key moving to the end, then the
/// oldest dropped down to [`MAX_PAIRS`].
fn apply(pairs: &[SeenPair], update: &PullRequestSeenUpdate) -> Vec<SeenPair> {
    let mut next: Vec<SeenPair> = pairs
        .iter()
        .filter(|(key, _)| !update.remove.contains(key))
        .cloned()
        .collect();
    for (key, baseline) in &update.seed {
        if !next.iter().any(|(stored, _)| stored == key) {
            next.push((key.clone(), baseline.clone()));
        }
    }
    for (key, from, to) in &update.adopt {
        let held = next.len();
        next.retain(|(stored, baseline)| stored != key || baseline != from);
        if next.len() < held {
            next.push((key.clone(), to.clone()));
        }
    }
    for (key, baseline) in &update.set {
        next.retain(|(stored, _)| stored != key);
        next.push((key.clone(), baseline.clone()));
    }
    let over = next.len().saturating_sub(MAX_PAIRS);
    next.drain(..over);
    next
}

/// What became of `before` to make `after`: the pairs stored now that were
/// not, and the keys stored no longer. A pair that only moved is neither.
fn difference(before: &[SeenPair], after: &[SeenPair]) -> PullRequestSeenChange {
    PullRequestSeenChange {
        set: after
            .iter()
            .filter(|pair| !before.contains(pair))
            .cloned()
            .collect(),
        remove: before
            .iter()
            .map(|(key, _)| key)
            .filter(|key| !after.iter().any(|(stored, _)| stored == *key))
            .cloned()
            .collect(),
    }
}

/// `pull-request-seen.json`, read afresh by every call and replaced
/// atomically by every write. `AppService` owns it and opens it in
/// `bootstrap`; nothing is read, and no lock file made, until a call asks.
#[derive(Debug)]
pub(crate) struct PullRequestSeenStore {
    path: PathBuf,
    /// `pull-request-seen.json.lock`, held across each read, change and
    /// write, so no two writes interleave: neither this process's own nor
    /// those of a second SpecForge on the same configuration directory.
    writing: PathLock,
}

impl PullRequestSeenStore {
    pub(crate) fn open(path: PathBuf) -> Self {
        let writing = PathLock::for_resource(&path);
        Self { path, writing }
    }

    /// The stored pairs, read from the file now: none when there is no file,
    /// and none when the file is not a list of pairs.
    pub(crate) fn pairs(&self) -> io::Result<Vec<SeenPair>> {
        Ok(self.read()?.unwrap_or_default())
    }

    /// Applies `update` to the pairs, read afresh, and returns what changed.
    /// The file is written only when something did. A file that is not a list
    /// of pairs is moved aside to a `.corrupt-<n>` sibling before it is
    /// replaced, as an unreadable review-progress store is; if it cannot be
    /// moved aside, the write is refused.
    ///
    /// The store's lock is held from the read to the write, so an update
    /// stored meanwhile by this process or another is applied to, never
    /// written over. An update that is refused takes no lock.
    ///
    /// `announce` is called with what changed, once it is stored and while
    /// the store's lock is still held, so announcements leave in the order
    /// the writes were stored. It is not called for an update that changes
    /// nothing, is refused or cannot be saved.
    pub(crate) fn update(
        &self,
        update: &PullRequestSeenUpdate,
        announce: impl FnOnce(&PullRequestSeenChange),
    ) -> io::Result<PullRequestSeenChange> {
        check(update)?;
        let _writing = self.writing.lock()?;
        let stored = self.read()?;
        let before = stored.as_deref().unwrap_or_default();
        let after = apply(before, update);
        let done = difference(before, &after);
        if done.is_empty() {
            return Ok(done);
        }
        if stored.is_none() {
            preserve_corrupt_config(&self.path).ok_or_else(|| {
                io::Error::other(format!(
                    "{} does not parse and could not be moved aside; SpecForge will not save over it",
                    self.path.display()
                ))
            })?;
        }
        write_atomic(&self.path, &serde_json::to_vec(&after)?)?;
        announce(&done);
        Ok(done)
    }

    /// The stored pairs: none when there is no file, and `None` when the file
    /// is not a JSON list of pairs.
    fn read(&self) -> io::Result<Option<Vec<SeenPair>>> {
        Ok(match read_if_present(&self.path)? {
            Some(raw) => serde_json::from_slice(&raw).ok(),
            None => Some(Vec::new()),
        })
    }
}

#[cfg(test)]
mod tests {
    use std::fs::{self, OpenOptions};

    use fs2::FileExt;
    use serde_json::{json, Value};

    use super::*;

    fn pair(key: &str, baseline: &str) -> SeenPair {
        (key.to_string(), baseline.to_string())
    }

    fn pairs(pairs: &[(&str, &str)]) -> Vec<SeenPair> {
        pairs
            .iter()
            .map(|(key, baseline)| pair(key, baseline))
            .collect()
    }

    fn keys(keys: &[&str]) -> Vec<String> {
        keys.iter().map(|key| key.to_string()).collect()
    }

    fn seed(seeded: &[(&str, &str)]) -> PullRequestSeenUpdate {
        PullRequestSeenUpdate {
            seed: pairs(seeded),
            ..PullRequestSeenUpdate::default()
        }
    }

    fn set(set: &[(&str, &str)]) -> PullRequestSeenUpdate {
        PullRequestSeenUpdate {
            set: pairs(set),
            ..PullRequestSeenUpdate::default()
        }
    }

    fn remove(removed: &[&str]) -> PullRequestSeenUpdate {
        PullRequestSeenUpdate {
            remove: keys(removed),
            ..PullRequestSeenUpdate::default()
        }
    }

    fn stored(set: &[(&str, &str)], removed: &[&str]) -> PullRequestSeenChange {
        PullRequestSeenChange {
            set: pairs(set),
            remove: keys(removed),
        }
    }

    fn adopt(adopted: &[(&str, &str, &str)]) -> PullRequestSeenUpdate {
        PullRequestSeenUpdate {
            adopt: adopted
                .iter()
                .map(|(key, from, to)| (key.to_string(), from.to_string(), to.to_string()))
                .collect(),
            ..PullRequestSeenUpdate::default()
        }
    }

    /// A write that announces to nobody.
    fn write(
        store: &PullRequestSeenStore,
        update: &PullRequestSeenUpdate,
    ) -> io::Result<PullRequestSeenChange> {
        store.update(update, |_| {})
    }

    fn store_in(dir: &tempfile::TempDir) -> PullRequestSeenStore {
        PullRequestSeenStore::open(dir.path().join("pull-request-seen.json"))
    }

    const A: &str = "github/acme/api/1";
    const B: &str = "github/acme/api/2";
    const C: &str = "bitbucket/acme/api/1";
    const GONE: &str = "github/acme/api/9";

    /// A change is empty only when it sets nothing and removes nothing.
    #[test]
    fn a_change_is_empty_only_without_sets_and_removals() {
        assert!(PullRequestSeenChange::default().is_empty());
        assert!(!stored(&[(A, "none:")], &[]).is_empty());
        assert!(!stored(&[], &[A]).is_empty());
    }

    /// The wire shapes both transports and the notice carry, and what a
    /// caller may leave out.
    #[test]
    fn an_update_and_a_change_are_lists_on_the_wire() {
        let update: PullRequestSeenUpdate = serde_json::from_value(json!({
            "seed": [[A, "none:0,0,0,0,0"]],
            "adopt": [[GONE, "pending:0,0,0,0,0", "pending:0,0,0,0,0:abc:1:2"]],
            "set": [[B, "passing:0,0,0,0,0:abc:1:2"]],
            "remove": [C],
        }))
        .unwrap();
        assert_eq!(
            update,
            PullRequestSeenUpdate {
                seed: pairs(&[(A, "none:0,0,0,0,0")]),
                adopt: adopt(&[(GONE, "pending:0,0,0,0,0", "pending:0,0,0,0,0:abc:1:2")]).adopt,
                set: pairs(&[(B, "passing:0,0,0,0,0:abc:1:2")]),
                remove: keys(&[C]),
            }
        );
        assert!(serde_json::from_value::<PullRequestSeenUpdate>(
            json!({ "adopt": [[A, "none:"]] })
        )
        .is_err());
        assert_eq!(
            serde_json::from_value::<PullRequestSeenUpdate>(json!({ "remove": [B] })).unwrap(),
            remove(&[B])
        );
        assert_eq!(
            serde_json::from_value::<PullRequestSeenUpdate>(json!({})).unwrap(),
            PullRequestSeenUpdate::default()
        );
        assert!(serde_json::from_value::<PullRequestSeenUpdate>(json!({ "set": [[A]] })).is_err());

        assert_eq!(
            serde_json::to_value(stored(&[(A, "passing:0,0,0,0,0:abc:1:2")], &[B])).unwrap(),
            json!({ "set": [[A, "passing:0,0,0,0,0:abc:1:2"]], "remove": [B] })
        );
    }

    /// Keys of 1 to 512 bytes and baselines of up to 256 are taken, wherever
    /// they stand; one byte more, or an empty key, refuses the whole update.
    #[test]
    fn keys_and_baselines_are_bounded() {
        let longest_key = "k".repeat(MAX_KEY_BYTES);
        let longest_baseline = "b".repeat(MAX_BASELINE_BYTES);
        assert!(check(&set(&[(&longest_key, &longest_baseline), (A, "")])).is_ok());
        assert!(check(&seed(&[(&longest_key, &longest_baseline), (A, "")])).is_ok());
        assert!(check(&remove(&[&longest_key])).is_ok());
        assert!(check(&adopt(&[(
            &longest_key,
            &longest_baseline,
            &longest_baseline
        )]))
        .is_ok());

        let too_long = "k".repeat(MAX_KEY_BYTES + 1);
        for refused in [
            set(&[(A, "none:"), ("", "none:")]),
            set(&[(A, "none:"), (&too_long, "none:")]),
            seed(&[(A, "none:"), ("", "none:")]),
            seed(&[(A, "none:"), (&too_long, "none:")]),
            adopt(&[(A, "none:", "passing:"), ("", "none:", "passing:")]),
            adopt(&[(A, "none:", "passing:"), (&too_long, "none:", "passing:")]),
            remove(&[A, ""]),
            remove(&[A, &too_long]),
        ] {
            let err = check(&refused).unwrap_err();
            assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
            assert_eq!(err.to_string(), "a pull-request key is 1 to 512 bytes");
        }

        let too_long = "b".repeat(MAX_BASELINE_BYTES + 1);
        for refused in [
            set(&[(A, "none:"), (B, &too_long)]),
            seed(&[(A, "none:"), (B, &too_long)]),
            adopt(&[(A, "none:", "passing:"), (B, &too_long, "passing:")]),
            adopt(&[(A, "none:", "passing:"), (B, "none:", &too_long)]),
        ] {
            let err = check(&refused).unwrap_err();
            assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
            assert_eq!(err.to_string(), "a baseline is at most 256 bytes");
        }
    }

    /// Each list of an update holds up to `MAX_PAIRS` entries; one more in
    /// any of them refuses the whole update, whatever the others hold.
    #[test]
    fn the_lists_of_an_update_are_bounded() {
        let pair_at = |n: usize| pair(&format!("k/{n}"), "v");
        let adoption_at = |n: usize| (format!("k/{n}"), "v".to_string(), "w".to_string());
        let key_at = |n: usize| format!("k/{n}");
        let full = PullRequestSeenUpdate {
            seed: (0..MAX_PAIRS).map(pair_at).collect(),
            adopt: (0..MAX_PAIRS).map(adoption_at).collect(),
            set: (0..MAX_PAIRS).map(pair_at).collect(),
            remove: (0..MAX_PAIRS).map(key_at).collect(),
        };
        assert!(check(&full).is_ok(), "exactly full is taken");

        let one_more = [
            PullRequestSeenUpdate {
                seed: (0..=MAX_PAIRS).map(pair_at).collect(),
                ..PullRequestSeenUpdate::default()
            },
            PullRequestSeenUpdate {
                adopt: (0..=MAX_PAIRS).map(adoption_at).collect(),
                ..PullRequestSeenUpdate::default()
            },
            PullRequestSeenUpdate {
                set: (0..=MAX_PAIRS).map(pair_at).collect(),
                ..PullRequestSeenUpdate::default()
            },
            PullRequestSeenUpdate {
                remove: (0..=MAX_PAIRS).map(key_at).collect(),
                ..PullRequestSeenUpdate::default()
            },
        ];
        for refused in one_more {
            let err = check(&refused).unwrap_err();
            assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
            assert_eq!(
                err.to_string(),
                "an update lists at most 2048 entries of a kind"
            );
        }
    }

    /// Removals come first, then each set moves its key to the end, whether
    /// or not it was stored and whether or not its baseline changed.
    #[test]
    fn removals_apply_before_sets_and_a_set_key_moves_to_the_end() {
        let held = pairs(&[(A, "a"), (B, "b"), (C, "c")]);
        assert_eq!(apply(&held, &PullRequestSeenUpdate::default()), held);
        assert_eq!(
            apply(&held, &remove(&[B, GONE])),
            pairs(&[(A, "a"), (C, "c")])
        );
        assert_eq!(
            apply(&held, &set(&[(A, "a2")])),
            pairs(&[(B, "b"), (C, "c"), (A, "a2")])
        );
        assert_eq!(
            apply(&held, &set(&[(A, "a")])),
            pairs(&[(B, "b"), (C, "c"), (A, "a")])
        );
        assert_eq!(
            apply(&[], &set(&[(A, "a"), (B, "b"), (A, "a2")])),
            pairs(&[(B, "b"), (A, "a2")]),
            "the last set of a key stands"
        );
        let both = PullRequestSeenUpdate {
            set: pairs(&[(B, "b2")]),
            remove: keys(&[B, C]),
            ..PullRequestSeenUpdate::default()
        };
        assert_eq!(apply(&held, &both), pairs(&[(A, "a"), (B, "b2")]));
    }

    /// A seed is stored at the end while its key holds nothing, and changes
    /// nothing while it does: neither the baseline nor its place. It comes
    /// after the removals and before the sets.
    #[test]
    fn a_seed_is_stored_only_for_a_key_that_holds_nothing() {
        let held = pairs(&[(A, "a"), (B, "b")]);
        assert_eq!(
            apply(&held, &seed(&[(A, "a2"), (C, "c")])),
            pairs(&[(A, "a"), (B, "b"), (C, "c")])
        );
        assert_eq!(
            apply(&[], &seed(&[(A, "a"), (A, "a2")])),
            pairs(&[(A, "a")]),
            "the first seed of a key stands"
        );
        let removed_first = PullRequestSeenUpdate {
            seed: pairs(&[(A, "a2")]),
            remove: keys(&[A]),
            ..PullRequestSeenUpdate::default()
        };
        assert_eq!(apply(&held, &removed_first), pairs(&[(B, "b"), (A, "a2")]));
        let set_after = PullRequestSeenUpdate {
            seed: pairs(&[(C, "seeded")]),
            set: pairs(&[(C, "set")]),
            ..PullRequestSeenUpdate::default()
        };
        assert_eq!(
            apply(&held, &set_after),
            pairs(&[(A, "a"), (B, "b"), (C, "set")])
        );
    }

    /// An adoption is stored, at the end, only while its key holds the
    /// baseline it was made from: not for a key that holds another, nor for
    /// one that holds none. It comes after the seeds and before the sets.
    #[test]
    fn an_adoption_is_stored_only_over_the_baseline_it_was_made_from() {
        let held = pairs(&[(A, "a"), (B, "b"), (C, "c")]);
        assert_eq!(
            apply(&held, &adopt(&[(A, "a", "a2")])),
            pairs(&[(B, "b"), (C, "c"), (A, "a2")])
        );
        assert_eq!(
            apply(&held, &adopt(&[(A, "other", "a2"), (GONE, "a", "d")])),
            held,
            "acknowledged meanwhile, and never stored"
        );
        // Another key's baseline is not this key's.
        assert_eq!(apply(&held, &adopt(&[(A, "b", "a2")])), held);
        assert_eq!(
            apply(
                &held,
                &adopt(&[(B, "b", "b2"), (A, "a", "a2"), (B, "b2", "b3")])
            ),
            pairs(&[(C, "c"), (A, "a2"), (B, "b3")]),
            "each in turn"
        );
        let after_a_seed = PullRequestSeenUpdate {
            seed: pairs(&[(GONE, "d")]),
            adopt: adopt(&[(GONE, "d", "d2")]).adopt,
            ..PullRequestSeenUpdate::default()
        };
        assert_eq!(
            apply(&held, &after_a_seed),
            pairs(&[(A, "a"), (B, "b"), (C, "c"), (GONE, "d2")])
        );
        let before_a_set = PullRequestSeenUpdate {
            adopt: adopt(&[(A, "a", "adopted")]).adopt,
            set: pairs(&[(A, "set")]),
            remove: keys(&[B]),
            ..PullRequestSeenUpdate::default()
        };
        assert_eq!(apply(&held, &before_a_set), pairs(&[(C, "c"), (A, "set")]));
    }

    /// At most `MAX_PAIRS` are kept, the oldest going first.
    #[test]
    fn the_oldest_pairs_are_dropped_past_the_bound() {
        let full: Vec<SeenPair> = (0..MAX_PAIRS)
            .map(|n| pair(&format!("k/{n}"), "v"))
            .collect();
        assert_eq!(
            apply(&full, &PullRequestSeenUpdate::default()),
            full,
            "exactly full is kept"
        );

        let update = PullRequestSeenUpdate {
            seed: pairs(&[("new/1", "v")]),
            set: pairs(&[("new/2", "v")]),
            ..PullRequestSeenUpdate::default()
        };
        let after = apply(&full, &update);
        assert_eq!(after.len(), MAX_PAIRS);
        assert_eq!(after[0], pair("k/2", "v"));
        assert_eq!(after[MAX_PAIRS - 2], pair("new/1", "v"));
        assert_eq!(after[MAX_PAIRS - 1], pair("new/2", "v"));
    }

    /// The difference names the pairs stored now that were not, and the keys
    /// stored no longer; a pair that moved or stayed is in neither.
    #[test]
    fn the_difference_is_what_is_newly_stored_and_what_is_gone() {
        let before = pairs(&[(A, "a"), (B, "b"), (C, "c")]);
        assert_eq!(
            difference(&before, &before),
            PullRequestSeenChange::default()
        );
        assert_eq!(
            difference(&before, &pairs(&[(C, "c"), (A, "a"), (B, "b")])),
            PullRequestSeenChange::default(),
            "moved only"
        );
        assert_eq!(
            difference(&before, &pairs(&[(A, "a"), (B, "b2"), (GONE, "d")])),
            stored(&[(B, "b2"), (GONE, "d")], &[C])
        );
        assert_eq!(
            difference(&[], &pairs(&[(A, "a")])),
            stored(&[(A, "a")], &[])
        );
        assert_eq!(difference(&pairs(&[(A, "a")]), &[]), stored(&[], &[A]));
    }

    /// With no file there are no pairs, and a write creates it, in the shape
    /// it is documented to hold, read back by a store opened afresh.
    #[test]
    fn pairs_round_trip_through_disk_in_order() {
        let dir = tempfile::tempdir().unwrap();
        let store = store_in(&dir);
        assert_eq!(store.pairs().unwrap(), Vec::new());
        assert!(!dir.path().join("pull-request-seen.json").exists());

        assert_eq!(
            write(&store, &seed(&[(A, "a"), (B, "b")])).unwrap(),
            stored(&[(A, "a"), (B, "b")], &[])
        );
        assert_eq!(
            write(&store, &set(&[(A, "a2")])).unwrap(),
            stored(&[(A, "a2")], &[])
        );
        assert_eq!(
            store_in(&dir).pairs().unwrap(),
            pairs(&[(B, "b"), (A, "a2")])
        );
        let raw: Value =
            serde_json::from_slice(&fs::read(dir.path().join("pull-request-seen.json")).unwrap())
                .unwrap();
        assert_eq!(raw, json!([[B, "b"], [A, "a2"]]));
    }

    /// The answer of a write is what it changed: a pair already stored, a
    /// seed whose key is held and a key not stored are left out of it.
    #[test]
    fn a_write_answers_what_it_changed() {
        let dir = tempfile::tempdir().unwrap();
        let store = store_in(&dir);
        write(&store, &set(&[(A, "a"), (B, "b")])).unwrap();

        let update = PullRequestSeenUpdate {
            seed: pairs(&[(A, "seeded"), (GONE, "d")]),
            adopt: adopt(&[(A, "other", "adopted")]).adopt,
            set: pairs(&[(A, "a"), (C, "c")]),
            remove: keys(&[B, "github/acme/api/8"]),
        };
        assert_eq!(
            write(&store, &update).unwrap(),
            stored(&[(GONE, "d"), (C, "c")], &[B])
        );
        assert_eq!(
            store.pairs().unwrap(),
            pairs(&[(GONE, "d"), (A, "a"), (C, "c")])
        );
    }

    /// A write that changes nothing answers an empty change and leaves the
    /// file as it was, to the byte, and creates none.
    #[test]
    fn a_write_that_changes_nothing_writes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("pull-request-seen.json");
        let store = store_in(&dir);
        assert!(write(&store, &remove(&[A])).unwrap().is_empty());
        assert!(!path.exists());

        // Spaced as no write of this store would leave it.
        fs::write(&path, format!(r#"[ ["{A}", "a"] ]"#)).unwrap();
        let unchanged = PullRequestSeenUpdate {
            seed: pairs(&[(A, "seeded")]),
            adopt: adopt(&[(A, "other", "adopted")]).adopt,
            set: pairs(&[(A, "a")]),
            remove: keys(&[B]),
        };
        assert!(write(&store, &unchanged).unwrap().is_empty());
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            format!(r#"[ ["{A}", "a"] ]"#)
        );
    }

    /// What a write changed is announced once, after it is stored and before
    /// the store's lock is released, so that two writes are announced in the
    /// order they were stored. Nothing is announced for a write that changes
    /// nothing, is refused or cannot be saved.
    #[test]
    fn a_write_is_announced_under_the_lock_once_stored() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("pull-request-seen.json");
        let store = store_in(&dir);
        let mut announced = Vec::new();

        let done = store
            .update(&adopt(&[(A, "a", "a2")]), |change| {
                announced.push(change.clone())
            })
            .unwrap();
        assert!(done.is_empty());
        store
            .update(&set(&[(A, "a")]), |change| {
                assert!(
                    store.writing.try_lock().unwrap().is_none(),
                    "the lock is held"
                );
                assert_eq!(
                    fs::read_to_string(&path).unwrap(),
                    format!(r#"[["{A}","a"]]"#),
                    "already stored"
                );
                announced.push(change.clone());
            })
            .unwrap();
        store
            .update(&set(&[(A, "a")]), |change| announced.push(change.clone()))
            .unwrap();
        store
            .update(&adopt(&[(A, "a", "a2")]), |change| {
                announced.push(change.clone())
            })
            .unwrap();
        assert!(store
            .update(&set(&[("", "a")]), |change| announced.push(change.clone()))
            .is_err());
        assert!(
            store.writing.try_lock().unwrap().is_some(),
            "and released after"
        );
        assert_eq!(
            announced,
            [stored(&[(A, "a")], &[]), stored(&[(A, "a2")], &[])]
        );

        // A write that cannot be saved announces nothing.
        fs::remove_file(&path).unwrap();
        fs::create_dir(&path).unwrap();
        assert!(store
            .update(&set(&[(B, "b")]), |change| announced.push(change.clone()))
            .is_err());
        assert_eq!(announced.len(), 2);
    }

    /// A second SpecForge on the same directory is kept out for as long as a
    /// write lasts: the lock beside the file is held, against another
    /// process too, from before the read until what changed is announced,
    /// and released after. An independent handle on the lock file stands in
    /// for the other process.
    #[test]
    fn a_write_holds_the_lock_file_against_another_process() {
        let dir = tempfile::tempdir().unwrap();
        let store = store_in(&dir);
        let lock_file = dir.path().join("pull-request-seen.json.lock");
        assert_eq!(store.writing.path(), lock_file);
        let other_process = || {
            OpenOptions::new()
                .create(true)
                .truncate(false)
                .read(true)
                .write(true)
                .open(&lock_file)
                .unwrap()
        };

        let mut announced = 0;
        store
            .update(&set(&[(A, "a")]), |_| {
                assert!(
                    FileExt::try_lock_exclusive(&other_process()).is_err(),
                    "held while the write is announced"
                );
                announced += 1;
            })
            .unwrap();
        assert_eq!(announced, 1);
        let other = other_process();
        FileExt::try_lock_exclusive(&other).expect("released once the write is done");

        // And a write waits for the other process to finish its own: what it
        // stored meanwhile is applied to, not written over.
        let (started, starting) = std::sync::mpsc::channel();
        std::thread::scope(|scope| {
            let waiting = scope.spawn(|| {
                started.send(()).unwrap();
                write(&store, &seed(&[(A, "seeded"), (B, "b")])).unwrap()
            });
            starting.recv().unwrap();
            // The other process stores its pair, then lets go.
            fs::write(
                dir.path().join("pull-request-seen.json"),
                format!(r#"[["{A}","a"],["{C}","c"]]"#),
            )
            .unwrap();
            FileExt::unlock(&other).unwrap();
            assert_eq!(waiting.join().unwrap(), stored(&[(B, "b")], &[]));
        });
        assert_eq!(
            store.pairs().unwrap(),
            pairs(&[(A, "a"), (C, "c"), (B, "b")])
        );
    }

    /// An update out of bounds stores nothing of itself, and takes no lock.
    #[test]
    fn a_refused_update_stores_none_of_its_pairs() {
        let dir = tempfile::tempdir().unwrap();
        let store = store_in(&dir);
        let refused = set(&[(A, "a"), (B, &"b".repeat(MAX_BASELINE_BYTES + 1))]);
        assert_eq!(
            write(&store, &refused).unwrap_err().kind(),
            io::ErrorKind::InvalidInput
        );
        assert_eq!(store.pairs().unwrap(), Vec::new());
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    /// A file that is not a list of pairs reads as no pairs, stays untouched
    /// by a write that changes nothing, and is moved aside, intact, by the
    /// first write that does.
    #[test]
    fn an_unreadable_file_is_moved_aside_before_it_is_replaced() {
        for damaged in ["not json", r#"{"github/acme/api/1":"a"}"#, r#"[["one"]]"#] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("pull-request-seen.json");
            fs::write(&path, damaged).unwrap();
            let store = store_in(&dir);
            assert_eq!(store.pairs().unwrap(), Vec::new(), "{damaged}");
            assert!(write(&store, &remove(&[A])).unwrap().is_empty());
            assert_eq!(fs::read_to_string(&path).unwrap(), damaged, "untouched");

            write(&store, &set(&[(A, "a")])).unwrap();
            assert_eq!(
                fs::read_to_string(dir.path().join("pull-request-seen.json.corrupt-0")).unwrap(),
                damaged
            );
            assert_eq!(store.pairs().unwrap(), pairs(&[(A, "a")]));
        }
    }

    /// A readable file is never moved aside: the directory holds the file
    /// and its lock, and nothing else.
    #[test]
    fn a_readable_file_is_replaced_in_place() {
        let dir = tempfile::tempdir().unwrap();
        let store = store_in(&dir);
        write(&store, &set(&[(A, "a")])).unwrap();
        write(&store, &set(&[(B, "b")])).unwrap();
        let mut names: Vec<String> = fs::read_dir(dir.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        assert_eq!(
            names,
            ["pull-request-seen.json", "pull-request-seen.json.lock"]
        );
    }

    /// A file that is not a list of pairs and cannot be moved aside is never
    /// written over: the write is refused and the file left as it was.
    #[test]
    fn an_unreadable_file_that_cannot_be_moved_aside_is_not_replaced() {
        let dir = tempfile::tempdir().unwrap();
        // Every `.corrupt-<n>` sibling of a 250-byte name exceeds the 255-byte
        // file-name limit, so the move fails for real.
        let path = dir.path().join("s".repeat(250));
        fs::write(&path, "not json").unwrap();
        let store = PullRequestSeenStore::open(path.clone());

        let err = write(&store, &set(&[(A, "a")])).unwrap_err();
        assert!(
            err.to_string().ends_with(
                "does not parse and could not be moved aside; SpecForge will not save over it"
            ),
            "{err}"
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), "not json");
    }

    /// A file that cannot be read at all, a directory in its place, is an
    /// error rather than no pairs, and nothing is written over it.
    #[test]
    fn a_file_that_cannot_be_read_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("pull-request-seen.json")).unwrap();
        let store = store_in(&dir);
        assert!(store.pairs().is_err());
        assert!(write(&store, &set(&[(A, "a")])).is_err());
    }
}
