import type { Meta, StoryObj } from "@storybook/react-vite"
import {
    added,
    binary,
    deleted,
    longProse,
    modified,
    readingAidFiles,
    renamed,
    syncClient,
    tooLarge,
    versionText,
    wordEdits,
    withheld,
} from "../../.storybook/world/diff"
import type { DiffFile } from "../types"
import { DiffView } from "./DiffView"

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

// ------------------------------------------------------ reading aids ----

/// Sets this surface's stored view state before the view mounts, as a reader
/// who chose it earlier would have left it, and clears it afterwards.
function stored(entries: Record<string, string>): Pick<Story, "beforeEach"> {
    return {
        beforeEach: () => {
            for (const [key, value] of Object.entries(entries)) { localStorage.setItem(key, value) }
            return () => {
                for (const key of Object.keys(entries)) { localStorage.removeItem(key) }
            }
        },
    }
}

/// One-word edits, unified: the changed words carry a stronger tint than
/// their line, over the syntax colours (`diff-view`: *Changed Words Are
/// Emphasised*). The rewritten `throw` line carries none.
export const ChangedWords: Story = {
    ...stored({ "specforge.diffLayout": "unified" }),
    args: { files: [wordEdits] },
}

/// The same edits side by side: each row's halves emphasise their own words.
export const ChangedWordsSideBySide: Story = {
    ...stored({ "specforge.diffLayout": "split" }),
    args: { files: [wordEdits] },
}

/// Wrap lines on, unified: a 446-character Markdown paragraph and a long URL
/// wrap within the column, numbers and markers on their first visual line
/// (`diff-view`: *Lines Can Wrap*).
export const WrappedLines: Story = {
    ...stored({ "specforge.diffLayout": "unified", "specforge.diffWrap": "on" }),
    args: { files: [longProse, wordEdits] },
}

/// Wrap lines on, side by side: each half wraps within its own column.
export const WrappedLinesSideBySide: Story = {
    ...stored({ "specforge.diffLayout": "split", "specforge.diffWrap": "on" }),
    args: { files: readingAidFiles.slice().reverse() },
}

/// A host that reads text gets controls that reveal the hidden context
/// (`diff-view`: *Hidden Context Can Be Expanded*): above the first hunk,
/// from either edge of the gap between two hunks, and below the last. The
/// read takes a beat, so "Reading…" shows first; the lines above the first
/// hunk are revealed.
export const ExpandedContext: Story = {
    args: {
        files: [syncClient],
        readText: (file: DiffFile) =>
            new Promise<readonly string[]>((resolve) => {
                setTimeout(() => resolve(versionText(file)), 400)
            }),
    },
    play: async ({ canvas, userEvent }) => {
        await userEvent.click(await canvas.findByRole("button", { name: /^Show 11 hidden lines/ }))
    },
}

/// The same long lines with Wrap lines off, as they render by default.
export const LongLinesUnwrapped: Story = {
    ...stored({ "specforge.diffLayout": "unified" }),
    args: { files: [longProse] },
}
