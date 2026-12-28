import { afterEach, beforeEach, describe, expect, test } from "bun:test"
import { readFileSync } from "node:fs"
import { fileURLToPath } from "node:url"
import {
    actOnPullRequest,
    getAppearance,
    getPullRequestDetail,
    getPullRequestFile,
    getReviewActionState,
    getReviewProgress,
    getReviewFileGroups,
    getReviewSkipPatterns,
    onAppearanceChanged,
    onPullRequestProviderChanged,
    onReviewActionChanged,
    onReviewProgressChanged,
    onReviewSkipPatternsChanged,
    openPullRequestLink,
    openPullRequestWindow,
    setAppearance,
    setBitbucketCredentials,
    setFileIncluded,
    setFileViewed,
    setGithubToken,
    setPullRequestWindowSize,
    setReviewFileGroups,
    setReviewSkipPatterns,
} from "./api"
import { shortHash } from "./routing/slug"
import {
    apiDiagnostic, getPrContentLoading, setPrContentLoading, getPullRequestContentImage,
    onPrContentLoadingChanged, getDefaultFileFilter, setDefaultFileFilter, onDefaultFileFilterChanged,
    getPullRequestSeen, updatePullRequestSeen, onPullRequestSeenChanged,
} from "./api"
import { installFakeTransport, FakeEventSource } from "./testing/fakeTransport"
import type { Appearance, PullRequestAction, PullRequestReference } from "./types"

// The tree's collapse-state surface is asserted against the source text: what
// matters is that no wrapper EXISTS to be called, not what one would do if it
// did.
const API_SOURCE = readFileSync(
    fileURLToPath(new URL("./api.ts", import.meta.url)),
    "utf8",
)

describe("PR content loading transport contract and privacy", () => {
    const reference: PullRequestReference = { provider: "github", owner: "acme", repo: "api", number: 42 }
    const source = "https://images.example/a.png?sig=secret"

    test("web commands preserve argument keys and effective outcomes, and notices are shared", async () => {
        const args: unknown[] = []
        const pair = { autoShowImages: true, autoLoadLargeDiffs: false }
        const transport = installFakeTransport((command, arguments_) => {
            args.push([command, arguments_])
            return command === "get_pull_request_content_image" ? { kind: "stale" } : pair
        })
        let unlisten: (() => void) | undefined
        try {
            expect(await getPrContentLoading()).toEqual(pair)
            expect(await setPrContentLoading("autoShowImages", true)).toEqual(pair)
            expect(await getPullRequestContentImage(reference, "body-sha256", source)).toEqual({ kind: "stale" })
            expect(args).toEqual([
                ["get_pr_content_loading", {}],
                ["set_pr_content_loading", { preference: "autoShowImages", enabled: true }],
                ["get_pull_request_content_image", { reference, bodyDigest: "body-sha256", source }],
            ])
            const heard: unknown[] = []
            unlisten = await onPrContentLoadingChanged(p => heard.push(p))
            FakeEventSource.current!.emit("pr-content-loading-changed", pair)
            expect(heard).toEqual([pair])
        } finally {
            unlisten?.()
            transport.uninstall()
        }
    })

    test("the default file filter reads, writes under `filter` and is heard as a bare value", async () => {
        const args: unknown[] = []
        const transport = installFakeTransport((command, arguments_) => {
            args.push([command, arguments_])
            return command === "get_default_file_filter" ? "unreviewed" : null
        })
        let unlisten: (() => void) | undefined
        try {
            expect(await getDefaultFileFilter()).toBe("unreviewed")
            await setDefaultFileFilter("skipped")
            expect(args).toEqual([
                ["get_default_file_filter", {}],
                ["set_default_file_filter", { filter: "skipped" }],
            ])
            const heard: unknown[] = []
            unlisten = await onDefaultFileFilterChanged((filter) => heard.push(filter))
            FakeEventSource.current!.emit("default-file-filter-changed", "discussion")
            expect(heard).toEqual(["discussion"])
        } finally {
            unlisten?.()
            transport.uninstall()
        }
    })

    test("diagnostics exclude signed queries, bodies, image data and raw errors", () => {
        for (const [command, parts] of [
            ["read_workspace_file", ["result"]],
            ["get_pull_request_content_image", ["args", "result", "error"]],
            ["get_pull_request_detail", ["result", "error"]],
            ["get_pull_request_file_image", ["result", "error"]],
            ["get_pull_request_file_text", ["result", "error"]],
            ["get_pull_request_commits", ["result", "error"]],
            ["get_pull_request_file", ["result", "error"]],
        ] as const) {
            for (const part of parts) {
                expect(String(apiDiagnostic(command, part, { source, data: "image-bytes", error: source }))).not.toContain("secret")
                expect(String(apiDiagnostic(command, part, "image-bytes"))).not.toContain("image-bytes")
            }
        }
        expect(apiDiagnostic("get_pr_content_loading", "result", true)).toBe(true)
    })

    // What a reviewer writes is theirs to post, not a console's to keep.
    test("diagnostics show an action's kind and never what it says", () => {
        const prose = "unposted prose"
        const shown = JSON.stringify(apiDiagnostic("act_on_pull_request", "args", {
            reference,
            action: { kind: "addInlineComment", path: "src/a.ts", side: "new", line: 3, body: prose },
        }))
        expect(shown).not.toContain(prose)
        expect(JSON.parse(shown)).toEqual({ reference, action: { kind: "addInlineComment" } })
        expect(apiDiagnostic("act_on_pull_request", "args", null))
            .toEqual({ reference: undefined, action: { kind: undefined } })

        // What names no prose stays readable.
        const read = { reference }
        expect(apiDiagnostic("get_review_action_state", "args", read)).toBe(read)
        expect(apiDiagnostic("act_on_pull_request", "result", null)).toBeNull()
        expect(apiDiagnostic("set_file_viewed", "error", "refused")).toBe("refused")
    })

    test("raw embedded-image transport errors never reach UI diagnostics either", async () => {
        const transport = installFakeTransport(() => { throw new Error(source) })
        try {
            await expect(getPullRequestContentImage(reference, "digest", source))
                .rejects.toThrow("The embedded image could not be read")
        } finally { transport.uninstall() }
    })
})

