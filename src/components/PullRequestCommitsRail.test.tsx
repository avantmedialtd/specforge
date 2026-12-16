import { afterAll, beforeAll, describe, expect, test } from "bun:test"
import { act } from "react"
import { renderToStaticMarkup } from "react-dom/server"
import { installFakeDom, type FakeDocument, type FakeElement } from "../testing/fakeDom"
import { installFakeTransport, settle } from "../testing/fakeTransport"
import { publishShownPullRequest, type ShownPullRequest } from "../pullRequestShown"
import type { PullRequestAddress } from "../routing/address"
import type { PullRequestCommit, PullRequestCommitsOutcome } from "../types"
import { PullRequestCommitList, PullRequestCommitsRail } from "./PullRequestCommitsRail"

// `pull-request-viewer`: *Pull-Request Commit Reads*; `commit-graph`:
// *Commit-Graph Rail Pane*. The list as `react-dom/server` renders it, and the
// rail's reads through `react-dom/client` on the fake DOM against the fake web
// transport.

const NOW = 1_800_000_000
const HEAD = "d".repeat(40)
const BASE = "0".repeat(40)

function commit(digit: string, extra: Partial<PullRequestCommit> = {}): PullRequestCommit {
    return {
        id: digit.repeat(40),
        headline: `Commit ${digit}`,
        author: "ada",
        committedAtUnix: NOW - 3600,
        url: `https://github.com/acme/api/commit/${digit.repeat(40)}`,
        ...extra,
    }
}

const address: PullRequestAddress = { kind: "pullRequest", provider: "github", owner: "acme", repo: "api", number: 42 }

function shownAt(extra: Partial<ShownPullRequest> = {}): ShownPullRequest {
    return {
        reference: { provider: "github", owner: "acme", repo: "api", number: 42 },
        commits: { head: HEAD, base: BASE },
        notice: null,
        lastMarkedHead: null,
        page: { url: "https://github.com/acme/api/pull/42", through: "snapshot" },
        ...extra,
    }
}

function list(commits: PullRequestCommit[], total: number | null, shown: ShownPullRequest): string {
    return renderToStaticMarkup(
        <PullRequestCommitList commits={commits} total={total} shown={shown} nowUnix={NOW} />,
    )
}

describe("the commits list", () => {
    test("the commits after the last mark are marked new and counted", () => {
        const html = list([commit("d"), commit("c"), commit("b")], 3, shownAt({ lastMarkedHead: "b".repeat(40) }))
        expect(html).toContain("2 new commits since your last mark")
        expect(html.match(/pr-commit pr-commit--new/g)).toHaveLength(2)
        expect(html.match(/>New</g)).toHaveLength(2)
        expect(html).toContain("ddddddd")
        expect(html).toContain("ada · 1 h ago")
    })

    test("a rewritten history marks none and says so", () => {
        const html = list([commit("d"), commit("c")], 2, shownAt({ lastMarkedHead: "e".repeat(40) }))
        expect(html).toContain("The history changed since your last mark")
        expect(html).not.toContain("pr-commit--new")
    })

    test("a mark past a truncated list marks every listed commit new, as more than their count", () => {
        for (const total of [240, null]) {
            const html = list([commit("d"), commit("c")], total, shownAt({ lastMarkedHead: "e".repeat(40) }))
            expect(html).toContain("More than 2 new commits since your last mark")
            expect(html).not.toContain("The history changed")
            expect(html.match(/pr-commit pr-commit--new/g)).toHaveLength(2)
        }
    })

    test("only an empty list says No commits", () => {
        const html = list([], 0, shownAt())
        expect(html).toContain("No commits")
        expect(html).not.toContain("Commits unavailable")
    })

    test("a headline is text, its hidden characters shown as escapes", () => {
        const html = list([commit("d", { headline: "<img src=x onerror=alert(1)>‮evil" })], 1, shownAt())
        expect(html).not.toContain("<img")
        expect(html).toContain("&lt;img src=x onerror=alert(1)&gt;")
        expect(html).toContain("diff-escape")
        expect(html).not.toContain("‮")
    })

    test("a commit links only to its provider's own site, as an isolated tab in the browser", () => {
        const html = list([
            commit("d"),
            commit("c", { url: "https://evil.example/acme/api/commit/c" }),
            commit("b", { url: null }),
        ], 3, shownAt())
        expect(html.match(/class="pr-commit-link"/g)).toHaveLength(1)
        expect(html).toContain(`href="https://github.com/acme/api/commit/${"d".repeat(40)}" target="_blank" rel="noopener noreferrer"`)
        expect(html).not.toContain("evil.example")
    })

    test("more commits than listed are said, with the pull request's page", () => {
        const html = list([commit("d")], 240, shownAt())
        expect(html).toContain("Showing the newest 1 of 240 commits.")
        expect(html).toContain(`href="https://github.com/acme/api/pull/42"`)
        expect(html).toContain("See them all on GitHub")
        const whole = list([commit("d")], 1, shownAt())
        expect(whole).not.toContain("Showing the newest")
        const uncounted = list([commit("d")], null, shownAt({ page: null }))
        expect(uncounted).toContain("Showing the newest 1 commit.")
        expect(uncounted).not.toContain("See them all")
    })

    test("an author or time the provider did not give is left out", () => {
        const html = list([commit("d", { author: null, committedAtUnix: 0 })], 1, shownAt())
        expect(html).not.toContain("pr-commit-meta")
        expect(list([commit("d", { author: null })], 1, shownAt())).toContain(">1 h ago<")
        expect(list([commit("d", { committedAtUnix: 0 })], 1, shownAt())).toContain(">ada<")
    })
})

