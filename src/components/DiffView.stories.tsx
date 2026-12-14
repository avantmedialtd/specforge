import type { Meta, StoryObj } from "@storybook/react-vite"
import type { DiffFile, Hunk, Line } from "../types"
import { DiffView } from "./DiffView"

/// Numbers a hunk's lines from its starts, as the backend does, so a fixture
/// is written as the text of a patch and nothing else.
function hunk(oldStart: number, newStart: number, section: string | null, patch: string[]): Hunk {
    let oldNo = oldStart
    let newNo = newStart
    const lines: Line[] = patch.map((row) => {
        const text = row.slice(1)
        if (row.startsWith("+")) {
            return { kind: "added", oldNo: null, newNo: newNo++, text }
        }
        if (row.startsWith("-")) {
            return { kind: "removed", oldNo: oldNo++, newNo: null, text }
        }
        return { kind: "context", oldNo: oldNo++, newNo: newNo++, text }
    })
    return {
        oldStart,
        oldLines: oldNo - oldStart,
        newStart,
        newLines: newNo - newStart,
        section,
        lines,
    }
}

const modified: DiffFile = {
    oldPath: "scripts/worktree-slot.ts",
    newPath: "scripts/worktree-slot.ts",
    oldMode: "100644",
    newMode: "100644",
    status: { kind: "modified" },
    additions: 5,
    deletions: 2,
    content: {
        kind: "hunks",
        hunks: [
            hunk(38, 38, "import { dirname, join } from \"node:path\";", [
                " export const BASE_PORT = 1420;",
                " export const SLOT_STRIDE = 10;",
                "+export const STORYBOOK_BASE_PORT = 6006;",
                " export const REGISTRY_BASENAME = \"specforge-worktree-slots.json\";",
                " ",
                "-/** vitePort = 1420 + slot*10. Slot 0 => 1420 (today's default). */",
                "-export function derivePort(slot: number): number {",
                "+/** port = base + slot*10. Slot 0 keeps the base (today's default). */",
                "+export function derivePort(slot: number, base = BASE_PORT): number {",
                "   return BASE_PORT + slot * SLOT_STRIDE;",
                " }",
            ]),
            hunk(112, 113, "export function resolveSlot(", [
                "   const slot = lowestFreeSlot(new Set(Object.values(registry)));",
                "   registry[path] = slot;",
                "+  // A tab, a no-break space and a zero-width joiner:\t ‍",
                "+  writeRegistry(registry);",
                "   return slot;",
                " }",
            ]),
        ],
    },
}

const added: DiffFile = {
    oldPath: null,
    newPath: "docs/workbench.md",
    oldMode: null,
    newMode: "100644",
    status: { kind: "added" },
    additions: 3,
    deletions: 0,
    content: {
        kind: "hunks",
        hunks: [
            hunk(0, 1, null, [
                "+# The component workbench",
                "+",
                "+Run `bun run storybook` and pick a theme from the toolbar.",
            ]),
        ],
    },
}

const deleted: DiffFile = {
    oldPath: "docs/screenshots.md",
    newPath: null,
    oldMode: "100644",
    newMode: null,
    status: { kind: "deleted" },
    additions: 0,
    deletions: 2,
    content: {
        kind: "hunks",
        hunks: [hunk(1, 0, null, ["-# Screenshots", "-Start the app and steer it there."])],
    },
}

const renamed: DiffFile = {
    oldPath: "src/quota.tsx",
    newPath: "src/components/quotaMeter.tsx",
    oldMode: "100644",
    newMode: "100644",
    status: { kind: "renamed", similarity: 100 },
    additions: 0,
    deletions: 0,
    content: { kind: "hunks", hunks: [] },
}

const binary: DiffFile = {
    oldPath: "public/fonts/forge.woff2",
    newPath: "public/fonts/forge.woff2",
    oldMode: "100644",
    newMode: "100644",
    status: { kind: "modified" },
    additions: null,
    deletions: null,
    content: { kind: "binary" },
}

const tooLarge: DiffFile = {
    oldPath: "bun.lock",
    newPath: "bun.lock",
    oldMode: "100644",
    newMode: "100644",
    status: { kind: "modified" },
    additions: 4210,
    deletions: 3977,
    content: { kind: "tooLarge" },
}

const withheld: DiffFile = {
    oldPath: "src/styles/base.css",
    newPath: "src/styles/base.css",
    oldMode: "100644",
    newMode: "100644",
    status: { kind: "modified" },
    additions: 640,
    deletions: 12,
    content: { kind: "withheld" },
}

const meta = {
    title: "Surfaces/DiffView",
    component: DiffView,
    parameters: { layout: "fullscreen" },
    args: {
        sideNames: { old: "Parent", new: "Commit" },
        // A withheld file "loads" as the modified file's text under its own
        // path, after a beat, so the loading state is visible too.
        loadFile: (file: DiffFile) =>
            new Promise<DiffFile>((resolve) => {
                setTimeout(() => resolve({ ...file, content: modified.content }), 600)
            }),
    },
} satisfies Meta<typeof DiffView>

export default meta
type Story = StoryObj<typeof meta>

export const OneFile: Story = {
    args: { files: [modified] },
}

/// Every status and every kind of content a file can arrive with.
export const EveryKindOfFile: Story = {
    args: { files: [modified, added, deleted, renamed, binary, tooLarge, withheld] },
}
