import { useEffect, useMemo, useSyncExternalStore } from "react"
import type { PullRequestSnapshot } from "../pullRequestSnapshot"
import { treePullRequests } from "../pullRequestTree"
import { readBaselines, updateKey, updateSignals } from "../pullRequestUpdates"
import { referenceKey } from "../pullRequestView"
import type { PullRequestReference, PullRequestSummary } from "../types"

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

/// Seed even collapsed or not-yet-placed PRs. Only new references and reads
/// write storage; an ordinary poll never replaces what the reader last saw.
export function usePullRequestUpdates(
    bitbucket: PullRequestSnapshot | null,
    github: PullRequestSnapshot | null,
): ReadonlyMap<string, string> {
    const raw = useSyncExternalStore(subscribe, snapshot, () => null)
    const seen = useMemo(() => readBaselines(raw), [raw])
    useEffect(() => {
        const current = readBaselines(snapshot())
        const active = new Set<string>()
        const before = current.size
        for (const { provider, row } of treePullRequests(bitbucket, github)) {
            const key = updateKey(provider, row)
            if (!key) { continue }
            active.add(key)
            if (!current.has(key)) { current.set(key, updateSignals(row)) }
        }
        if (current.size === before) { return }
        // Bound history without evicting a still-listed PR.
        for (const key of current.keys()) {
            if (current.size <= 512) { break }
            if (!active.has(key)) { current.delete(key) }
        }
        save(current)
    }, [bitbucket, github])
    return seen
}

/// Both the center pane and detached reader show the live summary. A tab
/// opened in the background has not shown it to the reader yet.
export function useSeenPullRequest(reference: PullRequestReference, row: PullRequestSummary | null) {
    const key = referenceKey(reference)
    const signals = row && updateSignals(row)
    useEffect(() => {
        if (!signals) { return }
        const acknowledge = () => {
            if (document.visibilityState === "hidden") { return }
            const seen = readBaselines(snapshot())
            if (seen.get(key) === signals) { return }
            seen.delete(key)
            seen.set(key, signals)
            save(seen)
        }
        acknowledge()
        document.addEventListener("visibilitychange", acknowledge)
        return () => document.removeEventListener("visibilitychange", acknowledge)
    }, [key, signals])
}
