import { afterAll, beforeAll, describe, expect, test } from "bun:test"
import { act } from "react"
import { loadedMath, resetMathEngineForTest } from "../mathEngine"
import { installFakeDom, type FakeDocument, type FakeElement } from "../testing/fakeDom"
import { FakeEventSource, installFakeTransport, settle } from "../testing/fakeTransport"
import { MarkdownView } from "./MarkdownView"
import { PullRequestLoadingProvider } from "./PullRequestLoadingContext"

// `spec-browser`: *Surfaces and Rendering Engines Load on Demand*: a
// document whose maths engine cannot be loaded stops waiting for it and shows
// its maths as code, rather than staying blank. Mounted through
// `react-dom/client` on the fake DOM, since the wait and its end are effects.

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
    resetMathEngineForTest()
    dom.uninstall()
})

describe("MarkdownView maths", () => {
    test("a failed engine load renders the maths as code", async () => {
        let attempts = 0
        resetMathEngineForTest(() => {
            attempts += 1
            return Promise.reject(new Error("chunk unavailable"))
        })
        const container = dom.document.createElement("div")
        const root = createRoot(container as unknown as Element)
        const { warn } = console
        console.warn = () => {}
        try {
            await act(async () =>
                root.render(<MarkdownView content={"$$x^2$$"} root="/ws" basePath="a.md" />),
            )
            // While the load is pending, nothing: never the source.
            expect(container.textContent).not.toContain("$$")
            await settle()
            expect(attempts).toBe(1)
            expect(loadedMath()).toBeNull()
            const codes = container.findAll("code")
            expect(codes).toHaveLength(1)
            expect(codes[0]!.getAttribute("class")).toContain("language-math")
            expect(codes[0]!.textContent).toBe("x^2")
            expect(container.textContent).not.toContain("$$")
        } finally {
            await act(async () => root.unmount())
            console.warn = warn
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

// The toast is fixed to the window, so it renders into `body`: a query
// container around the document (the diff view, the pull-request Files
// panel) would otherwise be its containing block.
test("a link that cannot be followed says so in a toast rendered into body, not inside the document", async () => {
    const container = dom.document.createElement("div")
    dom.document.body.appendChild(container)
    const root = createRoot(container as unknown as Element)
    try {
        await act(async () =>
            root.render(<MarkdownView content={"# Title\n\n[gone](#nowhere)"} root="/ws" basePath="a.md" />),
        )
        const link = container.findAll("a").find((anchor) => anchor.textContent === "gone")!
        await act(async () => {
            ;(reactProps(link).onClick as (event: unknown) => void)({ preventDefault() {} })
        })
        const toasts = dom.document.body.findAll("div")
            .filter((element) => element.getAttribute("class") === "markdown-link-failure")
        expect(toasts).toHaveLength(1)
        expect(toasts[0]!.textContent).toBe("Couldn’t open that link")
        expect(container.findAll("div").some((element) =>
            element.getAttribute("class") === "markdown-link-failure")).toBe(false)
    } finally {
        await act(async () => root.unmount())
        dom.document.body.removeChild(container)
    }
})

test("PR preference notices retain Markdown blocks and a focused unsent editor", async () => {
    const transport = installFakeTransport(command => command === "get_pr_content_loading"
        ? { autoShowImages: false, autoLoadLargeDiffs: false } : null)
    const container = dom.document.createElement("div")
    const root = createRoot(container as unknown as Element)
    try {
        await act(async () => root.render(<PullRequestLoadingProvider>
            <MarkdownView content={"## Published\n\n![screen](https://images.example/a.png)"} pullRequest={{
                provider: "github", owner: "acme", repo: "api", number: 42,
            }} />
            <textarea defaultValue="unsent draft" />
        </PullRequestLoadingProvider>))
        await settle(1)
        const heading = container.findAll("h2")[0]
        const paragraph = container.findAll("p")[0]
        const editor = container.findAll("textarea")[0]
        editor.focus()
        await act(async () => FakeEventSource.current!.emit("pr-content-loading-changed", {
            autoShowImages: true, autoLoadLargeDiffs: false,
        }))
        expect(container.findAll("h2")[0]).toBe(heading)
        expect(container.findAll("p")[0]).toBe(paragraph)
        expect(container.findAll("textarea")[0]).toBe(editor)
        expect(editor.value).toBe("unsent draft")
        expect(dom.document.activeElement).toBe(editor)
        expect(transport.calls).not.toContain("get_pull_request_content_image")
    } finally {
        await act(async () => root.unmount())
        transport.uninstall()
    }
})
