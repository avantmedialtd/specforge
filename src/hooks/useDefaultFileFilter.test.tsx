import { expect, test } from "bun:test"
import { act, useEffect } from "react"
import { installFakeDom } from "../testing/fakeDom"
import { FakeEventSource, installFakeTransport, settle } from "../testing/fakeTransport"
import { useDefaultFileFilter } from "./useDefaultFileFilter"

type Held = ReturnType<typeof useDefaultFileFilter>

async function mount(probes = 1) {
    const { createRoot } = await import("react-dom/client")
    const held: Held[] = []
    function Probe({ index }: { index: number }) {
        const state = useDefaultFileFilter()
        useEffect(() => { held[index] = state })
        return null
    }
    const dom = installFakeDom()
    const root = createRoot(dom.document.createElement("div") as unknown as Element)
    await act(async () => root.render(<>{Array.from({ length: probes }, (_, i) => <Probe key={i} index={i} />)}</>))
    return {
        held,
        async unmount() {
            await act(async () => root.unmount())
            dom.uninstall()
        },
    }
}

test("unknown until read, and a late read cannot reverse a newer notice", async () => {
    let answer!: (value: unknown) => void
    const transport = installFakeTransport(() => new Promise((resolve) => { answer = resolve }))
    const mounted = await mount()
    try {
        await settle(1)
        expect(mounted.held[0].filter).toBeNull()
        expect(mounted.held[0].shown).toBeNull()
        await act(async () => FakeEventSource.current!.emit("default-file-filter-changed", "discussion"))
        await act(async () => answer("unreviewed"))
        await settle(1)
        expect(mounted.held[0].filter).toBe("discussion")
    } finally {
        await mounted.unmount()
        transport.uninstall()
    }
})

test("a stored value this build does not offer reads as All", async () => {
    const transport = installFakeTransport(() => "flagged")
    const mounted = await mount()
    try {
        await settle(1)
        expect(mounted.held[0].filter).toBe("all")
    } finally {
        await mounted.unmount()
        transport.uninstall()
    }
})

test("a failed read leaves the filter unknown and says so", async () => {
    const transport = installFakeTransport(() => { throw new Error("offline") })
    const mounted = await mount()
    try {
        await settle(1)
        expect(mounted.held[0].filter).toBeNull()
        expect(mounted.held[0].error).toContain("Could not load")
    } finally {
        await mounted.unmount()
        transport.uninstall()
    }
})

test("a save shows its pick while in flight and reaches every listener once stored", async () => {
    let stored = "all"
    let release!: () => void
    const transport = installFakeTransport(async (command, args) => {
        if (command === "set_default_file_filter") {
            await new Promise<void>((resolve) => { release = resolve })
            stored = args.filter as string
            FakeEventSource.current!.emit("default-file-filter-changed", stored)
            return null
        }
        return stored
    })
    const mounted = await mount(2)
    try {
        await settle(1)
        expect(mounted.held.map((h) => h.filter)).toEqual(["all", "all"])
        let saved!: Promise<void>
        await act(async () => { saved = mounted.held[0].choose("unreviewed") })
        expect(mounted.held[0].shown).toBe("unreviewed")
        expect(mounted.held[0].saving).toBe(true)
        expect(mounted.held[0].filter).toBe("all")
        expect(mounted.held[1].filter).toBe("all")
        await act(async () => { release(); await saved })
        expect(mounted.held.map((h) => h.filter)).toEqual(["unreviewed", "unreviewed"])
        expect(mounted.held[0].saving).toBe(false)
    } finally {
        await mounted.unmount()
        transport.uninstall()
    }
})

test("a failed save drops the pick, reports, and keeps the stored value", async () => {
    const transport = installFakeTransport((command) => {
        if (command === "set_default_file_filter") { throw new Error("disk unavailable") }
        return "changed"
    })
    const mounted = await mount()
    try {
        await settle(1)
        await act(async () => mounted.held[0].choose("skipped"))
        expect(mounted.held[0].saveError).toContain("Couldn't save")
        expect(mounted.held[0].filter).toBe("changed")
        expect(mounted.held[0].shown).toBe("changed")
        expect(mounted.held[0].saving).toBe(false)
    } finally {
        await mounted.unmount()
        transport.uninstall()
    }
})
