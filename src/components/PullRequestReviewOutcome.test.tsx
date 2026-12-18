import { afterAll, beforeAll, expect, test } from "bun:test"
import { act } from "react"
import { PullRequestActionsContext, type PullRequestActions } from "../hooks/usePullRequestActions"
import { FakeElement, installFakeDom, type FakeDocument } from "../testing/fakeDom"
import type { PullRequestAction, PullRequestProvider, ReviewActionState, ReviewCapability } from "../types"
import { DECISION_KEY, PullRequestReviewOutcome } from "./PullRequestReviewOutcome"
import { PullRequestOpsContext, type PullRequestOps } from "./PullRequestStateActions"

// `pull-request-actions`: *The Review Decision Is Its Own Action*. The
// control at the end of the tab bar, rendered through `react-dom/client` on
// the fake DOM with the action state and the runner the view provides.

const OWN = "you cannot review your own pull request"

function state(provider: PullRequestProvider, overrides: Partial<ReviewActionState> = {}, own = false): ReviewActionState {
    const capability = (name: ReviewCapability["name"], available = true): ReviewCapability =>
        ({ name, available, reason: available ? null : OWN })
    return {
        reference: { provider, owner: "acme", repo: "api", number: 7 },
        capabilities: [
            capability("comment"), capability("approve", !own), capability("requestChanges", !own),
            capability("inlineComment"), capability("reply"),
        ],
        blockedReason: null,
        ...overrides,
    }
}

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

function props(element: FakeElement): Record<string, unknown> {
    const key = Object.keys(element).find((candidate) => candidate.startsWith("__reactProps$"))!
    return (element as unknown as Record<string, Record<string, unknown>>)[key]!
}
async function fire(element: FakeElement, name: string, event: unknown = {}) {
    await act(async () => {
        await (props(element)[name] as (event: unknown) => unknown)(event)
    })
}
function button(root: FakeElement, label: string): FakeElement {
    const found = root.findAll("button").find((element) => element.textContent === label)
    if (!found) { throw Error(`Missing button: ${label}`) }
    return found
}
function radio(root: FakeElement, value: string): FakeElement {
    const found = root.findAll("input").find((element) => props(element).value === value)
    if (!found) { throw Error(`Missing outcome: ${value}`) }
    return found
}

async function mount(
    actionState: ReviewActionState | null,
    overrides: Partial<PullRequestOps> = {},
) {
    const sent: { key: string; action: PullRequestAction }[] = []
    const provider = actionState?.reference.provider ?? "github"
    const ops: PullRequestOps = {
        reference: { provider, owner: "acme", repo: "api", number: 7 },
        available: true,
        busy: null,
        failure: null,
        run: async (key, action) => {
            sent.push({ key, action })
            return true
        },
        ...overrides,
    }
    const actions: PullRequestActions = { state: actionState, error: null, reload: async () => actionState }
    const container = dom.document.createElement("div")
    const root = createRoot(container as unknown as Element)
    await act(async () => root.render(
        <PullRequestActionsContext.Provider value={actions}>
            <PullRequestOpsContext.Provider value={ops}>
                <PullRequestReviewOutcome />
            </PullRequestOpsContext.Provider>
        </PullRequestActionsContext.Provider>,
    ))
    return {
        container,
        sent,
        dialog: () => dom.document.body.findAll("dialog")[0] ?? null,
        async open() {
            await fire(button(container, "Review"), "onClick")
            return dom.document.body.findAll("dialog")[0]!
        },
        async unmount() {
            await act(async () => root.unmount())
        },
    }
}

test("the control is absent until the state is read, and while reviewing is blocked", async () => {
    for (const actionState of [null, state("github", { blockedReason: "staleCommits" })]) {
        const mounted = await mount(actionState)
        try {
            expect(mounted.container.findAll("button")).toHaveLength(0)
        } finally {
            await mounted.unmount()
        }
    }
})