describe("the tree's collapse-state wrappers are gone", () => {
    // Top-level disclosure is session-only (design D6), so a reveal has no
    // settings API left to call — which is what makes `view-routing`'s
    // *Navigation Reveal Is Transient* ("no settings write is performed as a
    // result of the reveal") true by construction rather than by review.
    //
    // The Rust handlers, the Tauri dispatch arms and the settings fields stay
    // in place on purpose, so an existing settings file still parses; this
    // pins only that the FRONTEND can no longer reach them.
    test.each([
        "getCollapsedTreeNodeIds",
        "setCollapsedTreeNodeIds",
        "getExpandedTreeNodeIds",
        "setExpandedTreeNodeIds",
    ])("%s is not exported from src/api.ts", (name) => {
        expect(API_SOURCE).not.toContain(`export async function ${name}`)
        expect(API_SOURCE).not.toContain(`export function ${name}`)
    })

    test.each([
        "get_collapsed_tree_node_ids",
        "set_collapsed_tree_node_ids",
        "get_expanded_tree_node_ids",
        "set_expanded_tree_node_ids",
    ])("the %s command is never invoked", (command) => {
        expect(API_SOURCE).not.toContain(`invokeLogged<string[]>("${command}")`)
        expect(API_SOURCE).not.toContain(`invokeLogged<void>("${command}"`)
    })
})

