import { useCallback, useEffect, useRef, useState } from "react"
import { getDefaultFileFilter, onDefaultFileFilterChanged, setDefaultFileFilter } from "../api"
import { normalizeFileFilter } from "../pullRequestWorkspace"
import type { FileFilter } from "../types"

/// The stored default file filter (`pr-review-workspace`: *A Default File
/// Filter*), followed across windows and tabs through its notice.
///
/// `filter` is null until the first read or notice lands, and stays null when
/// the read fails: a pull-request view then uses All. `shown` is what a
/// Settings control displays, the pick being saved while a write is in flight,
/// so the choice does not snap back to the stored value for the length of the
/// write; a failed write drops the pick and reports on `saveError`.
///
/// Subscribe before reading, and fence the read and a write's reply against
/// newer notices, so a reply that left the service before another client's
/// change never overwrites it.
export function useDefaultFileFilter() {
    const [filter, setFilter] = useState<FileFilter | null>(null)
    const [pending, setPending] = useState<FileFilter | null>(null)
    const [error, setError] = useState<string | null>(null)
    const [saveError, setSaveError] = useState<string | null>(null)
    const revision = useRef(0)
    const alive = useRef(false)
    const saving = useRef(false)

    useEffect(() => {
        alive.current = true
        let stopped = false
        const unlisten = onDefaultFileFilterChanged((next) => {
            if (stopped) { return }
            revision.current += 1
            setFilter(normalizeFileFilter(next))
            setError(null)
        })
        void unlisten.then(async () => {
            if (stopped) { return }
            const atStart = revision.current
            const stored = await getDefaultFileFilter()
            if (stopped || atStart !== revision.current) { return }
            setFilter(normalizeFileFilter(stored))
            setError(null)
        }).catch(() => {
            if (!stopped && revision.current === 0) { setError("Could not load the default file filter.") }
        })
        return () => {
            stopped = true
            alive.current = false
            void unlisten.then((off) => off()).catch(() => undefined)
        }
    }, [])

    const choose = useCallback(async (next: FileFilter) => {
        if (saving.current) { return }
        saving.current = true
        const atStart = revision.current
        setPending(next)
        setSaveError(null)
        try {
            await setDefaultFileFilter(next)
            if (alive.current && atStart === revision.current) {
                revision.current += 1
                setFilter(next)
            }
        } catch {
            if (alive.current) { setSaveError("Couldn't save this setting.") }
        } finally {
            saving.current = false
            if (alive.current) { setPending(null) }
        }
    }, [])

    return { filter, shown: pending ?? filter, saving: pending !== null, error, saveError, choose }
}
