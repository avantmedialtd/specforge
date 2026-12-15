import { afterAll, beforeAll, beforeEach, describe, expect, test } from "bun:test"
import { act } from "react"
import { FakeElement, installFakeDom, type FakeDocument } from "../../testing/fakeDom"
import { installFakeTransport, settle } from "../../testing/fakeTransport"
import type {
    BitbucketConfigView,
    GithubConfigView,
    ReviewSkipPatterns,
} from "../../types"
import { IntegrationsGroup } from "./IntegrationsGroup"

// `settings-view`: *Provider Credential Editing Is Desktop-Only*, *Settings
// Persist by One Rule*, *Opt-In Integration Cards Collapse While Off*; `web-ui`:
// *Desktop-Only Settings Are Hidden in the Web UI*. The native credential
// editor's transactional failures and separate source state, and the browser
// card that keeps its switch and non-secret settings but no credential
// control.

function githubConfig(overrides: Partial<GithubConfigView> = {}): GithubConfigView {
    return {
        enabled: false,
        credentialAvailable: false,
        activeSource: "none",
        storedSource: "none",
        refreshSecs: 60,
        ...overrides,
    }
}

function bitbucketConfig(overrides: Partial<BitbucketConfigView> = {}): BitbucketConfigView {
    return {
        enabled: false,
        credentialAvailable: false,
        activeSource: "none",
        storedSource: "none",
        refreshSecs: 60,
        ...overrides,
    }
}

const NO_PATTERNS: ReviewSkipPatterns = { patterns: [], errors: [] }

let dom: { document: FakeDocument; uninstall: () => void }
let createRoot: typeof import("react-dom/client").createRoot
const g = globalThis as unknown as Record<string, unknown>

beforeAll(async () => {
    dom = installFakeDom()
    g.IS_REACT_ACT_ENVIRONMENT = true
    createRoot = (await import("react-dom/client")).createRoot
})

afterAll(() => {
    delete g.IS_REACT_ACT_ENVIRONMENT
    dom.uninstall()
})

beforeEach(() => {
    delete (g.window as Record<string, unknown>).__TAURI_INTERNALS__
    delete (g.window as Record<string, unknown>).__TAURI_EVENT_PLUGIN_INTERNALS__
})

interface Sent {
    command: string
    args: Record<string, unknown>
}

interface Transport {
    sent: Sent[]
    calls: (command: string) => Sent[]
    uninstall: () => void
}

type Answers = Record<string, (args: Record<string, unknown>) => unknown>

/// The native shell: Tauri's `invoke`, answering each command from `answers`
/// and recording what was sent.
function installDesktop(answers: Answers): Transport {
    const host = g.window as Record<string, unknown>
    const sent: Sent[] = []
    let callbackId = 0
    host.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener: () => {} }
    host.__TAURI_INTERNALS__ = {
        invoke: (command: string, args?: Record<string, unknown>) => {
            sent.push({ command, args: args ?? {} })
            const answer = answers[command]
            if (!answer) { return Promise.resolve(undefined) }
            try {
                return Promise.resolve(answer(args ?? {}))
            } catch (err) {
                return Promise.reject(err)
            }
        },
        transformCallback: () => {
            callbackId += 1
            return callbackId
        },
    }
    return {
        sent,
        calls: (command) => sent.filter((call) => call.command === command),
        uninstall() {
            delete host.__TAURI_INTERNALS__
            delete host.__TAURI_EVENT_PLUGIN_INTERNALS__
        },
    }
}

/// The browser skin: the fake web transport, with the same command names and
/// argument records.
function installBrowser(answers: Answers): Transport {
    const sent: Sent[] = []
    const transport = installFakeTransport((command, args) => {
        sent.push({ command, args })
        const answer = answers[command]
        return answer ? answer(args) : null
    })
    return {
        sent,
        calls: (command) => sent.filter((call) => call.command === command),
        uninstall: transport.uninstall,
    }
}

/// The commands every mount reads, before a test overrides a write.
function baseAnswers(
    github: () => GithubConfigView,
    bitbucket: () => BitbucketConfigView,
    patterns: () => ReviewSkipPatterns = () => NO_PATTERNS,
): Answers {
    return {
        get_github_config: () => github(),
        get_bitbucket_config: () => bitbucket(),
        get_claude_quota_enabled: () => false,
        get_chatgpt_quota_enabled: () => false,
        get_proxy_config: () => ({ enabled: false, variables: [], usable: false }),
        get_review_skip_patterns: () => patterns(),
        get_review_file_groups: () => ({ repositories: [] }),
    }
}

function reactProps(element: FakeElement): Record<string, unknown> {
    const holder = element as unknown as Record<string, unknown>
    for (const key of Reflect.ownKeys(element)) {
        if (typeof key === "string" && key.startsWith("__reactProps$")) {
            return holder[key] as Record<string, unknown>
        }
    }
    for (const key of Reflect.ownKeys(element)) {
        if (typeof key !== "string" || !key.startsWith("__reactFiber$")) { continue }
        const fiber = holder[key] as { memoizedProps?: Record<string, unknown> }
        if (fiber.memoizedProps !== undefined) { return fiber.memoizedProps }
    }
    throw new Error("the element carries no React props")
}