let dom: { document: FakeDocument; uninstall: () => void }
let transport: ReturnType<typeof installFakeTransport>
let createRoot: typeof import("react-dom/client").createRoot
let answer: () => PullRequestCommitsOutcome = () => ({ kind: "commits", commits: [commit("d")], total: 1 })
const asked: Record<string, unknown>[] = []

beforeAll(async () => {
    dom = installFakeDom()
    transport = installFakeTransport((command, args) => {
        if (command === "get_pull_request_commits") {
            asked.push(args)
            return answer()
        }
        throw new Error(`unexpected command ${command}`)
    })
    createRoot = (await import("react-dom/client")).createRoot
})

afterAll(() => {
    publishShownPullRequest(null)
    transport.uninstall()
    dom.uninstall()
})

describe("the rail's reads", () => {
    test("one read per commits the view rendered, none before it renders and none unlisted", async () => {
        asked.length = 0
        publishShownPullRequest(null)
        const host = dom.document.createElement("div")
        const root = createRoot(host as unknown as Element)
        const text = () => host.textContent
        try {
            await act(async () => root.render(<PullRequestCommitsRail address={address} resolution="listed" />))
            await settle()
            expect(asked).toHaveLength(0)
            expect(text()).toContain("Loading commits…")

            await act(async () => publishShownPullRequest(shownAt()))
            await settle()
            expect(asked).toEqual([{ reference: shownAt().reference, head: HEAD, base: BASE }])
            expect(text()).toContain("Commit d")

            // A new mark re-renders the list and reads nothing.
            await act(async () => publishShownPullRequest(shownAt({ lastMarkedHead: HEAD })))
            await settle()
            expect(asked).toHaveLength(1)

            // A push the view read: a read at the new commits.
            answer = () => ({ kind: "failed", reason: "deferred", untilUnix: null })
            await act(async () => publishShownPullRequest(shownAt({ commits: { head: "e".repeat(40), base: BASE } })))
            await settle()
            expect(asked).toHaveLength(2)
            expect(text()).toContain("GitHub's rate limit holds.")
            expect(text()).toContain("Commits unavailable")
            expect(text()).not.toContain("No commits")

            answer = () => ({ kind: "changed" })
            await act(async () => publishShownPullRequest(shownAt({ commits: { head: "f".repeat(40), base: BASE } })))
            await settle()
            expect(text()).toContain("This pull request changed since it was read.")
            expect(text()).toContain("Commits unavailable")

            // Another pull request's view: nothing read for this one.
            await act(async () => publishShownPullRequest(shownAt({ reference: { ...shownAt().reference, number: 7 } })))
            await settle()
            expect(asked).toHaveLength(3)
            expect(text()).toContain("Loading commits…")

            for (const [resolution, words] of [
                ["notListed", "GitHub no longer lists this pull request"],
                ["providerOff", "GitHub is switched off."],
                ["unavailable", "GitHub's pull requests can't be read"],
                ["pending", "Loading…"],
            ] as const) {
                await act(async () => root.render(<PullRequestCommitsRail address={address} resolution={resolution} />))
                await act(async () => publishShownPullRequest(shownAt({ commits: { head: `${resolution}`.padEnd(40, "0"), base: BASE } })))
                await settle()
                expect(text()).toContain(words)
                if (resolution !== "pending") { expect(text()).toContain("Commits unavailable") }
            }
            expect(asked).toHaveLength(3)
        } finally {
            await act(async () => root.unmount())
        }
    })

    test("a transport that fails reads as a provider that did not answer", async () => {
        asked.length = 0
        answer = () => { throw new Error("boom") }
        publishShownPullRequest(shownAt({ commits: { head: "9".repeat(40), base: BASE } }))
        const host = dom.document.createElement("div")
        const root = createRoot(host as unknown as Element)
        const warn = console.warn
        console.warn = () => {}
        try {
            await act(async () => root.render(<PullRequestCommitsRail address={address} resolution="listed" />))
            await settle()
            expect(host.textContent).toContain("GitHub did not answer.")
            expect(host.textContent).toContain("Commits unavailable")
        } finally {
            console.warn = warn
            await act(async () => root.unmount())
        }
    })

    test("a view showing no detail says why, and reads nothing", async () => {
        asked.length = 0
        answer = () => ({ kind: "commits", commits: [commit("d")], total: 1 })
        publishShownPullRequest(shownAt())
        const host = dom.document.createElement("div")
        const root = createRoot(host as unknown as Element)
        try {
            await act(async () => root.render(<PullRequestCommitsRail address={address} resolution="listed" />))
            await settle()
            expect(host.textContent).toContain("Commit d")
            await act(async () => publishShownPullRequest(shownAt({ commits: null, notice: null })))
            await settle()
            expect(host.textContent).toContain("Commits show once the pull request is read.")
            expect(host.textContent).not.toContain("Commit d")
            await act(async () => publishShownPullRequest(shownAt({ commits: null, notice: "GitHub didn't accept the token" })))
            await settle()
            expect(host.textContent).toContain("Commits unavailable")
            expect(host.textContent).toContain("GitHub didn't accept the token")
            expect(asked).toHaveLength(1)
        } finally {
            await act(async () => root.unmount())
        }
    })

    test("a deferral reads again once it ends, on a timer cleared on unmount", async () => {
        asked.length = 0
        const realSet = globalThis.setTimeout
        const realClear = globalThis.clearTimeout
        // Only the rail's retry is long; React's own short timers run as ever.
        const retries = new Map<number, () => void>()
        let next = 1_000_000
        const g = globalThis as unknown as Record<string, unknown>
        g.setTimeout = ((fn: () => void, ms?: number, ...rest: unknown[]) => {
            if ((ms ?? 0) < 1000) { return realSet(fn, ms, ...rest) }
            retries.set(++next, fn)
            return next
        }) as typeof setTimeout
        g.clearTimeout = ((id: number) => {
            if (!retries.delete(id)) { realClear(id) }
        }) as typeof clearTimeout
        answer = () => ({ kind: "failed", reason: "deferred", untilUnix: Math.floor(Date.now() / 1000) + 60 })
        publishShownPullRequest(shownAt({ commits: { head: "8".repeat(40), base: BASE } }))
        const host = dom.document.createElement("div")
        const root = createRoot(host as unknown as Element)
        try {
            await act(async () => root.render(<PullRequestCommitsRail address={address} resolution="listed" />))
            await settle()
            expect(asked).toHaveLength(1)
            expect(retries.size).toBe(1)
            answer = () => ({ kind: "commits", commits: [commit("8")], total: 1 })
            await act(async () => { for (const retry of Array.from(retries.values())) { retry() } })
            await settle()
            expect(asked).toHaveLength(2)
            expect(host.textContent).toContain("Commit 8")
            expect(retries.size).toBe(0)

            answer = () => ({ kind: "failed", reason: "deferred", untilUnix: Math.floor(Date.now() / 1000) + 60 })
            await act(async () => publishShownPullRequest(shownAt({ commits: { head: "7".repeat(40), base: BASE } })))
            await settle()
            expect(retries.size).toBe(1)
            await act(async () => root.unmount())
            expect(retries.size).toBe(0)
            expect(asked).toHaveLength(3)
        } finally {
            g.setTimeout = realSet
            g.clearTimeout = realClear
            await act(async () => root.unmount())
        }
    })

    test("a commit the desktop cannot open says so in the link-failure toast", async () => {
        const g = globalThis as unknown as { window: Record<string, unknown> }
        g.window.__TAURI_INTERNALS__ = { invoke: () => Promise.reject(new Error("refused")) }
        const host = dom.document.createElement("div")
        dom.document.body.appendChild(host)
        const root = createRoot(host as unknown as Element)
        const warn = console.warn
        console.warn = () => {}
        try {
            await act(async () => root.render(
                <PullRequestCommitList commits={[commit("d")]} total={240} shown={shownAt()} nowUnix={NOW} />,
            ))
            const toasts = () => dom.document.body.findAll("div")
                .filter((element) => element.getAttribute("class") === "markdown-link-failure")
            const link = host.findAll("a").find((anchor) => anchor.getAttribute("class") === "pr-commit-link")!
            expect(link.getAttribute("target")).toBeNull()
            await act(async () => { (reactProps(link).onClick as (event: unknown) => void)({ preventDefault() {} }) })
            await settle()
            expect(toasts()).toHaveLength(1)
            expect(toasts()[0]!.textContent).toBe("Couldn’t open that link")
            const page = host.findAll("button").find((button) => button.textContent === "See them all on GitHub")!
            await act(async () => { (reactProps(page).onClick as () => void)() })
            await settle()
            expect(toasts()).toHaveLength(1)
        } finally {
            console.warn = warn
            await act(async () => root.unmount())
            dom.document.body.removeChild(host)
            delete g.window.__TAURI_INTERNALS__
        }
    })
})

/// The props React keeps on a mounted element, for calling its handlers.
function reactProps(element: FakeElement): Record<string, unknown> {
    const holder = element as unknown as Record<string, unknown>
    for (const key of Reflect.ownKeys(element)) {
        if (typeof key === "string" && key.startsWith("__reactProps$")) {
            return holder[key] as Record<string, unknown>
        }
    }
    throw new Error("the element carries no React props")
}
