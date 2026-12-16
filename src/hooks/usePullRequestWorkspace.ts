import { useCallback, useLayoutEffect, useRef, useState, type RefObject } from "react"
import {
    readWorkspace,
    restoredOffset,
    shownTab,
    workspaceKey,
    workspaceScrollPort,
    writeWorkspace,
    type WorkspaceSurface,
    type WorkspaceTab,
    type WorkspacePlace,
} from "../pullRequestWorkspace"
import type { PullRequestDetail, PullRequestReference } from "../types"

/** The caller keys the owner by PR. No storage listener moves another window.
 * `tabs` are the tabs the pull request shows: a chosen tab it does not show
 * (a saved Change tab of one that touches no change) shows Overview, while
 * the choice stays saved. */
export function usePullRequestWorkspace(
    reference: PullRequestReference,
    surface: WorkspaceSurface,
    root: RefObject<HTMLDivElement | null>,
    detail: PullRequestDetail | null,
    tabs: readonly WorkspaceTab[],
) {
    const key = workspaceKey(reference, surface)
    const [initial] = useState(() => readWorkspace(key))
    const [chosen, setTab] = useState(initial.tab)
    const tab = shownTab(chosen, tabs)
    const [filesMounted, setFilesMounted] = useState(initial.tab === "files")
    // The Change tab reads its artifacts when it first shows, and keeps them.
    const [changeMounted, setChangeMounted] = useState(initial.tab === "change")
    const presentation = useRef({ ...initial })
    const scrolls = useRef<Partial<Record<WorkspaceTab, number>>>({})
    const latest = useRef({ tab, detail, key })
    latest.current = { tab, detail, key }
    const pendingRestore = useRef(initial.tab === "files" ? initial.place : null)
    const resumed = useRef<{ place: WorkspacePlace; top: number } | null>(null)
    const hasDetail = detail !== null

    const capture = useCallback(() => {
        const { tab, detail } = latest.current
        const port = workspaceScrollPort(root.current)
        if (!port) { return }
        // A cache-only paint may precede a newer network detail. Keep its
        // restoration eligible for a safe header fallback until the reader
        // actually moves away, not indefinitely through an active review.
        if (resumed.current && Math.abs(port.scrollTop - resumed.current.top) > 1) { resumed.current = null }
        scrolls.current[tab] = port.scrollTop
        if (tab === "files" && detail) {
            const sections = root.current?.querySelectorAll<HTMLElement>("[data-file-key]")
            const inset = pinnedHeight(root.current)
            const top = port.getBoundingClientRect().top + inset
            let current: HTMLElement | undefined
            for (const section of sections ?? []) {
                if (section.hidden) { continue }
                if (!current || section.getBoundingClientRect().top <= top) { current = section }
            }
            presentation.current.place = current?.dataset.fileKey ? {
                path: current.dataset.fileKey,
                offset: Math.max(0, top - current.getBoundingClientRect().top),
                head: detail.headCommit,
                base: detail.baseCommit,
            } : null
        }
    }, [root])

    const choose = useCallback((next: WorkspaceTab, navigation: "tab" | "jump" = "tab") => {
        capture()
        pendingRestore.current = navigation === "tab" && next === "files" && !filesMounted ? initial.place : null
        resumed.current = null
        presentation.current = { ...presentation.current, tab: next }
        writeWorkspace(latest.current.key, presentation.current)
        if (next === "files") { setFilesMounted(true) }
        if (next === "change") { setChangeMounted(true) }
        setTab(next)
    }, [capture, filesMounted, initial.place])

    // Once a detail has landed that does not offer the chosen tab, Overview is
    // the choice, saved as such: a later read that offers the tab again (a
    // push that re-adds a change) does not switch to it by itself.
    const offered = tabs.includes(chosen)
    useLayoutEffect(() => {
        if (!hasDetail || offered) { return }
        presentation.current = { ...presentation.current, tab: "overview" }
        writeWorkspace(latest.current.key, presentation.current)
        setTab("overview")
    }, [hasDetail, offered])

    useLayoutEffect(() => {
        const port = workspaceScrollPort(root.current)
        if (!port) { return }
        port.scrollTop = scrolls.current[tab] ?? 0
    }, [tab, root])

    useLayoutEffect(() => {
        const port = workspaceScrollPort(root.current)
        if (!port) { return }
        const cached = resumed.current?.place
        const place = pendingRestore.current ??
            (cached && detail && (cached.head !== detail.headCommit || cached.base !== detail.baseCommit) ? cached : null)
        if (!place || !detail) { return }
        // Diff layout is measured in a child layout effect before it draws rows.
        const frame = requestAnimationFrame(() => {
            const sections = root.current?.querySelectorAll<HTMLElement>("[data-file-key]")
            const section = Array.from(sections ?? []).find((item) => !item.hidden && item.dataset.fileKey === place.path)
            if (section) {
                port.scrollTop += section.getBoundingClientRect().top -
                    port.getBoundingClientRect().top +
                    restoredOffset(place, detail.headCommit, detail.baseCommit) -
                    pinnedHeight(root.current)
            }
            resumed.current = section && place.head === detail.headCommit && place.base === detail.baseCommit
                ? { place, top: port.scrollTop } : null
            pendingRestore.current = null
        })
        return () => cancelAnimationFrame(frame)
    }, [tab, detail, root])

    useLayoutEffect(() => {
        const port = workspaceScrollPort(root.current)
        if (!port) { return }
        // Scroll only updates refs. Persist on navigation/unmount/pagehide,
        // never synchronously serialize localStorage on every scroll event.
        const persist = () => {
            capture()
            writeWorkspace(latest.current.key, presentation.current)
        }
        port.addEventListener("scroll", capture, { passive: true })
        window.addEventListener("pagehide", persist)
        return () => {
            persist()
            port.removeEventListener("scroll", capture)
            window.removeEventListener("pagehide", persist)
        }
    }, [capture, root, hasDetail])

    return { tab, choose, filesMounted, changeMounted, initialPath: initial.place?.path ?? null }
}

/// What stays pinned above the page: the view publishes it as
/// `--diff-sticky-top`, the tab bar's height once the rows above it have
/// scrolled away, and the whole header's before it has been measured.
function pinnedHeight(root: HTMLElement | null): number {
    const published = parseFloat(root?.style?.getPropertyValue?.("--diff-sticky-top") ?? "")
    return Number.isFinite(published)
        ? published
        : root?.querySelector<HTMLElement>(".pull-request-view-header")?.offsetHeight ?? 0
}