test("an approval on GitHub is one action, with the note the reviewer wrote", async () => {
    const mounted = await mount(state("github"))
    try {
        expect(mounted.dialog()).toBeNull()
        const dialog = await mounted.open()
        expect(dialog.open).toBe(true)
        expect(props(radio(dialog, "approve")).checked).toBe(true)
        await fire(dialog.findAll("textarea")[0]!, "onChange", { currentTarget: { value: "Looks good." } })
        await fire(button(dialog, "Approve"), "onClick")
        expect(mounted.sent).toEqual([
            { key: DECISION_KEY, action: { kind: "submitReview", decision: "approve", body: "Looks good." } },
        ])
        // Sent, the sheet closes and the closed control announces it.
        expect(mounted.dialog()).toBeNull()
        expect(mounted.container.textContent).toContain("Approved.")
    } finally {
        await mounted.unmount()
    }
})

test("a request for changes on GitHub waits for words", async () => {
    const mounted = await mount(state("github"))
    try {
        const dialog = await mounted.open()
        await fire(radio(dialog, "requestChanges"), "onChange")
        const send = () => button(dialog, "Request changes")
        expect(send().hasAttribute("disabled")).toBe(true)
        expect(dialog.textContent).toContain("Say what needs to change before requesting changes.")
        await fire(send(), "onClick")
        expect(mounted.sent).toEqual([])
        await fire(dialog.findAll("textarea")[0]!, "onChange", { currentTarget: { value: "Rename it." } })
        expect(send().hasAttribute("disabled")).toBe(false)
        await fire(send(), "onClick")
        expect(mounted.sent.map((entry) => entry.action)).toEqual([
            { kind: "submitReview", decision: "requestChanges", body: "Rename it." },
        ])
        expect(mounted.container.textContent).toContain("Changes requested.")
    } finally {
        await mounted.unmount()
    }
})

test("BitBucket's outcome is a bare mark with no note to write", async () => {
    const mounted = await mount(state("bitbucket"))
    try {
        const dialog = await mounted.open()
        expect(dialog.findAll("textarea")).toHaveLength(0)
        expect(dialog.textContent).toContain("carry no note")
        await fire(radio(dialog, "requestChanges"), "onChange")
        await fire(button(dialog, "Request changes"), "onClick")
        expect(mounted.sent.map((entry) => entry.action)).toEqual([
            { kind: "submitReview", decision: "requestChanges" },
        ])
    } finally {
        await mounted.unmount()
    }
})

test("the reviewer's own pull request shows both outcomes withheld, and why", async () => {
    const mounted = await mount(state("github", {}, true))
    try {
        const dialog = await mounted.open()
        expect(props(radio(dialog, "approve")).disabled).toBe(true)
        expect(props(radio(dialog, "requestChanges")).disabled).toBe(true)
        expect(dialog.textContent).toContain(OWN)
        expect(dialog.findAll("textarea")).toHaveLength(0)
        expect(dialog.findAll("button").map((element) => element.textContent)).toEqual(["Close"])
    } finally {
        await mounted.unmount()
    }
})

test("a refusal stays in the open sheet beside what was written", async () => {
    const mounted = await mount(state("github"), {
        failure: { key: DECISION_KEY, text: "GitHub refused: Nope." },
        run: async () => false,
    })
    try {
        const dialog = await mounted.open()
        await fire(dialog.findAll("textarea")[0]!, "onChange", { currentTarget: { value: "Fine." } })
        await fire(button(dialog, "Approve"), "onClick")
        expect(mounted.dialog()).not.toBeNull()
        expect(dialog.textContent).toContain("GitHub refused: Nope.")
        expect(dialog.findAll("textarea")[0]!.value).toBe("Fine.")
        await fire(button(dialog, "Close"), "onClick")
        expect(mounted.dialog()).toBeNull()
    } finally {
        await mounted.unmount()
    }
})

test("while another action is in flight the outcome waits its turn", async () => {
    const mounted = await mount(state("github"), { busy: "thread:T1" })
    try {
        const dialog = await mounted.open()
        expect(button(dialog, "Approve").hasAttribute("disabled")).toBe(true)
        await fire(button(dialog, "Approve"), "onClick")
        expect(mounted.sent).toEqual([])
    } finally {
        await mounted.unmount()
    }
})
