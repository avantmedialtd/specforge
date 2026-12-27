import { useEffect, useState } from "react"
import { getClaudeQuota, onQuotaUpdated } from "../api"
import type { ClaudeQuotaState } from "../types"
import { QuotaGauge, QuotaNotice, type MeterRow } from "./quotaMeter"

/// The opt-in Claude usage-quota gauge, pinned in the sidebar footer. Renders
/// nothing when the feature is disabled; re-reads on each `quota-updated` event.
export function QuotaPill({ compact = false }: { compact?: boolean }) {
    const [quota, setQuota] = useState<ClaudeQuotaState | null>(null)
    const [nowMs, setNowMs] = useState(() => Date.now())

    useEffect(() => {
        let mounted = true
        const refresh = () =>
            getClaudeQuota()
                .then((q) => {
                    if (mounted) { setQuota(q) }
                })
                .catch(() => {})
        void refresh()
        let unlisten: (() => void) | undefined
        void onQuotaUpdated(() => void refresh()).then((u) => {
            if (mounted) { unlisten = u }
            else { u() }
        })
        // Keep exhausted-window countdowns roughly live between poll events.
        const id = setInterval(() => setNowMs(Date.now()), 30_000)
        return () => {
            mounted = false
            unlisten?.()
            clearInterval(id)
        }
    }, [])

    if (!quota || quota.status === "disabled") { return null }

    if (quota.status === "unauthenticated" || quota.status === "unavailable") {
        return <QuotaNotice provider="Claude" compact={compact} status={quota.status} />
    }

    const WEEK = { segments: 7, lengthSecs: 7 * 86400 }
    const rows: MeterRow[] = []
    if (quota.fiveHour) {
        rows.push({ label: "5h", win: quota.fiveHour, segments: 5, lengthSecs: 5 * 3600 })
    }
    if (quota.sevenDay) { rows.push({ label: "wk", win: quota.sevenDay, ...WEEK }) }
    // Per-model scoped weekly windows (e.g. Fable) — same weekly axis, labeled
    // by the model name. Empty for most snapshots.
    for (const w of quota.scoped) {
        rows.push({ label: w.model, win: w, ...WEEK })
    }

    return <QuotaGauge provider="Claude" compact={compact} rows={rows} stale={quota.stale} nowMs={nowMs} />
}