async function fire(element: FakeElement, prop: string, event: unknown): Promise<void> {
    const handler = reactProps(element)[prop]
    if (typeof handler !== "function") { throw new Error(`the element has no ${prop} handler`) }
    await act(async () => {
        ;(handler as (event: unknown) => void)(event)
    })
}

function buttonNamed(container: FakeElement, name: string): FakeElement {
    const found = container.findAll("button").filter((button) => button.textContent === name)
    if (found.length !== 1) {
        throw new Error(`expected one ${name} button, found ${found.length}`)
    }
    return found[0]!
}

function inputById(container: FakeElement, id: string): FakeElement | undefined {
    return container.findAll("input").find((input) => input.getAttribute("id") === id)
}

function inputValue(element: FakeElement): string {
    return (element as unknown as { value?: string }).value ?? ""
}

function switchById(container: FakeElement, id: string): FakeElement {
    const found = inputById(container, id)
    if (!found) { throw new Error(`expected the ${id} switch`) }
    return found
}

async function mount(desktop: boolean) {
    const container = dom.document.createElement("div") as unknown as FakeElement
    const root = createRoot(container as unknown as Element)
    await act(async () => root.render(<IntegrationsGroup desktop={desktop} />))
    await settle()
    return {
        container,
        async unmount() {
            await act(async () => root.unmount())
        },
    }
}

describe("automatic PR loading settings", () => {
    for (const desktop of [false, true]) {
        test(`provider visibility and fixed order (${desktop ? "desktop" : "web"})`, async () => {
            for (const [githubOn, bitbucketOn] of [[false, false], [true, false], [false, true]]) {
                const transport = (desktop ? installDesktop : installBrowser)({
                    ...baseAnswers(() => githubConfig({ enabled: githubOn }), () => bitbucketConfig({ enabled: bitbucketOn })),
                    get_pr_content_loading: () => ({ autoShowImages: true, autoLoadLargeDiffs: false }),
                })
                const mounted = await mount(desktop)
                try {
                    const image = inputById(mounted.container, "settings-auto-show-images")
                    const diff = inputById(mounted.container, "settings-auto-load-large-diffs")
                    expect(!!image).toBe(githubOn || bitbucketOn)
                    expect(!!diff).toBe(githubOn || bitbucketOn)
                    if (image) {
                        const text = mounted.container.textContent
                        expect(text.indexOf("BitBucket pull requests")).toBeLessThan(text.indexOf("Automatically show images"))
                        expect(text.indexOf("Automatically show images")).toBeLessThan(text.indexOf("Automatically load large diffs"))
                        expect(text.indexOf("Automatically load large diffs")).toBeLessThan(text.indexOf("Skip in review"))
                        expect(text).toContain("IP address of the machine running SpecForge")
                        expect((image as unknown as { checked: boolean }).checked).toBe(true)
                        expect((diff as unknown as { checked: boolean }).checked).toBe(false)
                    }
                } finally { await mounted.unmount(); transport.uninstall() }
            }
        })
    }

    test("each switch stores only its own preference and failed saves stay row-local", async () => {
        const pair = { autoShowImages: true, autoLoadLargeDiffs: false }
        let fail = false
        const transport = installBrowser({
            ...baseAnswers(() => githubConfig({ enabled: true }), () => bitbucketConfig()),
            get_pr_content_loading: () => ({ ...pair }),
            set_pr_content_loading: args => {
                if (fail) { throw new Error("disk unavailable") }
                pair[args.preference as keyof typeof pair] = args.enabled as boolean
                return { ...pair }
            },
        })
        const mounted = await mount(false)
        try {
            await fire(switchById(mounted.container, "settings-auto-load-large-diffs"), "onChange", { currentTarget: { checked: true } })
            await settle(1)
            expect(pair).toEqual({ autoShowImages: true, autoLoadLargeDiffs: true })
            expect(transport.calls("set_pr_content_loading")[0].args).toEqual({ preference: "autoLoadLargeDiffs", enabled: true })
            fail = true
            await fire(switchById(mounted.container, "settings-auto-show-images"), "onChange", { currentTarget: { checked: false } })
            await settle(1)
            expect(pair.autoShowImages).toBe(true)
            expect(mounted.container.textContent).toContain("Couldn't save this setting.")
        } finally { await mounted.unmount(); transport.uninstall() }
    })
})