// The pull-request window, its links and its notices, on each host. There is
// no codegen, so these pin the command names and argument shapes the desktop
// handlers deserialise, and that the browser skin never sends the desktop-only
// commands at all (`pull-request-viewer`: *Pull-Request Window*, *Desktop Link
// Opener*, *Pull-Request Window Geometry*, *Provider Enabled Flags Stay
// Current*, *Review Progress*).
describe("the pull-request window, its links and its notices", () => {
    const g = globalThis as unknown as Record<string, unknown>
    let saved: { hadWindow: boolean; window: unknown; fetch: unknown }

    beforeEach(() => {
        saved = { hadWindow: "window" in g, window: g.window, fetch: g.fetch }
    })

    afterEach(() => {
        if (saved.hadWindow) { g.window = saved.window }
        else { delete g.window }
        g.fetch = saved.fetch
    })

    /// The desktop host: Tauri's internals, recording each command sent and
    /// each event callback registered.
    function desktop() {
        const sent: [string, unknown][] = []
        const callbacks: ((event: { payload: unknown }) => void)[] = []
        g.window = {
            __TAURI_INTERNALS__: {
                invoke: (command: string, args: unknown) => {
                    sent.push([command, args])
                    return Promise.resolve(callbacks.length)
                },
                transformCallback: (callback: (event: { payload: unknown }) => void) => {
                    callbacks.push(callback)
                    return callbacks.length
                },
            },
        }
        return { sent, callbacks }
    }

    /// The browser skin: a `window.open` that records the tab it opens and
    /// whether that tab was focused, and a transport that records anything
    /// sent.
    function browser() {
        const opened: string[] = []
        const focused: string[] = []
        const sent: string[] = []
        g.window = {
            open: (url: string, name: string) => {
                opened.push(`${url} ${name}`)
                return { focus: () => focused.push(name) }
            },
        }
        g.fetch = (_input: unknown, init?: { body?: string }) => {
            sent.push(String(init?.body))
            return Promise.reject(new Error("nothing may be sent"))
        }
        return { opened, focused, sent }
    }

    const PATH = "/pr/github/acme/api/42"
    const TITLE = "#42 Add rate limits — acme/api"
    const REFERENCE: PullRequestReference = {
        provider: "github",
        owner: "acme",
        repo: "api",
        number: 42,
    }

    test("desktop PR content commands use the same typed wire arguments", async () => {
        const host = desktop()
        await getPrContentLoading()
        await setPrContentLoading("autoLoadLargeDiffs", true)
        await getPullRequestContentImage(REFERENCE, "body-digest", "https://images.example/a?sig=secret")
        expect(host.sent).toEqual([
            ["get_pr_content_loading", {}],
            ["set_pr_content_loading", { preference: "autoLoadLargeDiffs", enabled: true }],
            ["get_pull_request_content_image", {
                reference: REFERENCE, bodyDigest: "body-digest", source: "https://images.example/a?sig=secret",
            }],
        ])
    })

    test("the desktop opens the window through its command, inside the click", () => {
        const host = desktop()
        openPullRequestWindow(PATH, TITLE)
        expect(host.sent).toEqual([
            ["open_pull_request_window", { addressPath: PATH, title: TITLE }],
        ])
    })

    test("the browser skin opens the pull request's own tab, named from its path, and focuses it", () => {
        const host = browser()
        openPullRequestWindow(PATH, TITLE)
        const name = `specforge-pull-request:${shortHash(PATH)}`
        expect(host.opened).toEqual([`${PATH}?pullRequest=1 ${name}`])
        expect(host.focused).toEqual([name])
        expect(host.sent).toEqual([])
    })

    test("a link opens on the desktop through the reference and the href alone", async () => {
        const host = desktop()
        await openPullRequestLink(REFERENCE, "https://docs.example/guide")
        expect(host.sent).toEqual([
            [
                "open_pull_request_link",
                { reference: REFERENCE, href: "https://docs.example/guide" },
            ],
        ])
    })

    test("the browser skin never sends the link opener, and nothing opens", async () => {
        const host = browser()
        await expect(
            openPullRequestLink(REFERENCE, "https://docs.example/guide"),
        ).rejects.toThrow()
        expect(host.sent).toEqual([])
    })

    test("the window's size is saved on the desktop only", async () => {
        const host = desktop()
        await setPullRequestWindowSize(1280, 860)
        expect(host.sent).toEqual([
            ["set_pull_request_window_size", { width: 1280, height: 860 }],
        ])

        const skin = browser()
        await setPullRequestWindowSize(1280, 860)
        expect(skin.sent).toEqual([])
    })

    test("each notice is heard under its own name, with its payload", async () => {
        const host = desktop()
        const heard: unknown[] = []
        await onPullRequestProviderChanged((payload) => heard.push(payload))
        await onReviewProgressChanged((reference) => heard.push(reference))
        await onPullRequestSeenChanged((change) => heard.push(change))
        expect(
            host.sent.map(([command, args]) => [command, (args as { event: string }).event]),
        ).toEqual([
            ["plugin:event|listen", "pull-request-provider-changed"],
            ["plugin:event|listen", "review-progress-changed"],
            ["plugin:event|listen", "pull-request-seen-changed"],
        ])
        host.callbacks[0]!({ payload: { provider: "github", enabled: false } })
        host.callbacks[1]!({ payload: REFERENCE })
        const change = { set: [["bitbucket/acme/api/7", "none:0,0,0,0,0"]], remove: ["github/acme/api/1"] }
        host.callbacks[2]!({ payload: change })
        expect(heard).toEqual([{ provider: "github", enabled: false }, REFERENCE, change])
    })
})

