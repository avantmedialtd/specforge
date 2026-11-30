import { afterAll, beforeAll, expect, test } from "bun:test"
import { act } from "react"
import { installFakeDom, type FakeDocument } from "../../testing/fakeDom"
import { settle } from "../../testing/fakeTransport"
import type { WebServerConfig } from "../../types"
import { DesktopGroup } from "./DesktopGroup"

// `web-ui`: what the Tailscale Serve switch says it exposes. A device the
// tailnet admits can now review as this computer's account, not only read, so
// the description beside the switch has to say so. The group is desktop-only,
// so it is mounted against a fake Tauri shell.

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

const SERVING: WebServerConfig = {
    enabled: true,
    port: 4317,
    tailscale: { enabled: false, name: null, allowedLogins: [] },
}

test("the Tailscale Serve description discloses reviewing as well as reading", async () => {
    const host = g.window as Record<string, unknown>
    const answers: Record<string, unknown> = {
        get_launch_on_login: false,
        get_notifications_enabled: true,
        get_web_config: SERVING,
        resolve_tailscale_name: null,
    }
    host.__TAURI_INTERNALS__ = {
        invoke: (command: string) => Promise.resolve(answers[command] ?? null),
    }
    const container = dom.document.createElement("div")
    const root = createRoot(container as unknown as Element)
    try {
        await act(async () => root.render(<DesktopGroup />))
        await settle()
        const text = container.textContent.replace(/\s+/g, " ")
        expect(text).toContain("Allow access via Tailscale Serve")
        expect(text).toContain("post reviews on them")
        expect(text).toContain(
            "While GitHub or BitBucket pull requests are turned on and no logins are listed, " +
                "every device on your tailnet can read the listed pull requests' changed files, " +
                "conversations and checks, and post reviews on them, with this computer's " +
                "credentials — list logins to restrict that.",
        )
    } finally {
        await act(async () => root.unmount())
        delete host.__TAURI_INTERNALS__
    }
})