describe("the default file filter", () => {
    const selectOf = (container: FakeElement) =>
        container.findAll("select").find((select) => select.getAttribute("id") === "settings-default-file-filter")

    for (const desktop of [false, true]) {
        test(`sits after the loading switches and before the skip patterns while a provider is on (${desktop ? "desktop" : "web"})`, async () => {
            for (const [githubOn, bitbucketOn] of [[false, false], [true, false], [false, true]]) {
                const transport = (desktop ? installDesktop : installBrowser)({
                    ...baseAnswers(() => githubConfig({ enabled: githubOn }), () => bitbucketConfig({ enabled: bitbucketOn })),
                    get_pr_content_loading: () => ({ autoShowImages: false, autoLoadLargeDiffs: false }),
                    get_default_file_filter: () => "unreviewed",
                })
                const mounted = await mount(desktop)
                try {
                    const select = selectOf(mounted.container)
                    expect(!!select).toBe(githubOn || bitbucketOn)
                    if (select) {
                        const text = mounted.container.textContent
                        expect(text.indexOf("Automatically load large diffs")).toBeLessThan(text.indexOf("Default file filter"))
                        expect(text.indexOf("Default file filter")).toBeLessThan(text.indexOf("Skip in review"))
                        expect(reactProps(select).value).toBe("unreviewed")
                        expect(reactProps(select).disabled).toBe(false)
                        expect(select.findAll("option").map((option) => option.textContent)).toEqual([
                            "All", "Unreviewed", "Changed since review", "Has discussion", "Skipped",
                        ])
                    }
                } finally { await mounted.unmount(); transport.uninstall() }
            }
        })
    }

    test("a choice is stored at once, and a failed save stays on its row showing the stored filter", async () => {
        let stored = "all"
        let fail = false
        const transport = installBrowser({
            ...baseAnswers(() => githubConfig({ enabled: true }), () => bitbucketConfig()),
            get_pr_content_loading: () => ({ autoShowImages: false, autoLoadLargeDiffs: false }),
            get_default_file_filter: () => stored,
            set_default_file_filter: (args) => {
                if (fail) { throw new Error("disk unavailable") }
                stored = args.filter as string
                return null
            },
        })
        const mounted = await mount(false)
        try {
            await fire(selectOf(mounted.container)!, "onChange", { currentTarget: { value: "discussion" } })
            await settle(1)
            expect(transport.calls("set_default_file_filter").map((call) => call.args)).toEqual([{ filter: "discussion" }])
            expect(reactProps(selectOf(mounted.container)!).value).toBe("discussion")
            expect(mounted.container.textContent).not.toContain("Couldn't save this setting.")
            fail = true
            await fire(selectOf(mounted.container)!, "onChange", { currentTarget: { value: "skipped" } })
            await settle(1)
            expect(stored).toBe("discussion")
            expect(reactProps(selectOf(mounted.container)!).value).toBe("discussion")
            expect(mounted.container.textContent).toContain("Couldn't save this setting.")
        } finally { await mounted.unmount(); transport.uninstall() }
    })
})

