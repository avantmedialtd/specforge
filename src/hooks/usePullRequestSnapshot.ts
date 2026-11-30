import { useEffect, useState } from "react"
import { SNAPSHOT_SOURCES, type PullRequestSnapshot } from "../pullRequestSnapshot"
import type { PullRequestProvider } from "../types"

/// One provider's pull-request snapshot — read on mount and re-read on each of
/// that provider's `*-pull-requests-updated` events (`SNAPSHOT_SOURCES` pins
/// which getter and which event). `null` until the first read lands.
///
/// Read by the root that resolves pull-request addresses (`App`, and the
/// pull-request window's), which also hands both snapshots to the workspace
/// tree: one read feeds the address, the tree's rows and its notices.
export function usePullRequestSnapshot(provider: PullRequestProvider): PullRequestSnapshot | null {
    const [snapshot, setSnapshot] = useState<PullRequestSnapshot | null>(null)

    useEffect(() => {
        let mounted = true
        const source = SNAPSHOT_SOURCES[provider]
        const refresh = () =>
            source
                .fetch()
                .then((next) => {
                    if (mounted) { setSnapshot(next) }
                })
                .catch(() => {})
        void refresh()
        let unlisten: (() => void) | undefined
        void source
            .onUpdated(() => void refresh())
            .then((u) => {
                if (mounted) { unlisten = u }
                else { u() }
            })
        return () => {
            mounted = false
            unlisten?.()
        }
    }, [provider])

    return snapshot
}