// The four pull-request commands both transports serve. There is no codegen,
// so these pin each command's name and the camelCase arguments its desktop
// handler and its web dispatch arm deserialise (`pull-request-viewer`: *Detail
// Reads Are Scoped to the Snapshot*, *Review Progress*).
describe("the pull-request commands both transports serve", () => {
    const g = globalThis as unknown as Record<string, unknown>
    let saved: { hadWindow: boolean; window: unknown; fetch: unknown }

    beforeEach(() => {
        saved = { hadWindow: "window" in g, window: g.window, fetch: g.fetch }
    })

    afterEach(() => {
        if (saved.hadWindow) { g.window = saved.window }
        else { delete g.window }
        g.fetch = saved.fetch
    })

    const REFERENCE: PullRequestReference = {
        provider: "bitbucket",
        owner: "acme",
        repo: "api",
        number: 7,
    }

    /// Each command once, as the view and Settings send it.
    async function sendEach(): Promise<void> {
        await getPullRequestDetail(REFERENCE, true, false)
        await getPullRequestFile(REFERENCE, "src/api.ts", "head1", "base1")
        await getReviewProgress(REFERENCE)
        await getPullRequestSeen()
        await updatePullRequestSeen({
            seed: [["github/acme/api/1", "passing:0,0,0,0,0"]],
            adopt: [["github/acme/api/2", "pending:0,0,0,0,0", "pending:0,0,0,0,0:abc:1:2"]],
            set: [["bitbucket/acme/api/7", "none:0,0,0,0,0:abc:1:2"]],
            remove: ["github/acme/api/9"],
        })
        await setFileViewed(REFERENCE, "src/api.ts", true, "head1", "base1")
        await setFileIncluded(REFERENCE, "tests/api.rs", false, "head1", "base1")
        await setReviewSkipPatterns(["**/tests/**", "/^docs//"])
        await setReviewSkipPatterns([])
        await getReviewFileGroups()
        await setReviewFileGroups("github/acme/api", [{ name: "Tests", patterns: ["**/tests/**"] }])
    }

    const SENT: [string, unknown][] = [
        ["get_pull_request_detail", { reference: REFERENCE, manual: true, cachedOnly: false }],
        [
            "get_pull_request_file",
            { reference: REFERENCE, path: "src/api.ts", head: "head1", base: "base1" },
        ],
        ["get_review_progress", { reference: REFERENCE }],
        ["get_pull_request_seen", {}],
        [
            "update_pull_request_seen",
            {
                update: {
                    seed: [["github/acme/api/1", "passing:0,0,0,0,0"]],
                    adopt: [["github/acme/api/2", "pending:0,0,0,0,0", "pending:0,0,0,0,0:abc:1:2"]],
                    set: [["bitbucket/acme/api/7", "none:0,0,0,0,0:abc:1:2"]],
                    remove: ["github/acme/api/9"],
                },
            },
        ],
        [
            "set_file_viewed",
            { reference: REFERENCE, path: "src/api.ts", viewed: true, head: "head1", base: "base1" },
        ],
        [
            "set_file_included",
            {
                reference: REFERENCE,
                path: "tests/api.rs",
                included: false,
                head: "head1",
                base: "base1",
            },
        ],
        ["set_review_skip_patterns", { patterns: ["**/tests/**", "/^docs//"] }],
        // Removing every pattern sends the empty list, never null.
        ["set_review_skip_patterns", { patterns: [] }],
        ["get_review_file_groups", {}],
        [
            "set_review_file_groups",
            { repository: "github/acme/api", groups: [{ name: "Tests", patterns: ["**/tests/**"] }] },
        ],
    ]

    test("the desktop invokes each command with its camelCase arguments", async () => {
        const sent: [string, unknown][] = []
        g.window = {
            __TAURI_INTERNALS__: {
                invoke: (command: string, args: unknown) => {
                    sent.push([command, args])
                    return Promise.resolve(null)
                },
            },
        }
        await sendEach()
        expect(sent).toEqual(SENT)
    })

    test("the browser skin posts the same commands and arguments to the web transport", async () => {
        const sent: unknown[] = []
        g.window = {}
        g.fetch = (_input: unknown, init?: { body?: string }) => {
            sent.push(JSON.parse(String(init?.body)))
            return Promise.resolve({ ok: true, json: () => Promise.resolve(null) })
        }
        await sendEach()
        expect(sent).toEqual(SENT.map(([command, args]) => ({ command, args })))
    })

    // `pull-request-viewer`: *Review Skip Patterns*: the getter takes no
    // arguments on either host, and the change event is heard under its own
    // name with the list it carries.
    test("the skip patterns' getter and event, on each host", async () => {
        const sent: unknown[] = []
        const callbacks: ((event: { payload: unknown }) => void)[] = []
        g.window = {
            __TAURI_INTERNALS__: {
                invoke: (command: string, args: unknown) => {
                    sent.push([command, args])
                    return Promise.resolve(callbacks.length)
                },
                transformCallback: (callback: (event: { payload: unknown }) => void) => {
                    callbacks.push(callback)
                    return callbacks.length
                },
            },
        }
        await getReviewSkipPatterns()
        const heard: unknown[] = []
        await onReviewSkipPatternsChanged((payload) => heard.push(payload))
        expect(sent[0]).toEqual(["get_review_skip_patterns", {}])
        expect((sent[1] as [string, { event: string }])[1].event).toBe(
            "review-skip-patterns-changed",
        )
        const payload = { patterns: ["docs/**"] }
        callbacks[0]!({ payload })
        expect(heard).toEqual([payload])

        const posted: unknown[] = []
        g.window = {}
        g.fetch = (_input: unknown, init?: { body?: string }) => {
            posted.push(JSON.parse(String(init?.body)))
            return Promise.resolve({ ok: true, json: () => Promise.resolve(null) })
        }
        await getReviewSkipPatterns()
        expect(posted).toEqual([{ command: "get_review_skip_patterns", args: {} }])
    })
})