describe("the review file groups", () => {
    test("show each repository's groups and stored errors, and remove by sending its whole list", async () => {
        let groups = [
            { name: "Tests", patterns: ["*.test.ts", "/(unclosed/"] },
            { name: "Docs", patterns: ["*.md"] },
        ]
        let refuse = false
        const transport = installBrowser({
            ...baseAnswers(() => githubConfig({ enabled: true }), () => bitbucketConfig()),
            get_review_file_groups: () => ({
                repositories: [{
                    repository: "github/acme/api",
                    groups,
                    errors: [{ group: 0, pattern: 1, reason: "the regular expression does not compile: unclosed group" }],
                }],
            }),
            get_github_pull_requests: () => ({
                authored: [{ repoFullName: "Acme/API" }, { repoFullName: "acme/cli" }],
                reviewRequested: [{ repoFullName: "acme/cli" }],
            }),
            get_bitbucket_pull_requests: () => ({ pullRequests: [{ repoFullName: "acme/web" }] }),
            set_review_file_groups: (args) => {
                if (refuse) {
                    return { kind: "refused", refused: [{ group: 0, pattern: null, reason: "the name is empty" }] }
                }
                groups = args.groups as typeof groups
                return { kind: "stored", repository: args.repository, groups }
            },
        })
        const mounted = await mount(false)
        const labelled = (label: string) => {
            const found = mounted.container.findAll("button").filter((button) => button.getAttribute("aria-label") === label)
            if (found.length !== 1) { throw new Error(`expected one ${label} button, found ${found.length}`) }
            return found[0]!
        }
        try {
            const text = mounted.container.textContent
            expect(text.indexOf("Skip in review")).toBeLessThan(text.indexOf("Group in review"))
            expect(text).toContain("acme/api · GitHub")
            expect(inputValue(inputById(mounted.container, "settings-file-group-0-0")!)).toBe("Tests")
            expect(inputValue(inputById(mounted.container, "settings-file-group-0-0-pattern-1")!)).toBe("/(unclosed/")
            expect(inputValue(inputById(mounted.container, "settings-file-group-0-1-pattern-0")!)).toBe("*.md")
            expect(inputById(mounted.container, "settings-file-group-0-1-pattern-add")).toBeDefined()
            expect(inputById(mounted.container, "settings-file-group-0-add")).toBeDefined()
            expect(text).toContain("Left out of grouping: the regular expression does not compile: unclosed group")

            await fire(labelled("Remove /(unclosed/ from Tests"), "onClick", {})
            await settle(1)
            expect(transport.calls("set_review_file_groups")[0].args).toEqual({
                repository: "github/acme/api",
                groups: [{ name: "Tests", patterns: ["*.test.ts"] }, { name: "Docs", patterns: ["*.md"] }],
            })
            expect(inputById(mounted.container, "settings-file-group-0-0-pattern-1")).toBeUndefined()
            expect(mounted.container.textContent).not.toContain("Left out of grouping")

            refuse = true
            await fire(labelled("Remove group Docs"), "onClick", {})
            await settle(1)
            expect(mounted.container.textContent).toContain("Couldn't remove it — group 1: the name is empty")
            expect(inputById(mounted.container, "settings-file-group-0-1")).toBeDefined()

            refuse = false
            await fire(labelled("Remove group Docs"), "onClick", {})
            await settle(1)
            expect(transport.calls("set_review_file_groups")[2].args).toEqual({
                repository: "github/acme/api",
                groups: [{ name: "Tests", patterns: ["*.test.ts"] }],
            })
            expect(inputById(mounted.container, "settings-file-group-0-1")).toBeUndefined()
        } finally { await mounted.unmount(); transport.uninstall() }
    })

    test("move a group by storing the whole list reordered, keeping focus with it", async () => {
        let groups = [
            { name: "Tests", patterns: ["*.test.ts"] },
            { name: "Docs", patterns: ["*.md"] },
            { name: "Generated", patterns: [] as string[] },
        ]
        let answer: "store" | "refuse" | "fail" = "store"
        const transport = installBrowser({
            ...baseAnswers(() => githubConfig({ enabled: true }), () => bitbucketConfig()),
            get_review_file_groups: () => ({
                repositories: [{ repository: "github/acme/api", groups, errors: [] }],
            }),
            set_review_file_groups: (args) => {
                if (answer === "fail") { throw new Error("the settings file is read-only") }
                if (answer === "refuse") {
                    return { kind: "refused", refused: [{ group: 0, pattern: null, reason: "the name is empty" }] }
                }
                groups = args.groups as typeof groups
                return { kind: "stored", repository: args.repository, groups }
            },
        })
        const mounted = await mount(false)
        const labelled = (label: string) => {
            const found = mounted.container.findAll("button").filter((button) => button.getAttribute("aria-label") === label)
            if (found.length !== 1) { throw new Error(`expected one ${label} button, found ${found.length}`) }
            return found[0]!
        }
        const disabled = (label: string) => reactProps(labelled(label)).disabled
        const names = () => [0, 1, 2].map((g) => inputValue(inputById(mounted.container, `settings-file-group-0-${g}`)!))
        try {
            expect(disabled("Move group Tests up")).toBe(true)
            expect(disabled("Move group Tests down")).toBe(false)
            expect(disabled("Move group Docs up")).toBe(false)
            expect(disabled("Move group Generated down")).toBe(true)

            await fire(labelled("Move group Generated up"), "onClick", {})
            await settle(1)
            expect(transport.calls("set_review_file_groups")[0].args).toEqual({
                repository: "github/acme/api",
                groups: [
                    { name: "Tests", patterns: ["*.test.ts"] },
                    { name: "Generated", patterns: [] },
                    { name: "Docs", patterns: ["*.md"] },
                ],
            })
            expect(names()).toEqual(["Tests", "Generated", "Docs"])
            expect(inputValue(inputById(mounted.container, "settings-file-group-0-2-pattern-0")!)).toBe("*.md")
            expect(dom.document.activeElement).toBe(labelled("Move group Generated up"))
            expect(mounted.container.textContent).toContain("Generated moved to place 2 of 3")

            // At the top its Up control is spent, so focus takes the other.
            await fire(labelled("Move group Generated up"), "onClick", {})
            await settle(1)
            expect(names()).toEqual(["Generated", "Tests", "Docs"])
            expect(disabled("Move group Generated up")).toBe(true)
            expect(dom.document.activeElement).toBe(labelled("Move group Generated down"))
            expect(mounted.container.textContent).toContain("Generated moved to place 1 of 3")

            await fire(labelled("Move group Tests down"), "onClick", {})
            await settle(1)
            expect(names()).toEqual(["Generated", "Docs", "Tests"])
            expect(dom.document.activeElement).toBe(labelled("Move group Tests up"))

            answer = "refuse"
            await fire(labelled("Move group Docs up"), "onClick", {})
            await settle(1)
            expect(names()).toEqual(["Generated", "Docs", "Tests"])
            expect(mounted.container.textContent).toContain("Couldn't move it — group 1: the name is empty")
            expect(mounted.container.textContent).not.toContain("moved to place")
            expect(dom.document.activeElement).toBe(labelled("Move group Docs up"))

            answer = "fail"
            await fire(labelled("Move group Docs down"), "onClick", {})
            await settle(1)
            expect(names()).toEqual(["Generated", "Docs", "Tests"])
            expect(mounted.container.textContent).toContain("Couldn't move it — ")
            expect(mounted.container.textContent).toContain("read-only")
            expect(disabled("Move group Docs down")).toBe(false)
            expect(transport.calls("set_review_file_groups")).toHaveLength(5)
        } finally { await mounted.unmount(); transport.uninstall() }
    })

    test("a repository with one group offers no move controls", async () => {
        const transport = installBrowser({
            ...baseAnswers(() => githubConfig({ enabled: true }), () => bitbucketConfig()),
            get_review_file_groups: () => ({
                repositories: [{ repository: "github/acme/api", groups: [{ name: "Tests", patterns: [] }], errors: [] }],
            }),
        })
        const mounted = await mount(false)
        try {
            const labels = mounted.container.findAll("button").map((button) => button.getAttribute("aria-label") ?? "")
            expect(labels).toContain("Remove group Tests")
            expect(labels.filter((label) => label.startsWith("Move group"))).toEqual([])
        } finally { await mounted.unmount(); transport.uninstall() }
    })

    test("offer the listed pull requests' other repositories, and add a block for the one chosen", async () => {
        const transport = installBrowser({
            ...baseAnswers(() => githubConfig({ enabled: true }), () => bitbucketConfig()),
            get_review_file_groups: () => ({
                repositories: [{ repository: "github/acme/api", groups: [{ name: "Tests", patterns: [] }], errors: [] }],
            }),
            get_github_pull_requests: () => ({
                authored: [{ repoFullName: "Acme/API" }, { repoFullName: "acme/cli" }],
                reviewRequested: [{ repoFullName: "acme/cli" }],
            }),
            get_bitbucket_pull_requests: () => ({ pullRequests: [{ repoFullName: "acme/web" }] }),
        })
        const mounted = await mount(false)
        const choice = () => mounted.container.findAll("select")
            .find((select) => select.getAttribute("id") === "settings-file-groups-add-repository")!
        try {
            expect(choice().findAll("option").map((option) => option.textContent)).toEqual([
                "Add groups for a repository…", "acme/web · BitBucket", "acme/cli · GitHub",
            ])
            await fire(choice(), "onChange", { currentTarget: { value: "github/acme/cli" } })
            expect(mounted.container.textContent).toContain("acme/cli · GitHub")
            expect(inputById(mounted.container, "settings-file-group-1-add")).toBeDefined()
            expect(choice().findAll("option").map((option) => option.textContent)).toEqual([
                "Add groups for a repository…", "acme/web · BitBucket",
            ])
            expect(transport.calls("set_review_file_groups")).toHaveLength(0)
        } finally { await mounted.unmount(); transport.uninstall() }
    })

    test("are not offered while no pull-request provider is on", async () => {
        const transport = installBrowser(baseAnswers(() => githubConfig(), () => bitbucketConfig()))
        const mounted = await mount(false)
        try {
            expect(mounted.container.textContent).not.toContain("Group in review")
            expect(transport.calls("get_review_file_groups")).toHaveLength(0)
        } finally { await mounted.unmount(); transport.uninstall() }
    })
})

