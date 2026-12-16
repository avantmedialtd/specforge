// Diff fixtures, shared by the diff surface's own stories and by every
// whole-screen story that shows a commit or a pull request.

import { endReached } from "../../src/diffContext"
import type { DiffFile, Hunk, Line } from "../../src/types"

/// Numbers a hunk's lines from its starts, as the backend does, so a fixture
/// is written as the text of a patch and nothing else.
export function hunk(
    oldStart: number,
    newStart: number,
    section: string | null,
    patch: string[],
): Hunk {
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

function file(
    path: string,
    additions: number | null,
    deletions: number | null,
    content: DiffFile["content"],
): DiffFile {
    return {
        oldPath: path,
        newPath: path,
        oldMode: "100644",
        newMode: "100644",
        status: { kind: "modified" },
        additions,
        deletions,
        content,
    }
}

export const modified: DiffFile = file("scripts/worktree-slot.ts", 5, 2, {
    kind: "hunks",
    hunks: [
        hunk(38, 38, 'import { dirname, join } from "node:path";', [
            " export const BASE_PORT = 1420;",
            " export const SLOT_STRIDE = 10;",
            "+export const STORYBOOK_BASE_PORT = 6006;",
            ' export const REGISTRY_BASENAME = "specforge-worktree-slots.json";',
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
})

export const added: DiffFile = {
    ...file("docs/workbench.md", 3, 0, {
        kind: "hunks",
        hunks: [
            hunk(0, 1, null, [
                "+# The component workbench",
                "+",
                "+Run `bun run storybook` and pick a theme from the toolbar.",
            ]),
        ],
    }),
    oldPath: null,
    oldMode: null,
    status: { kind: "added" },
}

export const deleted: DiffFile = {
    ...file("docs/screenshots.md", 0, 2, {
        kind: "hunks",
        hunks: [hunk(1, 0, null, ["-# Screenshots", "-Start the app and steer it there."])],
    }),
    newPath: null,
    newMode: null,
    status: { kind: "deleted" },
}

export const renamed: DiffFile = {
    ...file("src/components/quotaMeter.tsx", 0, 0, { kind: "hunks", hunks: [] }),
    oldPath: "src/quota.tsx",
    status: { kind: "renamed", similarity: 100 },
}

export const binary: DiffFile = file("public/fonts/forge.woff2", null, null, { kind: "binary" })

export const tooLarge: DiffFile = file("bun.lock", 4210, 3977, { kind: "tooLarge" })

export const withheld: DiffFile = file("src/styles/base.css", 640, 12, { kind: "withheld" })

/// The files of the world's pull request and of its commits: a small change
/// across a service, its test and its documentation.
export const syncQueue: DiffFile = {
    ...file("src/sync/queue.ts", 14, 0, {
        kind: "hunks",
        hunks: [
            hunk(0, 1, null, [
                '+import type { Mutation } from "./mutation"',
                "+",
                "+/// Mutations made while offline, oldest first.",
                "+export class SyncQueue {",
                "+    private pending: Mutation[] = []",
                "+",
                "+    enqueue(mutation: Mutation): void {",
                "+        this.pending.push(mutation)",
                "+    }",
                "+",
                "+    drain(): Mutation[] {",
                "+        return this.pending.splice(0)",
                "+    }",
                "+}",
            ]),
        ],
    }),
    oldPath: null,
    oldMode: null,
    status: { kind: "added" },
}

export const syncClient: DiffFile = file("src/sync/client.ts", 9, 4, {
    kind: "hunks",
    hunks: [
        hunk(12, 12, "export class SyncClient {", [
            "     constructor(",
            "         private readonly transport: Transport,",
            "+        private readonly queue: SyncQueue,",
            "     ) {}",
            " ",
            "     async send(mutation: Mutation): Promise<void> {",
            "-        await this.transport.post(mutation)",
            "+        if (!this.transport.online) {",
            "+            this.queue.enqueue(mutation)",
            "+            return",
            "+        }",
            "+        await this.flush()",
            "+        await this.transport.post(mutation)",
            "     }",
        ]),
        // The first hunk adds six lines net, so old 40 faces new 46.
        hunk(40, 46, "export class SyncClient {", [
            " ",
            "-    // TODO: replay after reconnect",
            "-    async flush(): Promise<void> {}",
            "-}",
            "+    async flush(): Promise<void> {",
            "+        for (const mutation of this.queue.drain()) {",
            "+            await this.transport.post(mutation)",
            "+        }",
            "+    }",
            "+}",
        ]),
    ],
})

export const syncTest: DiffFile = file("src/sync/client.test.ts", 11, 0, {
    kind: "hunks",
    hunks: [
        hunk(58, 58, 'describe("SyncClient", () => {', [
            "     })",
            " ",
            '+    test("queues a mutation made offline and replays it in order", async () => {',
            "+        transport.online = false",
            "+        await client.send(rename)",
            "+        await client.send(archive)",
            "+        expect(transport.posted).toEqual([])",
            "+",
            "+        transport.online = true",
            "+        await client.flush()",
            "+        expect(transport.posted).toEqual([rename, archive])",
            "+    })",
            "+",
            " })",
        ]),
    ],
})

export const syncDocs: DiffFile = file("docs/sync.md", 4, 1, {
    kind: "hunks",
    hunks: [
        hunk(7, 7, "## Offline", [
            " ## Offline",
            " ",
            "-Mutations made offline are dropped.",
            "+Mutations made offline are queued and replayed, oldest first, when the",
            "+connection returns. A mutation the server refuses on replay is surfaced",
            "+as a conflict; the rest of the queue still drains.",
            "+",
            " ",
        ]),
    ],
})

export const syncFiles: DiffFile[] = [syncQueue, syncClient, syncTest, syncDocs]

/// A file's new version as its lines, for expanding the context around its
/// hunks in a story (`diff-view`: *Hidden Context Can Be Expanded*): the
/// hunks' own new lines where they stand, and plain unchanged lines around
/// them, `extra` of them past the last hunk unless the hunks show the end.
export function versionText(file: DiffFile, extra = 24): string[] {
    const hunks = file.content.kind === "hunks" ? file.content.hunks : []
    const shown = new Map<number, string>()
    let last = 0
    for (const { lines } of hunks) {
        for (const line of lines) {
            if (line.kind === "removed" || line.newNo === null) { continue }
            shown.set(line.newNo, line.text)
            last = Math.max(last, line.newNo)
        }
    }
    const markdown = (file.newPath ?? "").endsWith(".md")
    const total = endReached(hunks) ? last : last + extra
    return Array.from({ length: total }, (_, index) =>
        shown.get(index + 1) ?? (markdown ? `Unchanged text, line ${index + 1}.` : `    // unchanged, line ${index + 1}`),
    )
}

// --------------------------------------------------- reading aids ----

/// One-word edits in code (`diff-view`: *Changed Words Are Emphasised*): a
/// renamed limit, a changed number and string, a word added to a call, a
/// block of two pairs, and one line rewritten so far that it carries none.
export const wordEdits: DiffFile = file("src/sync/retry.ts", 7, 7, {
    kind: "hunks",
    hunks: [
        hunk(4, 4, null, [
            ' import { log } from "./log";',
            " ",
            "-export const MAX_ATTEMPTS = 5;",
            "+export const MAX_ATTEMPTS = 8;",
            "-export const BACKOFF_MS = 250;",
            "+export const BACKOFF_MS = 400;",
            " ",
            "-export function retry<T>(run: () => Promise<T>, attempts = MAX_ATTEMPTS): Promise<T> {",
            "+export async function retry<T>(run: () => Promise<T>, attempts = MAX_ATTEMPTS): Promise<T> {",
        ]),
        hunk(18, 18, "export async function retry<T>(", [
            "     } catch (error) {",
            '-        log.warn("retrying", { attempt, error });',
            '+        log.info("retry scheduled", { attempt, error });',
            "-        await sleep(BACKOFF_MS * attempt);",
            "+        await sleep(BACKOFF_MS * 2 ** attempt);",
            "-        if (attempt === attempts) throw error;",
            "+        return Promise.reject(new RetryExhausted(attempts, error));",
            "     }",
        ]),
    ],
})

/// A Markdown file whose paragraphs are each one long line, one of them over
/// 400 characters, with one-word edits in them (`diff-view`: *Lines Can
/// Wrap*): unwrapped, they run far past the column. Its second hunk's heading
/// is as long, so a heading wraps too.
export const longProse: DiffFile = file("docs/offline-sync.md", 3, 3, {
    kind: "hunks",
    hunks: [
        hunk(1, 1, null, [
            " # Offline sync",
            " ",
            "-When the connection drops, every mutation the reader makes is written to the local queue before it is sent, so nothing typed while offline is lost. The queue is persisted together with its counter, which is what lets a restart between two edits resume exactly where it stopped; replay happens oldest first once the connection returns, and a mutation the server refuses on replay is surfaced as a conflict while the rest of the queue still drains.",
            "+When the connection drops, every mutation the reader makes is written to the durable queue before it is sent, so nothing typed while offline is lost. The queue is persisted together with its counter, which is what lets a restart between two edits resume exactly where it stopped; replay happens oldest first once the connection returns, and a mutation the server rejects on replay is surfaced as a conflict while the rest of the queue still drains.",
            " ",
            "-A long URL never breaks a word: https://example.com/a/very/long/path/that/keeps/going/and/going/without/a/single/space/anywhere/in/it/so/that/only/breaking/anywhere/can/wrap/it",
            "+A long URL never breaks a line: https://example.com/a/very/long/path/that/keeps/going/and/going/without/a/single/space/anywhere/in/it/so/that/only/breaking/anywhere/can/wrap/it",
        ]),
        hunk(
            12,
            12,
            "## Replay order, refused mutations, and what the reader sees while the rest of the queue drains after the connection returns, including the conflict notice, the retry control, and the counter that lets a restart between two edits resume exactly where it stopped",
            [
                " ",
                "-A refused mutation stays in the queue until the reader resolves it.",
                "+A refused mutation stays in the queue until the reader discards it.",
            ],
        ),
    ],
})

export const readingAidFiles: DiffFile[] = [wordEdits, longProse]