// The appearance pair both transports serve (`theme-system`: *The Appearance
// Persists and Reaches Every Window*; `settings-view`: *Appearance is offered
// in the browser skin*). No codegen, so these pin the command names, the
// `{ appearance }` argument both `set_appearance` handlers deserialise, and the
// notice's name.
describe("the appearance commands and notice, on each host", () => {
    const g = globalThis as unknown as Record<string, unknown>
    let saved: { hadWindow: boolean; window: unknown; fetch: unknown }

    beforeEach(() => {
        saved = { hadWindow: "window" in g, window: g.window, fetch: g.fetch }
    })

    afterEach(() => {
        if (saved.hadWindow) { g.window = saved.window }
        else { delete g.window }
        g.fetch = saved.fetch
    })

    const CHOSEN: Appearance = { theme: "blueprint", scheme: "dark" }

    test("the desktop invokes both commands and hears the notice under its own name", async () => {
        const sent: [string, unknown][] = []
        const callbacks: ((event: { payload: unknown }) => void)[] = []
        g.window = {
            __TAURI_INTERNALS__: {
                invoke: (command: string, args: unknown) => {
                    sent.push([command, args])
                    return Promise.resolve(callbacks.length)
                },
                transformCallback: (callback: (event: { payload: unknown }) => void) => {
                    callbacks.push(callback)
                    return callbacks.length
                },
            },
        }
        await getAppearance()
        await setAppearance(CHOSEN)
        const heard: unknown[] = []
        await onAppearanceChanged((appearance) => heard.push(appearance))

        expect(sent[0]).toEqual(["get_appearance", {}])
        expect(sent[1]).toEqual(["set_appearance", { appearance: CHOSEN }])
        expect((sent[2] as [string, { event: string }])[1].event).toBe("appearance-changed")
        callbacks[0]!({ payload: CHOSEN })
        expect(heard).toEqual([CHOSEN])
    })

    test("the browser skin posts the same commands and arguments", async () => {
        const posted: unknown[] = []
        g.window = {}
        g.fetch = (_input: unknown, init?: { body?: string }) => {
            posted.push(JSON.parse(String(init?.body)))
            return Promise.resolve({ ok: true, json: () => Promise.resolve(null) })
        }
        await getAppearance()
        await setAppearance(CHOSEN)
        expect(posted).toEqual([
            { command: "get_appearance", args: {} },
            { command: "set_appearance", args: { appearance: CHOSEN } },
        ])
    })
})

