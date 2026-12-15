import { expect, test } from "bun:test"
import { act, useLayoutEffect } from "react"
import { SplitPane } from "../components/SplitPane"
import type { PullRequestAddress } from "../routing/address"
import { installFakeDom } from "../testing/fakeDom"
import { useSidebarVisibility } from "./useSidebarVisibility"

const pr: PullRequestAddress = { kind: "pullRequest", provider: "github", owner: "Acme", repo: "API", number: 1 }

test("the icon strip starts collapsed on entry and expansion lasts for the same review", async () => {
    const dom = installFakeDom()
    const g = globalThis as unknown as Record<string, unknown>
    g.IS_REACT_ACT_ENVIRONMENT = true
    const { createRoot } = await import("react-dom/client")
    const container = dom.document.createElement("div")
    const root = createRoot(container as unknown as Element)
    const frames: ReturnType<typeof useSidebarVisibility>[] = []
    const toggle = () => act(frames.at(-1)!.toggle)
    function Probe({ review }: { review: PullRequestAddress | null }) {
        const sidebar = useSidebarVisibility(review)
        useLayoutEffect(() => { frames.push(sidebar) })
        return <SplitPane leftCollapse={sidebar} left={<button>Dashboard</button>} right="Review" />
    }
    const visit = async (review: PullRequestAddress | null) => {
        const first = frames.length
        await act(async () => root.render(<Probe review={review} />))
        return frames[first]?.collapsed
    }
    try {
        expect(await visit(pr)).toBe(true)
        expect(container.findAll("button").map((button) => button.getAttribute("aria-label") ?? button.textContent))
            .toEqual(["Expand sidebar", "Dashboard"])
        const hasDivider = () => container.findAll("div").some((div) => div.getAttribute("role") === "separator")
        expect(hasDivider()).toBe(false)
        await toggle()
        expect(hasDivider()).toBe(true)
        expect(await visit({ ...pr, owner: "acme", repo: "api" })).toBe(false)
        expect(await visit({ ...pr, number: 2 })).toBe(true)
        expect(await visit(pr)).toBe(true)
        await toggle()
        expect(frames.at(-1)?.collapsed).toBe(false)
        await toggle()
        expect(frames.at(-1)?.collapsed).toBe(true)
        await toggle()
        expect(await visit(null)).toBeUndefined()
        expect(await visit(pr)).toBe(true)
    } finally {
        await act(async () => root.unmount())
        delete g.IS_REACT_ACT_ENVIRONMENT
        dom.uninstall()
    }
})
