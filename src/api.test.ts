import { afterEach, beforeEach, describe, expect, test } from "bun:test"
import { readFileSync } from "node:fs"
import { fileURLToPath } from "node:url"
import {
    abandonReviewOperation,
    createReviewDraft,
    editReviewDraft,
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
    recoverReviewDraft,
    resumeReviewOperation,
    setAppearance,
    setBitbucketCredentials,
    setFileIncluded,
    setFileViewed,
    setGithubToken,
    setPullRequestWindowSize,
    setReviewFileGroups,
    setReviewSkipPatterns,
    startReviewDraftOver,
    submitReview,
} from "./api"
import { shortHash } from "./routing/slug"
import {
    apiDiagnostic, getPrContentLoading, setPrContentLoading, getPullRequestContentImage,
    onPrContentLoadingChanged,
} from "./api"
import { installFakeTransport, FakeEventSource } from "./testing/fakeTransport"
import type { Appearance, DraftItemInput, PullRequestReference } from "./types"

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

    test("diagnostics exclude signed queries, bodies, image data and raw errors", () => {
        for (const [command, parts] of [
            ["get_pull_request_content_image", ["args", "result", "error"]],
            ["get_pull_request_detail", ["result", "error"]],
            ["get_pull_request_file_image", ["result", "error"]],
            ["get_pull_request_file", ["result", "error"]],
        ] as const) {
            for (const part of parts) {
                expect(String(apiDiagnostic(command, part, { source, data: "image-bytes", error: source }))).not.toContain("secret")
                expect(String(apiDiagnostic(command, part, "image-bytes"))).not.toContain("image-bytes")
            }
        }
        expect(apiDiagnostic("get_pr_content_loading", "result", true)).toBe(true)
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
        expect(
            host.sent.map(([command, args]) => [command, (args as { event: string }).event]),
        ).toEqual([
            ["plugin:event|listen", "pull-request-provider-changed"],
            ["plugin:event|listen", "review-progress-changed"],
        ])
        host.callbacks[0]!({ payload: { provider: "github", enabled: false } })
        host.callbacks[1]!({ payload: REFERENCE })
        expect(heard).toEqual([{ provider: "github", enabled: false }, REFERENCE])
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

// The desktop-only review actions and credential setters.
// `pull-request-actions`: *Desktop-Only Pull-Request Reviews*; `settings-view`:
// *Provider Credential Editing Is Desktop-Only*; `web-ui`: *Command Transport
// Mirrors the In-Process Command Surface*. A browser tab must reject locally,
// before `fetch`, while the desktop uses the camelCase contracts `src/types.ts`
// mirrors from Rust by hand.
describe("desktop-only review actions and credential setters", () => {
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

    const ITEMS: DraftItemInput[] = [
        { kind: "newInline", body: "Why this line?", path: "src/api.ts", side: "new", line: 12 },
        { kind: "newReply", body: "Agreed.", target: "PRRT_1" },
    ]

    /// Every guarded wrapper once, as the composer and Settings call it.
    async function sendEach(): Promise<void> {
        await getReviewActionState(REFERENCE)
        await createReviewDraft(REFERENCE)
        await editReviewDraft(REFERENCE, 3, "requestChanges", "Needs work", ITEMS)
        await recoverReviewDraft(REFERENCE, 4)
        await startReviewDraftOver(REFERENCE)
        await submitReview(REFERENCE, 5)
        await resumeReviewOperation(REFERENCE)
        await abandonReviewOperation(REFERENCE)
        await setBitbucketCredentials("ada", "s3cret-token")
        await setGithubToken("ghp_s3cret")
    }

    const SENT: [string, unknown][] = [
        ["get_review_action_state", { reference: REFERENCE }],
        ["create_review_draft", { reference: REFERENCE }],
        [
            "edit_review_draft",
            {
                reference: REFERENCE,
                expectedRevision: 3,
                decision: "requestChanges",
                summary: "Needs work",
                items: ITEMS,
            },
        ],
        ["recover_review_draft", { reference: REFERENCE, expectedRevision: 4 }],
        ["start_review_draft_over", { reference: REFERENCE }],
        ["submit_review", { reference: REFERENCE, expectedRevision: 5 }],
        ["resume_review_operation", { reference: REFERENCE }],
        ["abandon_review_operation", { reference: REFERENCE }],
        ["set_bitbucket_credentials", { username: "ada", apiToken: "s3cret-token" }],
        ["set_github_token", { token: "ghp_s3cret" }],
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

    test("the browser rejects every call locally, before any request", async () => {
        let requests = 0
        g.window = {}
        g.fetch = () => {
            requests += 1
            return Promise.reject(new Error("nothing may be sent"))
        }

        for (const call of [
            () => getReviewActionState(REFERENCE),
            () => createReviewDraft(REFERENCE),
            () => editReviewDraft(REFERENCE, 3, "comment", null, []),
            () => recoverReviewDraft(REFERENCE, 4),
            () => startReviewDraftOver(REFERENCE),
            () => submitReview(REFERENCE, 5),
            () => resumeReviewOperation(REFERENCE),
            () => abandonReviewOperation(REFERENCE),
            () => setBitbucketCredentials("ada", "s3cret-token"),
            () => setGithubToken("ghp_s3cret"),
            () => onReviewActionChanged(() => {}),
        ]) {
            await expect(call()).rejects.toThrow("desktop-only")
        }
        expect(requests).toBe(0)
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

        const invalidation = { kind: "operation", reference: REFERENCE, phase: "paused" }
        callbacks[0]!({ payload: invalidation })
        expect(heard).toEqual([invalidation])
    })
})