describe("the native credential editor", () => {
    test("a failed token save reports on the control and re-reads the stored source state", async () => {
        let github = githubConfig({
            enabled: true,
            credentialAvailable: true,
            activeSource: "secure",
            storedSource: "secure",
        })
        const desktop = installDesktop({
            ...baseAnswers(() => github, () => bitbucketConfig()),
            set_github_token: () => {
                throw "the credential store refused it"
            },
        })
        const mounted = await mount(true)
        try {
            const input = inputById(mounted.container, "settings-github-token")
            if (!input) { throw new Error("expected the GitHub token field") }
            await fire(input, "onChange", { target: { value: "ghp_new" } })
            expect(inputValue(input)).toBe("ghp_new")

            await fire(buttonNamed(mounted.container, "Save token"), "onClick", {})
            await settle()

            expect(desktop.calls("set_github_token")[0]?.args).toEqual({ token: "ghp_new" })
            // One read on mount, one after the failed transaction.
            expect(desktop.calls("get_github_config")).toHaveLength(2)
            expect(mounted.container.textContent).toContain(
                "Could not save: the credential store refused it",
            )
            expect(mounted.container.textContent).toContain(
                "the operating-system credential store",
            )
            expect(mounted.container.textContent).not.toContain("Saved.")
            // The field keeps what was typed so the reader can retry, and no
            // secret is ever pre-filled.
            const retry = inputById(mounted.container, "settings-github-token")
            expect(retry && inputValue(retry)).toBe("ghp_new")
        } finally {
            await mounted.unmount()
            desktop.uninstall()
        }
    })

    test("a failed clear reports beside the action and keeps the prior stored source", async () => {
        const github = githubConfig({
            enabled: false,
            credentialAvailable: true,
            activeSource: "secure",
            storedSource: "secure",
        })
        const desktop = installDesktop({
            ...baseAnswers(() => github, () => bitbucketConfig()),
            set_github_token: () => {
                throw "the credential store refused it"
            },
        })
        const mounted = await mount(true)
        try {
            expect(mounted.container.textContent).toContain(
                "A GitHub token is still stored in the operating-system credential store.",
            )
            await fire(buttonNamed(mounted.container, "Remove"), "onClick", {})
            await settle()

            expect(desktop.calls("set_github_token")[0]?.args).toEqual({ token: "" })
            expect(desktop.calls("get_github_config")).toHaveLength(2)
            expect(mounted.container.textContent).toContain(
                "Couldn't remove the token — the credential store refused it",
            )
            expect(mounted.container.textContent).toContain(
                "A GitHub token is still stored in the operating-system credential store.",
            )
            expect(inputById(mounted.container, "settings-github-token")).toBeUndefined()
        } finally {
            await mounted.unmount()
            desktop.uninstall()
        }
    })

    test("clearing a stored token while off leaves an environment override in place", async () => {
        let github = githubConfig({
            enabled: false,
            credentialAvailable: true,
            activeSource: "environment",
            storedSource: "secure",
        })
        const desktop = installDesktop({
            ...baseAnswers(() => github, () => bitbucketConfig()),
            set_github_token: () => {
                github = { ...github, storedSource: "none" }
            },
        })
        const mounted = await mount(true)
        try {
            expect(mounted.container.textContent).toContain(
                "The environment supplies the active credential; a GitHub token is also stored in the operating-system credential store. Removing it leaves the environment credential in use.",
            )
            // Off: no field, instructions or source block.
            expect(inputById(mounted.container, "settings-github-token")).toBeUndefined()

            await fire(buttonNamed(mounted.container, "Remove"), "onClick", {})
            await settle()

            expect(desktop.calls("set_github_token")[0]?.args).toEqual({ token: "" })
            expect(desktop.calls("get_github_config")).toHaveLength(2)
            // Clearing never turns the integration on.
            expect(desktop.calls("set_github_enabled")).toHaveLength(0)
            expect(mounted.container.textContent).not.toContain("also stored")
            expect(switchById(mounted.container, "settings-github-switch")).toBeDefined()
        } finally {
            await mounted.unmount()
            desktop.uninstall()
        }
    })

    test("reports active and stored sources separately, and asks a legacy source to be re-saved", async () => {
        const github = githubConfig({
            enabled: true,
            credentialAvailable: true,
            activeSource: "legacy",
            storedSource: "legacy",
        })
        const desktop = installDesktop(
            baseAnswers(() => github, () => bitbucketConfig()),
        )
        const mounted = await mount(true)
        try {
            expect(mounted.container.textContent).toContain("Active credential")
            expect(mounted.container.textContent).toContain("legacy plaintext settings")
            expect(mounted.container.textContent).toContain("Stored credential")
            expect(mounted.container.textContent).toContain(
                "This GitHub token is stored as legacy plaintext in the settings file.",
            )
            expect(mounted.container.textContent).toContain(
                "review actions need it re-saved in the operating-system credential store",
            )
            // The legacy value is never filled into the field.
            const input = inputById(mounted.container, "settings-github-token")
            expect(input && inputValue(input)).toBe("")
        } finally {
            await mounted.unmount()
            desktop.uninstall()
        }
    })

    test("states the GitHub review scopes and where a token is created", async () => {
        const github = githubConfig({ enabled: true })
        const desktop = installDesktop(
            baseAnswers(() => github, () => bitbucketConfig()),
        )
        const mounted = await mount(true)
        try {
            const text = mounted.container.textContent
            expect(text).toContain("read/write access to Pull requests to submit reviews")
            expect(text).toContain("that scope permits the bounded review writes")
            expect(text).toContain("A read-only token can still power the list and viewer")
            expect(text).toContain("organisation that enforces single sign-on")
            expect(text).toContain("gh auth token")
            expect(text).toContain("https://github.com/settings/personal-access-tokens/new")
            expect(text).toContain("https://github.com/settings/tokens/new")
        } finally {
            await mounted.unmount()
            desktop.uninstall()
        }
    })

    test("states the BitBucket read and write scopes and which rows offer which decisions", async () => {
        const bitbucket = bitbucketConfig({ enabled: true })
        const desktop = installDesktop(
            baseAnswers(() => githubConfig(), () => bitbucket),
        )
        const mounted = await mount(true)
        try {
            const text = mounted.container.textContent
            expect(text).toContain("Jira or Confluence API token is not accepted")
            expect(text).toContain("Workspace membership")
            expect(text).toContain("Repositories")
            expect(text).toContain("Pull requests write scope")
            expect(text).toContain("A read-only token still powers the list and viewer")
            expect(text).toContain("Your own pull requests offer Comment only")
            expect(text).toContain("awaiting your review also offer Approve and Request changes")
            expect(text).not.toContain("authored-only")
            expect(text).toContain("https://id.atlassian.com/manage-profile/security/api-tokens")
        } finally {
            await mounted.unmount()
            desktop.uninstall()
        }
    })

    test("asks a legacy BitBucket pair to be re-saved without filling either field", async () => {
        const bitbucket = bitbucketConfig({
            enabled: true,
            credentialAvailable: true,
            activeSource: "legacy",
            storedSource: "legacy",
        })
        const desktop = installDesktop(
            baseAnswers(() => githubConfig(), () => bitbucket),
        )
        const mounted = await mount(true)
        try {
            expect(mounted.container.textContent).toContain(
                "This BitBucket credential pair is stored as legacy plaintext",
            )
            const username = inputById(mounted.container, "settings-bitbucket-username")
            const token = inputById(mounted.container, "settings-bitbucket-token")
            expect(username && inputValue(username)).toBe("")
            expect(token && inputValue(token)).toBe("")
        } finally {
            await mounted.unmount()
            desktop.uninstall()
        }
    })

    test("shows an environment credential and a stored legacy entry as two sources", async () => {
        const github = githubConfig({
            enabled: true,
            credentialAvailable: true,
            activeSource: "environment",
            storedSource: "legacy",
        })
        const desktop = installDesktop(
            baseAnswers(() => github, () => bitbucketConfig()),
        )
        const mounted = await mount(true)
        try {
            expect(mounted.container.textContent).toContain("environment variables")
            expect(mounted.container.textContent).toContain("legacy plaintext settings")
            // The legacy prompt is about the source in use, so an environment
            // override does not raise it.
            expect(mounted.container.textContent).not.toContain(
                "review actions need it re-saved",
            )
        } finally {
            await mounted.unmount()
            desktop.uninstall()
        }
    })
})

