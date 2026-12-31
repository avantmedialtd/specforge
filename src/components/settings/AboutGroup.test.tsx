import { afterAll, beforeAll, describe, expect, test } from "bun:test"
import { act, type ReactNode } from "react"
import { FakeElement, installFakeDom, type FakeDocument } from "../../testing/fakeDom"
import { settle } from "../../testing/fakeTransport"
import { AboutGroup, LicenceRow } from "./AboutGroup"

// `settings-view`: *The About Group Shows the Licences*, *The Licence Controls
// Are Accessible*.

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

async function withMounted(node: ReactNode, body: (container: FakeElement) => Promise<void>) {
    const container = dom.document.createElement("div")
    dom.document.body.appendChild(container)
    const root = createRoot(container as unknown as Element)
    await act(async () => root.render(node))
    try {
        await body(container)
    } finally {
        await act(async () => root.unmount())
    }
}

const controls = (container: FakeElement) => container.findAll("button")
const shown = (container: FakeElement) => container.findAll("pre").map((pre) => pre.textContent)

function reactProps(element: FakeElement): Record<string, unknown> {
    const holder = element as unknown as Record<string, unknown>
    for (const key of Reflect.ownKeys(element)) {
        if (typeof key === "string" && key.startsWith("__reactProps$")) {
            return holder[key] as Record<string, unknown>
        }
    }
    throw new Error("the element carries no React props")
}

async function click(element: FakeElement) {
    const onClick = reactProps(element).onClick as () => void
    await act(async () => onClick())
    await settle()
}

describe("the About group", () => {
    test("each text is hidden until asked for, and hides again", async () => {
        await withMounted(<AboutGroup />, async (container) => {
            expect(controls(container)).toHaveLength(2)
            for (const [index, words] of [
                [0, ["THIRD-PARTY NOTICES", "Rust standard library", "\ntauri ", "\nreact "]],
                [1, ["InterVariable.woff2", "SIL OPEN FONT LICENSE"]],
            ] as const) {
                expect(controls(container)[index]!.getAttribute("aria-expanded")).toBe("false")
                expect(shown(container)).toEqual([])

                await click(controls(container)[index]!)
                expect(controls(container)[index]!.getAttribute("aria-expanded")).toBe("true")
                expect(shown(container)).toHaveLength(1)
                for (const word of words) { expect(shown(container)[0]).toContain(word) }

                await click(controls(container)[index]!)
                expect(controls(container)[index]!.getAttribute("aria-expanded")).toBe("false")
                expect(shown(container)).toEqual([])
            }
        })
    })

    test("a text that cannot be loaded says so, and can be asked for again", async () => {
        let attempts = 0
        const load = () =>
            ++attempts === 1 ? Promise.reject(new Error("gone")) : Promise.resolve({ default: "the text" })
        await withMounted(<LicenceRow title="Licences" description="" load={load} />, async (container) => {
            await click(controls(container)[0]!)
            expect(controls(container)[0]!.getAttribute("aria-expanded")).toBe("false")
            expect(container.textContent).toContain("Couldn't load the licences")

            await click(controls(container)[0]!)
            expect(shown(container)).toEqual(["the text"])
            expect(container.textContent).not.toContain("Couldn't load the licences")
        })
    })
})
