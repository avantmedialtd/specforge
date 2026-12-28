import { useCallback, useEffect, useSyncExternalStore } from "react"
import { getPullRequestSeen, onPullRequestSeenChanged, updatePullRequestSeen } from "../api"
import type { PullRequestSnapshot } from "../pullRequestSnapshot"
import { treePullRequests } from "../pullRequestTree"
import { useLatest } from "./useLatest"
import {
    acknowledgedBaseline, applySeenChange, baselinesOf, readBaselines, sameBaselines, seedUpdate,
    unreadBaselines, updateSignals,
} from "../pullRequestUpdates"
import { referenceKey } from "../pullRequestView"
import type { PullRequestReference, PullRequestSummary, SeenPair } from "../types"

// The baselines are the service's (`spec-browser`: *Update Baselines Are Kept
// by the Service*): every window and every tab of one SpecForge holds the list
// it last answered, with each change it announced since applied. Nothing is
// changed here: a write is sent, and takes effect when its notice comes back.
//
// Two kinds of write meet: the tree seeds a pull request listed for the first
// time and fills in signals a baseline lacks, and a view acknowledges the one
// it shows. The view knows more, so it must win, in this window and in any
// other. The tree's writes are therefore conditional: the service stores a
// seed only for a key it holds nothing for, and an adoption only over the
// baseline it was made from. And every write is made from the list as the
// service holds it at that moment: this window sends its requests one at a
// time, each a read, what is made of it, and the write.

/// Where an earlier version kept the baselines, per web view. Read once, to
/// hand them to the service.
const LEGACY_STORAGE_KEY = "specforge.prSeen.v1"

/// The list held, and whether the service has answered it yet. Until it has,
/// nothing is badged and nothing is stored: every pull request would look
/// like a first observation.
interface Held {
    seen: ReadonlyMap<string, string>
    loaded: boolean
}

/// What a read of the service's list found.
interface Read {
    seen: ReadonlyMap<string, string>
    /// The stored values that are no baseline, by key.
    unread: ReadonlyMap<string, string>
    /// The keys whose baselines local storage still holds for the service,
    /// the hand-over having failed: nothing is seeded for them until it is
    /// stored, or the seed would be what the service keeps.
    owed: ReadonlySet<string>
}

const NONE_OWED: ReadonlySet<string> = new Set()

const NOTHING: Held = { seen: new Map(), loaded: false }
let held: Held = NOTHING
const listeners = new Set<() => void>()
let listening = false
/// How many changes the service has announced: a read during which one
/// arrived may predate it, and is repeated.
let announced = 0
let legacyAdopted = false
/// This window's requests, one at a time and in the order they were asked
/// for, so no write of its own lands between a read and the write made from
/// it.
let last: Promise<unknown> = Promise.resolve()

/// Holds `seen`, and tells whoever renders from it, unless it is the list
/// already held: a read that found nothing new must not render again.
function publish(seen: ReadonlyMap<string, string>) {
    if (held.loaded && sameBaselines(held.seen, seen)) { return }
    held = { seen, loaded: true }
    for (const notify of listeners) { notify() }
}

function listen() {
    if (listening) { return }
    listening = true
    void onPullRequestSeenChanged((change) => {
        announced += 1
        if (held.loaded) { publish(applySeenChange(held.seen, change)) }
    })
    // Notices are lost while a page is suspended, and a second SpecForge on
    // the same directory raises none here: a page that is looked at again
    // reads the list again.
    document.addEventListener("visibilitychange", () => {
        if (document.visibilityState !== "hidden" && held.loaded) { void inOrder(read).catch(() => {}) }
    })
}

function subscribe(notify: () => void) {
    listeners.add(notify)
    listen()
    return () => { listeners.delete(notify) }
}

function inOrder<T>(task: () => Promise<T>): Promise<T> {
    const run = last.then(task, task)
    last = run.catch(() => {})
    return run
}

/// The baselines an earlier version left in this web view's local storage,
/// to be handed to the service once; `null` when there is no such entry, or
/// it was already handed over.
function legacyBaselines(): SeenPair[] | null {
    if (legacyAdopted) { return null }
    let raw: string | null
    try { raw = window.localStorage.getItem(LEGACY_STORAGE_KEY) }
    catch { raw = null }
    if (raw === null) {
        legacyAdopted = true
        return null
    }
    return [...readBaselines(raw)]
}