// `settings-view`: *Each Pull-Request Card Sets Its Own Refresh Interval*.
describe("the refresh intervals", () => {
    const field = (container: FakeElement, provider: "github" | "bitbucket") => {
        const found = inputById(container, `settings-${provider}-refresh`)
        if (!found) { throw new Error(`expected the ${provider} refresh field`) }
        return found
    }
    const commit = async (input: () => FakeElement, value: string) => {
        await fire(input(), "onChange", { target: { value } })
        await fire(input(), "onBlur", {})
        await settle()
    }

    for (const host of ["desktop", "browser"] as const) {
        test(`each card stores its own interval on the ${host}, and refuses one out of range`, async () => {
            const github = githubConfig({ enabled: true, refreshSecs: 120 })
            const bitbucket = bitbucketConfig({ enabled: true, refreshSecs: 300 })
            const answers = baseAnswers(() => github, () => bitbucket)
            const transport = host === "desktop" ? installDesktop(answers) : installBrowser(answers)
            const mounted = await mount(host === "desktop")
            try {
                const { container } = mounted
                expect(inputValue(field(container, "github"))).toBe("120")
                expect(inputValue(field(container, "bitbucket"))).toBe("300")

                await commit(() => field(container, "github"), "600")
                expect(transport.calls("set_github_refresh_secs").map((call) => call.args)).toEqual([
                    { secs: 600 },
                ])
                expect(transport.calls("set_bitbucket_refresh_secs")).toHaveLength(0)
                expect(inputValue(field(container, "bitbucket"))).toBe("300")

                await commit(() => field(container, "bitbucket"), "90")
                expect(
                    transport.calls("set_bitbucket_refresh_secs").map((call) => call.args),
                ).toEqual([{ secs: 90 }])
                expect(transport.calls("set_github_refresh_secs")).toHaveLength(1)

                // Below the pollers' floor: refused on the field, nothing sent.
                await commit(() => field(container, "github"), "30")
                expect(transport.calls("set_github_refresh_secs")).toHaveLength(1)
                expect(container.textContent).toContain(
                    "The interval must be a whole number of seconds from 60 to 86400.",
                )
            } finally {
                await mounted.unmount()
                transport.uninstall()
            }
        })
    }

    test("a refused write is reported on its field, which shows the stored interval", async () => {
        const answers = {
            ...baseAnswers(
                () => githubConfig({ enabled: true, refreshSecs: 120 }),
                () => bitbucketConfig(),
            ),
            set_github_refresh_secs: () => {
                throw new Error("the settings file is read-only")
            },
        }
        const desktop = installDesktop(answers)
        const mounted = await mount(true)
        try {
            await commit(() => field(mounted.container, "github"), "600")
            expect(desktop.calls("set_github_refresh_secs")).toHaveLength(1)
            expect(mounted.container.textContent).toContain("the settings file is read-only")
            expect(inputValue(field(mounted.container, "github"))).toBe("120")
        } finally {
            await mounted.unmount()
            desktop.uninstall()
        }
    })

    test("a card that is off offers no interval", async () => {
        const desktop = installDesktop(baseAnswers(() => githubConfig(), () => bitbucketConfig()))
        const mounted = await mount(true)
        try {
            expect(inputById(mounted.container, "settings-github-refresh")).toBeUndefined()
            expect(inputById(mounted.container, "settings-bitbucket-refresh")).toBeUndefined()
        } finally {
            await mounted.unmount()
            desktop.uninstall()
        }
    })
})