// The review actions and the credential setters.
// `pull-request-actions`; `settings-view`: *Provider Credential Editing Is
// Desktop-Only*; `web-ui`: *Command Transport Mirrors the Desktop Command
// Surface*. Both review commands cross both transports with the camelCase
// contracts `src/types.ts` mirrors from Rust by hand, and neither checks its
// host. A credential is still set on the desktop only.
describe("review actions and credential setters, on each host", () => {
    const g = globalThis as unknown as Record<string, unknown>
    let saved: { hadWindow: boolean; window: unknown; fetch: unknown }

    beforeEach(() => {
        saved = { hadWindow: "window" in g, window: g.window, fetch: g.fetch }
    })

    afterEach(() => {
        if (saved.hadWindow) { g.window = saved.window }
        else { delete g.window }
        g.fetch = saved.fetch
    })

    const REFERENCE: PullRequestReference = {
        provider: "github",
        owner: "acme",
        repo: "api",
        number: 42,
    }

    const ACTIONS: PullRequestAction[] = [
        { kind: "addInlineComment", path: "src/api.ts", side: "new", line: 12, startLine: 10, body: "Why this line?" },
        { kind: "replyToThread", threadId: "PRRT_1", body: "Agreed." },
        { kind: "submitReview", decision: "requestChanges", body: "Needs work" },
        { kind: "submitReview", decision: "approve" },
    ]

    /// The two commands both transports serve, as the view calls them.
    async function sendShared(): Promise<void> {
        await getReviewActionState(REFERENCE)
        for (const action of ACTIONS) { await actOnPullRequest(REFERENCE, action) }
    }

    const SHARED: [string, unknown][] = [
        ["get_review_action_state", { reference: REFERENCE }],
        ...ACTIONS.map((action): [string, unknown] =>
            ["act_on_pull_request", { reference: REFERENCE, action }]),
    ]

    /// The desktop host, recording each command its shell is sent.
    function desktop(): [string, unknown][] {
        const sent: [string, unknown][] = []
        g.window = {
            __TAURI_INTERNALS__: {
                invoke: (command: string, args: unknown) => {
                    sent.push([command, args])
                    return Promise.resolve(null)
                },
            },
        }
        return sent
    }

    /// The browser skin, recording each request posted and answering it with
    /// `reply`'s status and JSON body.
    function browser(
        reply: (command: string) => { status: number; body: unknown } = () => ({
            status: 200,
            body: null,
        }),
    ): { command: string; args: unknown }[] {
        const posted: { command: string; args: unknown }[] = []
        g.window = {}
        g.fetch = (_input: unknown, init?: { body?: string }) => {
            const request = JSON.parse(String(init?.body)) as { command: string; args: unknown }
            posted.push(request)
            const { status, body } = reply(request.command)
            return Promise.resolve({
                ok: status >= 200 && status < 300,
                status,
                json: () => Promise.resolve(body),
            })
        }
        return posted
    }

    test("the desktop invokes each command with its camelCase arguments", async () => {
        const sent = desktop()
        await sendShared()
        await setBitbucketCredentials("ada", "s3cret-token")
        await setGithubToken("ghp_s3cret")
        expect(sent).toEqual([
            ...SHARED,
            ["set_bitbucket_credentials", { username: "ada", apiToken: "s3cret-token" }],
            ["set_github_token", { token: "ghp_s3cret" }],
        ])
    })

    test("the browser posts the shared commands with the same arguments", async () => {
        const posted = browser()
        await sendShared()
        expect(posted).toEqual(SHARED.map(([command, args]) => ({ command, args })))
    })

    test("the browser still rejects both credential setters locally", async () => {
        const posted = browser()
        for (const call of [
            () => setBitbucketCredentials("ada", "s3cret-token"),
            () => setGithubToken("ghp_s3cret"),
        ]) {
            await expect(call()).rejects.toThrow("desktop-only")
        }
        expect(posted).toEqual([])
    })

    // `web-ui`: a refused review action answers 422 with the refusal beside
    // the error text, and the wrapper rejects with that object itself, which
    // is what a rejected desktop command hands the same caller.
    test("a refused action rejects with its structured refusal, as on the desktop", async () => {
        const refusal = { kind: "staleAnchor" }
        browser(() => ({
            status: 422,
            body: { error: "the line is not in the pull request as last read", refusal },
        }))
        let thrown: unknown
        try {
            await actOnPullRequest(REFERENCE, ACTIONS[0]!)
        } catch (err) {
            thrown = err
        }
        expect(thrown).toEqual(refusal)
        expect(thrown).not.toBeInstanceOf(Error)
    })

    test("a failure with no refusal object rejects with the server's words", async () => {
        // A server that does not offer review actions answers 403.
        browser(() => ({
            status: 403,
            body: { error: "review actions are off on this address" },
        }))
        const refused = getReviewActionState(REFERENCE).catch((err: unknown) => err)
        expect(await refused).toBeInstanceOf(Error)
        expect(String(await refused)).toContain("review actions are off on this address")

        // A `refusal` that is not an object is not a refusal.
        for (const refusal of ["staleAnchor", null]) {
            browser(() => ({ status: 422, body: { error: "refused", refusal } }))
            await expect(actOnPullRequest(REFERENCE, ACTIONS[1]!)).rejects.toThrow("refused")
        }
    })

    test("the desktop hears the action event under its own name, with its invalidation", async () => {
        const sent: [string, unknown][] = []
        const callbacks: ((event: { payload: unknown }) => void)[] = []
        g.window = {
            __TAURI_INTERNALS__: {
                invoke: (command: string, args: unknown) => {
                    sent.push([command, args])
                    return Promise.resolve(callbacks.length)
                },
                transformCallback: (callback: (event: { payload: unknown }) => void) => {
                    callbacks.push(callback)
                    return callbacks.length
                },
            },
        }

        const heard: unknown[] = []
        await onReviewActionChanged((invalidation) => heard.push(invalidation))
        expect(sent.map(([command, args]) => [command, (args as { event: string }).event])).toEqual([
            ["plugin:event|listen", "review-action-changed"],
        ])

        const invalidation = { reference: REFERENCE }
        callbacks[0]!({ payload: invalidation })
        expect(heard).toEqual([invalidation])
    })

    test("a browser tab hears the action event on the event stream, with its invalidation", async () => {
        const transport = installFakeTransport(() => null)
        let unlisten: (() => void) | undefined
        try {
            const heard: unknown[] = []
            unlisten = await onReviewActionChanged((invalidation) => heard.push(invalidation))
            const invalidation = { reference: REFERENCE }
            FakeEventSource.current!.emit("review-action-changed", invalidation)
            FakeEventSource.current!.emit("review-progress-changed", REFERENCE)
            expect(heard).toEqual([invalidation])
            expect(transport.calls).toEqual([])
        } finally {
            unlisten?.()
            transport.uninstall()
        }
    })
})