/// Reads the list from the service, holds it, and returns it. A read that a
/// change overtook is repeated, and so is the one that found local storage's
/// baselines to hand over, since the list then has them.
async function read(): Promise<Read> {
    listen()
    for (;;) {
        const before = announced
        const answer = await getPullRequestSeen()
        if (announced !== before) { continue }
        const seen = baselinesOf(answer)
        const legacy = legacyBaselines()
        let owed = NONE_OWED
        if (legacy) {
            try {
                // Seeds: what the service already holds for a key stands.
                if (legacy.length > 0) {
                    await updatePullRequestSeen({ seed: legacy, adopt: [], set: [], remove: [] })
                }
                // Only once the service has them: a failed write keeps the
                // entry for the next read.
                legacyAdopted = true
                try { window.localStorage.removeItem(LEGACY_STORAGE_KEY) }
                catch { /* Storage that cannot be written is left as it is. */ }
                if (legacy.length > 0) { continue }
            } catch {
                // The list was read all the same, and is what there is to
                // badge by. What local storage holds is still owed: the next
                // read hands it over again.
                owed = new Set(legacy.map(([key]) => key))
            }
        }
        publish(seen)
        return { seen, unread: unreadBaselines(answer), owed }
    }
}

/// Seed even collapsed or not-yet-placed PRs. Only new references and signals
/// a baseline lacks are stored; an ordinary poll never replaces what the
/// reader last saw. The list is read again first, so a change whose notice
/// went missing is not seeded over, and neither is a baseline local storage
/// still holds for the service.
export function usePullRequestUpdates(
    bitbucket: PullRequestSnapshot | null,
    github: PullRequestSnapshot | null,
): ReadonlyMap<string, string> {
    const { seen } = useSyncExternalStore(subscribe, () => held, () => NOTHING)
    useEffect(() => {
        let stale = false
        void inOrder(async () => {
            const current = await read()
            if (stale) { return }
            // A row the open view knows to be behind adopts nothing: what it
            // states is older than what the view acknowledged as unknown.
            const update = seedUpdate(current.seen, treePullRequests(bitbucket, github), (key, listed) => {
                if (behind.get(key) === listed) { return true }
                behind.delete(key)
                return false
            }, current.unread, current.owed)
            if (update) { await updatePullRequestSeen(update) }
        }).catch(() => {
            // Without the list nothing is badged, and a write that fails
            // leaves the baselines as they were: the next refresh asks again.
        })
        return () => { stale = true }
    }, [bitbucket, github])
    return seen
}

/// The listing row's signals when the reader last acted on a pull request
/// in this window, by reference key: while its row still carries them, the
/// comments and feedback it states predate the reader's own action.
const actedAt = new Map<string, string>()
/// The listing row's signals when a view last acknowledged some of them as
/// unknown, by reference key: the tree adopts nothing from that row, only
/// from the next one that differs (a later poll), in this window's session.
const behind = new Map<string, string>()

/// Both the center pane and detached reader show the live summary. A tab
/// opened in the background has not shown it to the reader yet. What the
/// view read more recently than the row is acknowledged as unknown: a head
/// other than `viewedHead`, and the comments and feedback after the reader's
/// own action, which the returned function records once it succeeds.
///
/// The acknowledgement is made from the list as the service holds it then,
/// not from the copy held here, which a lost notice leaves behind; and it is
/// made again at each refreshed row and each look, so one that failed, or was
/// replaced from elsewhere, does not leave a badge on what is being read.
export function useSeenPullRequest(
    reference: PullRequestReference,
    row: PullRequestSummary | null,
    viewedHead: string | null = null,
): () => void {
    const key = referenceKey(reference)
    const latest = useLatest({ row, viewedHead })
    const acknowledge = useCallback(() => {
        if (!latest.current.row || document.visibilityState === "hidden") { return }
        void inOrder(async () => {
            const { seen } = await read()
            // As it is by now: the read took a moment.
            const { row, viewedHead } = latest.current
            if (!row || document.visibilityState === "hidden") { return }
            const listed = updateSignals(row)
            // A row read since the action states its result.
            if (actedAt.has(key) && actedAt.get(key) !== listed) { actedAt.delete(key) }
            const previous = seen.get(key)
            const next = acknowledgedBaseline(previous, row, { viewedHead, acted: actedAt.has(key) })
            if (next === acknowledgedBaseline(previous, row)) { behind.delete(key) } else { behind.set(key, listed) }
            if (previous === next) { return }
            await updatePullRequestSeen({ seed: [], adopt: [], set: [[key, next]], remove: [] })
        }).catch(() => {
            // The baseline stays as it was: the next refresh, or the next
            // look, asks again.
        })
    }, [key, latest])
    useEffect(() => {
        if (!row) { return }
        acknowledge()
        document.addEventListener("visibilitychange", acknowledge)
        return () => document.removeEventListener("visibilitychange", acknowledge)
    }, [row, viewedHead, acknowledge])
    return useCallback(() => {
        const { row } = latest.current
        if (!row) { return }
        actedAt.set(key, updateSignals(row))
        acknowledge()
    }, [key, latest, acknowledge])
}

/// Test seam: forget the list and this window's session, so each case starts
/// as a page that has just loaded.
export function __resetPullRequestSeenForTests(): void {
    held = NOTHING
    listeners.clear()
    listening = false
    announced = 0
    legacyAdopted = false
    last = Promise.resolve()
    actedAt.clear()
    behind.clear()
}