describe("the proxy setting", () => {
    function statusOf(container: FakeElement): string | undefined {
        return container
            .findAll("span")
            .find((span) => span.getAttribute("id") === "settings-use-env-proxy-status")?.textContent
    }

    // `outbound-https-trust`: *A Proxy Is Honoured Only on Request* — the
    // switch is on the browser skin too, says what the environment offers,
    // and a refused write puts the stored value back and says so on the row.
    test("shows what the environment offers, saves on change and reports a refused write", async () => {
        let refuse = false
        const browser = installBrowser({
            ...baseAnswers(githubConfig, bitbucketConfig),
            get_proxy_config: () => ({ enabled: false, variables: ["HTTPS_PROXY"], usable: true }),
            set_use_env_proxy: () => {
                if (refuse) { throw new Error("settings.json is damaged") }
                return null
            },
        })
        const mounted = await mount(false)
        try {
            const proxySwitch = () => switchById(mounted.container, "settings-use-env-proxy")
            expect(reactProps(proxySwitch()).checked).toBe(false)
            expect(statusOf(mounted.container)).toBe("HTTPS_PROXY is set and ignored: requests go direct.")

            await fire(proxySwitch(), "onChange", { currentTarget: { checked: true } })
            await settle()
            expect(browser.calls("set_use_env_proxy").map((call) => call.args)).toEqual([{ enabled: true }])
            expect(reactProps(proxySwitch()).checked).toBe(true)
            expect(statusOf(mounted.container)).toBe("Requests go through the proxy HTTPS_PROXY names.")

            refuse = true
            await fire(proxySwitch(), "onChange", { currentTarget: { checked: false } })
            await settle()
            expect(reactProps(proxySwitch()).checked).toBe(true)
            expect(mounted.container.textContent).toContain("Couldn't save this setting")
        } finally {
            await mounted.unmount()
            browser.uninstall()
        }
    })

    test("stays operable, without a status, when the setting cannot be read", async () => {
        const browser = installBrowser({
            ...baseAnswers(githubConfig, bitbucketConfig),
            get_proxy_config: () => {
                throw new Error("unreadable")
            },
        })
        const mounted = await mount(false)
        try {
            const proxySwitch = switchById(mounted.container, "settings-use-env-proxy")
            expect(reactProps(proxySwitch).checked).toBe(false)
            expect(reactProps(proxySwitch).disabled).toBe(false)
            expect(statusOf(mounted.container)).toBeUndefined()
        } finally {
            await mounted.unmount()
            browser.uninstall()
        }
    })
})

