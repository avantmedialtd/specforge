import { useCallback, useEffect, useMemo, useSyncExternalStore } from "react"
import type { PullRequestSnapshot } from "../pullRequestSnapshot"
import { treePullRequests } from "../pullRequestTree"
import { useLatest } from "./useLatest"
import { acknowledgedBaseline, adoptBaseline, readBaselines, updateKey, updateSignals } from "../pullRequestUpdates"
import { referenceKey } from "../pullRequestView"
import type { PullRequestReference, PullRequestSummary } from "../types"

// Unchanged since before heads and comment counts were compared: a downgraded
// build reads the newer values as damaged and seeds those pull requests again
// (`readBaselines`).
const STORAGE_KEY = "specforge.prSeen.v1"
const listeners = new Set<() => void>()
const sessionOnly = new WeakMap<Window, string>()

function snapshot(): string | null {
    try { return sessionOnly.get(window) ?? window.localStorage.getItem(STORAGE_KEY) }
    catch { return null }
}

function subscribe(notify: () => void) {
    // Storage events reach other windows only; notify this window directly.
    listeners.add(notify)
    const changed = (event: StorageEvent) => {
        if (event.key === STORAGE_KEY || event.key === null) { notify() }
    }
    window.addEventListener("storage", changed)
    return () => {
        listeners.delete(notify)
        window.removeEventListener("storage", changed)
    }
}

function save(seen: Map<string, string>) {
    const raw = JSON.stringify([...seen])
    try {
        window.localStorage.setItem(STORAGE_KEY, raw)
        sessionOnly.delete(window)
    } catch {
        sessionOnly.set(window, raw)
    }
    for (const notify of listeners) { notify() }
}

/// Seed even collapsed or not-yet-placed PRs. Only new references, signals a
/// baseline lacks and reads write storage; an ordinary poll never replaces
/// what the reader last saw.
export function usePullRequestUpdates(
    bitbucket: PullRequestSnapshot | null,
    github: PullRequestSnapshot | null,
): ReadonlyMap<string, string> {
    const raw = useSyncExternalStore(subscribe, snapshot, () => null)
    const seen = useMemo(() => readBaselines(raw), [raw])
    useEffect(() => {
        const current = readBaselines(snapshot())
        const active = new Set<string>()
        let changed = false
        for (const { provider, row } of treePullRequests(bitbucket, github)) {
            const key = updateKey(provider, row)
            if (!key) { continue }
            active.add(key)
            const previous = current.get(key)
            // A row the open view knows to be behind adopts nothing: what it
            // states is older than what the view acknowledged as unknown.
            const listed = updateSignals(row)
            if (previous !== undefined && behind.has(key)) {
                if (behind.get(key) === listed) { continue }
                behind.delete(key)
            }
            // A baseline stored before the head and the counts were compared,
            // or acknowledged with them unknown, takes them quietly, keeping
            // its build and feedback.
            const next = previous === undefined ? listed : adoptBaseline(previous, row)
            if (next !== null) {
                current.set(key, next)
                changed = true
            }
        }
        if (!changed) { return }
        // Bound history without evicting a still-listed PR.
        for (const key of current.keys()) {
            if (current.size <= 512) { break }
            if (!active.has(key)) { current.delete(key) }
        }
        save(current)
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
export function useSeenPullRequest(
    reference: PullRequestReference,
    row: PullRequestSummary | null,
    viewedHead: string | null = null,
): () => void {
    const key = referenceKey(reference)
    const signals = row && updateSignals(row)
    const latest = useLatest({ row, viewedHead })
    const acknowledge = useCallback(() => {
        const { row, viewedHead } = latest.current
        if (!row || document.visibilityState === "hidden") { return }
        const listed = updateSignals(row)
        // A row read since the action states its result.
        if (actedAt.has(key) && actedAt.get(key) !== listed) { actedAt.delete(key) }
        const seen = readBaselines(snapshot())
        const previous = seen.get(key)
        const next = acknowledgedBaseline(previous, row, { viewedHead, acted: actedAt.has(key) })
        if (next === acknowledgedBaseline(previous, row)) { behind.delete(key) } else { behind.set(key, listed) }
        if (previous === next) { return }
        seen.delete(key)
        seen.set(key, next)
        save(seen)
    }, [key, latest])
    useEffect(() => {
        if (!signals) { return }
        acknowledge()
        document.addEventListener("visibilitychange", acknowledge)
        return () => document.removeEventListener("visibilitychange", acknowledge)
    }, [signals, viewedHead, acknowledge])
    return useCallback(() => {
        const { row } = latest.current
        if (!row) { return }
        actedAt.set(key, updateSignals(row))
        acknowledge()
    }, [key, latest, acknowledge])
}