describe("the browser integrations", () => {
    test("keep the switches and skip patterns, state no placement and show no credential control", async () => {
        const github = githubConfig({
            enabled: true,
            credentialAvailable: true,
            activeSource: "secure",
            storedSource: "secure",
        })
        const bitbucket = bitbucketConfig({
            enabled: true,
            credentialAvailable: true,
            activeSource: "secure",
            storedSource: "secure",
        })
        const browser = installBrowser(
            baseAnswers(
                () => github,
                () => bitbucket,
                () => ({ patterns: ["**/tests/**"], errors: [] }),
            ),
        )
        const mounted = await mount(false)
        try {
            expect(switchById(mounted.container, "settings-github-switch")).toBeDefined()
            expect(switchById(mounted.container, "settings-bitbucket-switch")).toBeDefined()
            expect(inputById(mounted.container, "settings-github-token")).toBeUndefined()
            expect(inputById(mounted.container, "settings-bitbucket-username")).toBeUndefined()
            expect(inputById(mounted.container, "settings-bitbucket-token")).toBeUndefined()
            expect(
                mounted.container.findAll("button").map((button) => button.textContent),
            ).not.toContain("Save token")
            expect(
                mounted.container.findAll("button").map((button) => button.textContent),
            ).not.toContain("Save credentials")
            // The only Remove here belongs to a skip pattern, a non-secret
            // setting the browser keeps.
            expect(mounted.container.textContent).not.toContain("is still stored")
            expect(mounted.container.textContent).not.toContain(
                "The environment supplies the active credential",
            )
            expect(mounted.container.textContent).not.toContain("Active credential")
            expect(mounted.container.textContent).not.toContain("Stored credential")
            expect(mounted.container.textContent).not.toContain("How to create a token")
            expect(mounted.container.textContent).not.toContain("legacy plaintext")

            // Non-secret settings remain.
            expect(mounted.container.textContent).toContain("Skip in review")
            expect(inputById(mounted.container, "settings-skip-pattern-0")).toBeDefined()

            // A card states no placement and offers no way to Layout: its
            // pull requests are rows of the workspace tree.
            expect(mounted.container.textContent).not.toContain("Panel:")
            expect(
                mounted.container.findAll("button").map((button) => button.textContent),
            ).not.toContain("Change in Layout")

            await fire(switchById(mounted.container, "settings-github-switch"), "onChange", {
                currentTarget: { checked: false },
            })
            await settle()
            expect(browser.calls("set_github_enabled")[0]?.args).toEqual({ enabled: false })
        } finally {
            await mounted.unmount()
            browser.uninstall()
        }
    })

    test("say credentials are managed in the desktop app when none can power the integration", async () => {
        const github = githubConfig({
            enabled: true,
            credentialAvailable: false,
            activeSource: "none",
            storedSource: "none",
        })
        const bitbucket = bitbucketConfig({
            enabled: true,
            credentialAvailable: false,
            activeSource: "none",
            storedSource: "none",
        })
        const browser = installBrowser(baseAnswers(() => github, () => bitbucket))
        const mounted = await mount(false)
        try {
            const guidance = "Credentials are managed in the desktop app"
            expect(mounted.container.textContent.split(guidance).length - 1).toBe(2)
            expect(inputById(mounted.container, "settings-github-token")).toBeUndefined()
            expect(inputById(mounted.container, "settings-bitbucket-token")).toBeUndefined()
            expect(
                mounted.container.findAll("button").map((button) => button.textContent),
            ).not.toContain("Save token")
            expect(
                mounted.container.findAll("button").map((button) => button.textContent),
            ).not.toContain("Save credentials")
        } finally {
            await mounted.unmount()
            browser.uninstall()
        }
    })
})
