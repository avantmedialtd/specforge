// Pull requests in the states the world's own is not in: a review under way,
// a review that cannot proceed, a read that failed, the other provider, and
// content from the awkward end of what a provider can send.
//
//     parameters: { commands: worldCommands(pullRequestCommands({ draft: reviewDraft })) }
//
// `pullRequestCommands` returns overrides for `worldCommands`. A draft is
// live for the life of the story: writing a comment, changing the decision
// or starting over all work, and are announced as the service announces them.

import { emitServerEvent, type StoryCommands } from "../transport"
import { EVENT_REVIEW_ACTION_CHANGED, EVENT_REVIEW_PROGRESS_CHANGED } from "../../src/types"
import type {
    BlockedReason,
    DiffFile,
    DraftItem,
    DraftItemInput,
    FileReviewProgress,
    PullRequestCommitsOutcome,
    PullRequestContentImageOutcome,
    PullRequestDetail,
    PullRequestDetailOutcome,
    PullRequestFileOutcome,
    PullRequestFileTextOutcome,
    PullRequestImageOutcome,
    PullRequestReference,
    ReviewActionState,
    ReviewCapabilityName,
    ReviewDecision,
    ReviewDraft,
    ReviewOperationState,
    ReviewProgress,
    ReviewThread,
} from "../../src/types"
import { hunk, readingAidFiles, syncClient, syncDocs, syncFiles, syncQueue, syncTest, versionText } from "./diff"
import { ICON_HEIGHT, ICON_WIDTH, iconAfter, iconBefore } from "./images"
import {
    BASE,
    bitbucketPullRequests,
    comment,
    DAY,
    HEAD,
    HOUR,
    NOW,
    progressOf,
    PULL_REQUEST,
    pullRequestCommits,
    pullRequestDetail,
} from "./world"

// ------------------------------------------------------------- drafts ----

/// A review part-way through: a summary, a comment on one line, a comment
/// across a range that proposes a change, and a reply to a thread.
export const reviewDraft: ReviewDraft = {
    id: "draft-1",
    reference: PULL_REQUEST,
    revision: 4,
    basis: { head: HEAD, base: BASE },
    decision: "requestChanges",
    summary: "Close. The replay loop can lose mutations if a post fails part-way — see inline.",
    items: [
        {
            kind: "placedInline",
            id: "d1",
            body: "Worth a line on what happens past the cap?",
            path: "src/sync/queue.ts",
            side: "new",
            line: 3,
        },
        {
            kind: "placedInline",
            id: "d2",
            body: "Peek, post, then remove, so a failed post leaves the rest queued:\n\n```suggestion\n        for (const mutation of this.queue.peek()) {\n            await this.transport.post(mutation)\n            this.queue.remove(mutation)\n        }\n```",
            path: "src/sync/client.ts",
            side: "new",
            line: 49,
            startLine: 47,
        },
        { kind: "placedReply", id: "d3", body: "Agreed — suggestion below.", target: "t1" },
    ],
}

/// The same draft after the author pushed: its line comments were written
/// against commits the pull request has moved past.
export const staleDraft: ReviewDraft = {
    ...reviewDraft,
    items: [
        {
            kind: "unplacedInline",
            id: "d1",
            body: "Worth a line on what happens past the cap?",
            path: "src/sync/queue.ts",
            side: "new",
            line: 3,
            basis: { head: "1a2b3c4d".padEnd(40, "e"), base: BASE },
        },
        { kind: "unplacedReply", id: "d3", body: "Agreed — suggestion below.", target: "t-gone" },
    ],
}

function operation(phase: ReviewOperationState["phase"]): ReviewOperationState {
    const posted = { step: { kind: "inlineComment", item: "d1" }, outcome: { kind: "confirmed", providerId: "r1" } } as const
    const uncertain = { step: { kind: "inlineComment", item: "d2" }, outcome: { kind: "uncertain" } } as const
    const failed = {
        step: { kind: "reply", item: "d3" },
        outcome: { kind: "failed", reason: "The thread was resolved and locked." },
    } as const
    const submitted = phase === "submitted"
    return {
        id: "op-1",
        phase,
        ledger: submitted ? [posted] : [posted, uncertain, failed],
        partial:
            phase === "paused"
                ? { succeeded: [posted], unresolved: [uncertain], failed: [failed] }
                : null,
        receipt: submitted
            ? { reviewId: "PRR_1", decision: "requestChanges", remainingPendingReview: null }
            : null,
    }
}

export const runningOperation = operation("running")
export const pausedOperation = operation("paused")
export const submittedOperation = operation("submitted")

// ----------------------------------------------------- awkward content ----

const iconFile: DiffFile = {
    oldPath: "assets/status-waiting.png",
    newPath: "assets/status-waiting.png",
    oldMode: "100644",
    newMode: "100644",
    status: { kind: "modified" },
    additions: null,
    deletions: null,
    content: { kind: "binary" },
}

const lockFile: DiffFile = { ...iconFile, oldPath: "bun.lock", newPath: "bun.lock", additions: 4210, deletions: 3977, content: { kind: "tooLarge" } }

const generatedFile: DiffFile = {
    ...iconFile,
    oldPath: "src/sync/schema.generated.ts",
    newPath: "src/sync/schema.generated.ts",
    additions: 640,
    deletions: 12,
    content: { kind: "withheld" },
}

const withImage = `${pullRequestDetail.description}
## Screenshot

![The status bar with two mutations waiting](https://images.example/atlas/status-bar.png)

<!-- Reviewers: delete this line before merging. -->
`

/// A pull request with everything a provider can send that a tidy one does
/// not: an outdated thread, a thread across a range, a minimised and a
/// deleted comment, an image in the description, and files that arrive
/// without their text.
export const awkwardDetail: PullRequestDetail = {
    ...pullRequestDetail,
    description: withImage,
    conversation: [
        ...pullRequestDetail.conversation,
        {
            review: "changesRequested",
            resolved: null,
            comment: {
                ...comment("c4", "sam-okoro", "This needs a soak test before it merges.", 3 * HOUR),
                minimizedReason: "outdated",
            },
        },
        {
            review: null,
            resolved: null,
            comment: { ...comment("c5", "priya-raman", "", 2 * HOUR), deleted: true },
        },
        {
            review: "dismissed",
            resolved: null,
            comment: comment("c6", "sam-okoro", "Dismissing my review — the soak ran overnight and was clean.", HOUR),
        },
        {
            review: null,
            resolved: null,
            comment: comment("c7", null as unknown as string, "Left by an account that no longer exists.", 30 * 60),
        },
    ],
    checks: [
        { name: "build", state: "passing", url: null },
        { name: "test (node 22)", state: "failing", url: "https://ci.example/runs/1" },
        { name: "test (node 24)", state: "pending", url: null },
        { name: "lint", state: "neutral", url: null },
        { name: "soak", state: "cancelled", url: null },
        { name: "deploy preview", state: "unknown", url: null },
    ],
    threads: [
        ...pullRequestDetail.threads,
        {
            id: "t3",
            path: "src/sync/client.ts",
            side: "new",
            line: 20,
            startSide: "new",
            startLine: 18,
            originalLine: 20,
            originalStartLine: 18,
            resolved: false,
            outdated: false,
            replyable: true,
            comments: [
                comment("t3c1", "sam-okoro", "These three lines read as one decision. Extract `sendOrQueue`?", 6 * HOUR),
            ],
        },
        {
            id: "t4",
            path: "src/sync/client.ts",
            side: "old",
            line: null,
            startSide: null,
            startLine: null,
            originalLine: 44,
            originalStartLine: null,
            resolved: false,
            outdated: true,
            replyable: false,
            comments: [
                comment("t4c1", "priya-raman", "Is this TODO tracked anywhere?", 2 * DAY),
                comment("t4c2", "robin-vale", "It is this pull request.", 2 * DAY - HOUR),
            ],
        },
    ],
    files: [...syncFiles, iconFile, generatedFile, lockFile],
    unlistedFiles: 37,
    row: { ...pullRequestDetail.row, checks: "failing", unresolvedThreads: 3 },
    reviewers: [
        { name: "priya-raman", stance: "approved" },
        { name: "sam-okoro", stance: "dismissed" },
    ],
}

// ------------------------------------------------------ state and reads ----

/// Merged from SpecForge and read again while still listed: the header says
/// so, and Merge offers nothing more.
export const mergedDetail: PullRequestDetail = { ...pullRequestDetail, state: "merged" }

/// Closed without merging: GitHub can reopen it.
export const closedDetail: PullRequestDetail = { ...pullRequestDetail, state: "closed" }

/// A reviewer who approved without writing anything, one person and one team
/// still awaited. The row counts the same: two approvals, two pending.
export const bareApprovalDetail: PullRequestDetail = {
    ...pullRequestDetail,
    row: { ...pullRequestDetail.row, review: { approvals: 2, changesRequested: 0, pending: 2 } },
    conversation: [
        ...pullRequestDetail.conversation,
        { review: "approved", resolved: null, comment: comment("c8", "sam-okoro", "", HOUR) },
    ],
    reviewers: [
        { name: "priya-raman", stance: "approved" },
        { name: "sam-okoro", stance: "approved" },
    ],
    awaitedReviewers: ["lee-chen"],
    awaitedTeams: 1,
}

/// A current thread across new lines 18–20 of `src/sync/client.ts`, which
/// renders under line 20, its heading naming the range.
export const rangedThreadDetail: PullRequestDetail = {
    ...pullRequestDetail,
    threads: [
        ...pullRequestDetail.threads,
        {
            id: "t5",
            path: "src/sync/client.ts",
            side: "new",
            line: 20,
            startSide: "new",
            startLine: 18,
            originalLine: 20,
            originalStartLine: 18,
            resolved: false,
            outdated: false,
            replyable: true,
            comments: [
                comment("t5c1", "sam-okoro", "These three lines read as one decision. Extract `sendOrQueue`?", 3 * HOUR),
            ],
        },
    ],
    row: { ...pullRequestDetail.row, unresolvedThreads: 2 },
}

// --------------------------------------------- ranges and suggestions ----

/// `src/sync/api.ts`: new lines 18–32 in one hunk (24–27 added, replacing
/// two removed lines), then new lines 40–45 in a second, so a drag past the
/// first hunk's edge has somewhere to go.
export const syncApi: DiffFile = {
    oldPath: "src/sync/api.ts",
    newPath: "src/sync/api.ts",
    oldMode: "100644",
    newMode: "100644",
    status: { kind: "modified" },
    additions: 5,
    deletions: 2,
    content: {
        kind: "hunks",
        hunks: [
            hunk(18, 18, "export async function pull(since: number) {", [
                "     const url = new URL(\"/changes\", BASE)",
                "     url.searchParams.set(\"since\", String(since))",
                "     const response = await fetch(url)",
                "     if (!response.ok) {",
                "         throw new SyncError(response.status)",
                "     }",
                "-    const body = await response.json()",
                "-    return body.changes",
                "+    const body: unknown = await response.json()",
                "+    if (!isChangeList(body)) {",
                "+        throw new SyncError(422)",
                "+    }",
                "     return body.changes",
                " }",
                " ",
                " export async function push(changes: Change[]) {",
                "     const response = await fetch(new URL(\"/changes\", BASE), {",
            ]),
            hunk(38, 40, "export async function push(changes: Change[]) {", [
                "         method: \"POST\",",
                "         body: JSON.stringify(changes),",
                "+        headers: { \"content-type\": \"application/json\" },",
                "     })",
                "     return response.ok",
                " }",
            ]),
        ],
    },
}

/// A thread on new lines 24–25 of `src/sync/api.ts` whose comment suggests a
/// change: shown as those lines removed and its own added.
const suggestingThread: ReviewThread = {
    id: "t6",
    path: "src/sync/api.ts",
    side: "new",
    line: 25,
    startSide: "new",
    startLine: 24,
    originalLine: 25,
    originalStartLine: 24,
    resolved: false,
    outdated: false,
    replyable: true,
    comments: [
        comment(
            "t6c1",
            "sam-okoro",
            "One guard reads better:\n\n```suggestion\n    const body = parseChangeList(await response.json())\n```",
            2 * HOUR,
        ),
    ],
}

/// The same suggestion on a thread the provider reports outdated: its lines
/// alone, since the lines it was on are not the ones shown.
const outdatedSuggestingThread: ReviewThread = {
    ...suggestingThread,
    id: "t7",
    line: null,
    startLine: null,
    startSide: null,
    outdated: true,
    comments: [
        comment(
            "t7c1",
            "sam-okoro",
            "Before the guard landed:\n\n```suggestion\n    return (await response.json()).changes ?? []\n```",
            DAY,
        ),
    ],
}

/// The world's pull request with one-word edits and long Markdown lines
/// among its files (`diff-view`: *Changed Words Are Emphasised*, *Lines Can
/// Wrap*).
export const readingAidsDetail: PullRequestDetail = {
    ...pullRequestDetail,
    files: [...readingAidFiles, ...pullRequestDetail.files],
}

/// The world's pull request with `src/sync/api.ts` among its files.
function withApi(threads: PullRequestDetail["threads"]): PullRequestDetail {
    return {
        ...pullRequestDetail,
        files: [...pullRequestDetail.files, syncApi],
        threads: [...pullRequestDetail.threads, ...threads],
        row: { ...pullRequestDetail.row, unresolvedThreads: pullRequestDetail.row.unresolvedThreads + threads.length },
    }
}

/// A suggestion on current lines of `src/sync/api.ts`.
export const suggestionDetail: PullRequestDetail = withApi([suggestingThread])

/// A suggestion on an outdated thread of `src/sync/api.ts`.
export const outdatedSuggestionDetail: PullRequestDetail = withApi([outdatedSuggestingThread])

/// `src/sync/api.ts` with no thread of its own: the file the range gestures
/// are tried on.
export const commentingDetail: PullRequestDetail = withApi([])

/// A review whose comment on new lines 24–27 of `src/sync/api.ts` suggests a
/// change, as the draft card and the Finish review sheet show it.
export const suggestionDraft: ReviewDraft = {
    ...reviewDraft,
    decision: "comment",
    summary: "One suggestion on the response check.",
    items: [
        {
            kind: "placedInline",
            id: "d4",
            body: "Narrow it in one place:\n\n```suggestion\n    const body = parseChangeList(await response.json())\n```",
            path: "src/sync/api.ts",
            side: "new",
            line: 27,
            startLine: 24,
        },
    ],
}

/// A busy pull request: the read kept the newest entries and counted the
/// rest.
export const omittedDetail: PullRequestDetail = {
    ...pullRequestDetail,
    omittedComments: 40,
    omittedThreads: 3,
    providerViewed: [],
}

// ---------------------------------------------------------- bitbucket ----

export const BITBUCKET_PULL_REQUEST: PullRequestReference = {
    provider: "bitbucket",
    owner: "northwind",
    repo: "handbook",
    number: 41,
}

const handbookFile: DiffFile = {
    oldPath: "onboarding/week-one.md",
    newPath: "onboarding/week-one.md",
    oldMode: null,
    newMode: null,
    status: { kind: "modified" },
    additions: 6,
    deletions: 3,
    content: {
        kind: "hunks",
        hunks: [
            hunk(1, 1, null, [
                " # Week one",
                " ",
                "-Monday: accounts, laptop, lunch.",
                "-Tuesday to Friday: shadow your team.",
                "-Ask questions.",
                "+## Monday",
                "+",
                "+Accounts, laptop, lunch with your onboarding buddy.",
                "+",
                "+## Tuesday to Friday",
                "+",
                "+Shadow your team. Ship one small change by Friday.",
                " ",
            ]),
        ],
    },
}

/// BitBucket's shape of the same thing: display names for authors, tasks, no
/// checks, general comments that can be resolved, and no draft reviews.
/// The onboarding pull request's commits, newest first, as BitBucket lists
/// them: full hashes, where its payload and a last mark name short ones.
export const bitbucketCommits: PullRequestCommitsOutcome = {
    kind: "commits",
    commits: [
        [HEAD, "Give week one a goal", "Priya Raman", 2 * HOUR],
        ["a7b6c5d4".padEnd(40, "1"), "Split week one into days", "Priya Raman", 5 * HOUR],
        ["0f9e8d7c".padEnd(40, "2"), "Move the laptop checklist out", "Jonas Berg", 2 * DAY],
    ].map(([id, headline, author, ago]) => ({
        id: id as string,
        headline: headline as string,
        author: author as string,
        committedAtUnix: NOW - (ago as number),
        url: `https://bitbucket.org/northwind/handbook/commits/${id as string}`,
    })),
    total: 3,
}

export const bitbucketDetail: PullRequestDetail = {
    reference: BITBUCKET_PULL_REQUEST,
    row: bitbucketPullRequests.pullRequests[0]!,
    headBranch: "onboarding-week",
    baseBranch: "main",
    headCommit: HEAD,
    baseCommit: BASE,
    author: "Priya Raman",
    description: "Splits week one into days, and gives it a goal.\n\n* [ ] Check the buddy list is current\n* [ ] Link the laptop checklist",
    conversation: [
        {
            review: null,
            resolved: false,
            comment: { ...comment("101", "Sam Okoro", "Can we name the buddy in the calendar invite too?", 7 * HOUR), url: null },
        },
        {
            review: null,
            resolved: true,
            comment: { ...comment("102", "Robin Vale", "Typo in the heading — fixed in the last push?", 6 * HOUR), url: null },
        },
    ],
    checks: [],
    threads: [
        {
            id: "201",
            path: "onboarding/week-one.md",
            side: "new",
            line: 8,
            startSide: null,
            startLine: null,
            originalLine: 8,
            originalStartLine: null,
            resolved: false,
            outdated: false,
            replyable: true,
            comments: [{ ...comment("201", "Sam Okoro", "\"One small change\" — say what counts.", 5 * HOUR), url: null }],
        },
    ],
    files: [handbookFile],
    unlistedFiles: 0,
    readAtUnix: NOW - 120,
    noLongerListed: false,
    state: "open",
    reviewers: [],
    awaitedReviewers: ["Sam Okoro"],
    awaitedTeams: 0,
    omittedComments: 0,
    omittedThreads: 0,
    providerViewed: [],
}

// ----------------------------------------------------------- commands ----

export interface PullRequestWorld {
    /// The pull request shown. The world's own by default.
    detail?: PullRequestDetail
    /// What the read answers instead of the detail: a failure, or a deferral.
    outcome?: PullRequestDetailOutcome
    /// The review under way, if any.
    draft?: ReviewDraft
    /// Why reviewing is off.
    blockedReason?: BlockedReason
    /// Capabilities the provider or the credential does not grant, by reason.
    unavailable?: Partial<Record<ReviewCapabilityName, string>>
    /// A submission that has started.
    operation?: ReviewOperationState
    /// The draft was written against commits the pull request has moved past.
    staleBasis?: boolean
    /// Review progress per path, over "unviewed".
    progress?: Record<string, Partial<FileReviewProgress>>
    /// The repository's file groups, in order.
    groups?: string[]
    /// What reading a description's image answers.
    contentImage?: PullRequestContentImageOutcome
    /// What reading the pull request's commits answers, for the rail.
    commits?: PullRequestCommitsOutcome
    /// The head commit at the reader's last mark; the detail's head by
    /// default, so no commit is new.
    lastMarkedHead?: string | null
    /// What a file text read answers, by path, in place of the version the
    /// file's hunks suggest: a modified OpenSpec artifact's whole text.
    fileTexts?: Record<string, string[]>
}

/// The service's own sentence for a decision the provider does not offer the
/// viewer (`worded` in `crates/openspec-app/src/review_actions.rs`): what an
/// author sees against Approve on their own pull request.
export const DECISION_UNAVAILABLE = "this decision is not offered by the provider's current capability"

const CAPABILITIES: ReviewCapabilityName[] = ["comment", "approve", "requestChanges", "inlineComment", "reply"]

function placed(input: DraftItemInput, id: string): DraftItem {
    if (input.kind === "carried") { return input.item }
    if (input.kind === "newReply") {
        return { kind: "placedReply", id, body: input.body, target: input.target }
    }
    return {
        kind: "placedInline",
        id,
        body: input.body,
        path: input.path,
        side: input.side,
        line: input.line,
        ...(input.startLine == null ? {} : { startLine: input.startLine }),
    }
}

/// Overrides for `worldCommands` that put one pull request in a given state.
export function pullRequestCommands(world: PullRequestWorld = {}): StoryCommands {
    const detail = world.detail ?? pullRequestDetail
    const reference = detail.reference
    let draft = world.draft ? { ...world.draft, reference } : null
    let nextItem = 100

    const announce = () => {
        if (draft) {
            emitServerEvent(EVENT_REVIEW_ACTION_CHANGED, { kind: "draft", reference, revision: draft.revision })
        }
    }
    const emptyDraft = (revision: number): ReviewDraft => ({
        id: "draft-1",
        reference,
        revision,
        basis: { head: detail.headCommit, base: detail.baseCommit },
        decision: "comment",
        summary: "",
        items: [],
    })
    const actionState = (): ReviewActionState => ({
        reference,
        draft,
        capabilities: CAPABILITIES.map((name) => ({
            name,
            available: world.unavailable?.[name] === undefined,
            reason: world.unavailable?.[name] ?? null,
        })),
        blockedReason: world.blockedReason ?? null,
        operation: world.operation ?? null,
        staleBasis: world.staleBasis ?? false,
    })
    // Whole-file marks the reader makes in the story, by path, over
    // `world.progress`. A story's commands are built once per page, so a
    // mark sticks across revisits to the story until a page reload.
    const marked = new Map<string, boolean>()
    const progress = (): ReviewProgress => {
        const files = detail.files.map((file): FileReviewProgress => {
            const path = file.newPath ?? file.oldPath ?? ""
            const given = { ...progressOf(file, "unviewed"), ...world.progress?.[path] }
            const mark = marked.get(path)
            if (mark === undefined) { return given }
            return { ...given, state: mark ? "viewed" : "unviewed", hunks: given.hunks?.map(() => mark) ?? null }
        })
        const count = (state: FileReviewProgress["state"]) => files.filter((file) => file.state === state).length
        return {
            files,
            viewed: count("viewed"),
            changedSinceViewed: count("changedSinceViewed"),
            skipped: count("skipped"),
            total: files.length,
            lastMarkedHead: world.lastMarkedHead === undefined ? detail.headCommit : world.lastMarkedHead,
            headCommit: detail.headCommit,
            baseCommit: detail.baseCommit,
            groups: world.groups ?? [],
        }
    }
    const image = { kind: "image", mime: "image/png", width: ICON_WIDTH, height: ICON_HEIGHT } as const

    return {
        get_pull_request_detail: (): PullRequestDetailOutcome => world.outcome ?? { kind: "detail", detail },
        get_pull_request_file: ({ path }): PullRequestFileOutcome => {
            const file = detail.files.find((candidate) => candidate.newPath === path) ?? detail.files[0]!
            // A withheld file loads as text; here, the client's.
            return { kind: "file", file: file.content.kind === "withheld" ? { ...file, content: syncClient.content } : file }
        },
        // A file's new version for expanding its context: what its hunks
        // show, around plain unchanged lines; a deleted file has none.
        get_pull_request_file_text: ({ path }): PullRequestFileTextOutcome => {
            const text = world.fileTexts?.[path as string]
            if (text) { return { kind: "text", lines: text } }
            const file = detail.files.find((candidate) => candidate.newPath === path)
            return file === undefined
                ? { kind: "failed", reason: "refused", untilUnix: null }
                : { kind: "text", lines: versionText(file) }
        },
        get_pull_request_commits: (): PullRequestCommitsOutcome =>
            world.commits ?? (reference.provider === "bitbucket" ? bitbucketCommits : pullRequestCommits),
        get_pull_request_file_image: (): PullRequestImageOutcome => ({
            kind: "images",
            old: { ...image, data: iconBefore },
            new: { ...image, data: iconAfter },
        }),
        get_pull_request_content_image: (): PullRequestContentImageOutcome =>
            world.contentImage ?? { ...image, data: iconAfter, finalHost: "images.example" },
        get_review_progress: progress,
        set_file_viewed: ({ path, viewed }) => {
            marked.set(path as string, viewed as boolean)
            emitServerEvent(EVENT_REVIEW_PROGRESS_CHANGED, reference)
            return null
        },
        get_review_action_state: actionState,
        create_review_draft: () => {
            draft ??= emptyDraft(1)
            announce()
            return draft
        },
        edit_review_draft: ({ decision, summary, items }) => {
            const current = draft ?? emptyDraft(0)
            draft = {
                ...current,
                revision: current.revision + 1,
                decision: decision as ReviewDecision,
                summary: (summary as string | null) ?? "",
                items: (items as DraftItemInput[]).map((input) => placed(input, `d${nextItem++}`)),
            }
            announce()
            return draft
        },
        recover_review_draft: () => {
            const current = draft ?? emptyDraft(0)
            draft = { ...current, revision: current.revision + 1, basis: { head: detail.headCommit, base: detail.baseCommit } }
            announce()
            return draft
        },
        start_review_draft_over: () => {
            draft = emptyDraft((draft?.revision ?? 0) + 1)
            announce()
            return draft
        },
        prepare_review_submission: () => ({
            id: "confirm-1",
            text: `Submit this review to ${reference.owner}/${reference.repo} #${reference.number}?`,
        }),
        confirm_review_submission: () => null,
        cancel_review_submission: () => null,
        act_on_pull_request: () => null,
        resume_review_operation: () => null,
        abandon_review_operation: () => null,
    }
}

/// Review progress with every state a file can be in, over the awkward
/// pull request's files, in two groups.
export const mixedProgress: Pick<PullRequestWorld, "progress" | "groups"> = {
    groups: ["Tests", "Docs"],
    progress: {
        [syncQueue.newPath!]: { state: "viewed" },
        [syncClient.newPath!]: { state: "partlyViewed", hunks: [true, false] },
        [syncTest.newPath!]: { state: "changedSinceViewed", group: "Tests" },
        [syncDocs.newPath!]: { state: "unviewed", group: "Docs" },
        "bun.lock": { state: "skipped", matched: "*.lock", reason: "pattern", included: false },
        "src/sync/schema.generated.ts": { state: "skipped", matched: "**/*.generated.ts", reason: "pattern", included: false },
    },
}

/// The world's pull request after a push: three of its four files were
/// viewed and have changed since; the first, which Files opens on, is still
/// viewed. Files offers the three, "3 files changed since you viewed them"
/// (`pr-review-workspace`: *Files Offers What Changed Since Viewed*).
export const changedSincePush: Pick<PullRequestWorld, "progress"> = {
    progress: {
        [syncQueue.newPath!]: { state: "viewed" },
        [syncClient.newPath!]: { state: "changedSinceViewed" },
        [syncTest.newPath!]: { state: "changedSinceViewed" },
        [syncDocs.newPath!]: { state: "changedSinceViewed" },
    },
}

/// The world's pull request begun on GitHub: GitHub reports all four files
/// viewed; here the first is viewed already, the client partly and its test
/// not at all, and the docs changed since they were viewed, which a local
/// mark keeps. Files offers the two, "2 files you marked viewed on GitHub
/// aren't viewed here" (`pull-request-viewer`: *GitHub Viewed Marks Can Be
/// Imported*).
export const viewedOnGithub: Pick<PullRequestWorld, "detail" | "progress"> = {
    detail: { ...pullRequestDetail, providerViewed: syncFiles.map((file) => file.newPath!) },
    progress: {
        [syncQueue.newPath!]: { state: "viewed" },
        [syncClient.newPath!]: { state: "partlyViewed", hunks: [true, false] },
        [syncTest.newPath!]: { state: "unviewed" },
        [syncDocs.newPath!]: { state: "changedSinceViewed" },
    },
}

/// The awkward pull request's seven listed files with one viewed and two
/// skipped by a pattern, beside its 37 unlisted ones: every count of files to
/// view reads one denominator, five (`pr-review-workspace`: *Every count
/// agrees*).
export const agreeingProgress: Pick<PullRequestWorld, "progress"> = {
    progress: {
        [syncQueue.newPath!]: { state: "viewed" },
        "bun.lock": { state: "skipped", matched: "*.lock", reason: "pattern", included: false },
        "src/sync/schema.generated.ts": { state: "skipped", matched: "**/*.generated.ts", reason: "pattern", included: false },
    },
}

/// A file the build writes into `dist/`, which the base commit's root
/// `.gitattributes` marks `linguist-generated`.
function builtFile(path: string, additions: number): DiffFile {
    return { ...generatedFile, oldPath: null, newPath: path, oldMode: null, status: { kind: "added" }, additions, deletions: 0 }
}

/// The world's pull request with the two bundles its build wrote, which
/// `.gitattributes` marks generated (`pull-request-viewer`: *Generated Files
/// Are Skipped*).
export const generatedFilesDetail: PullRequestDetail = {
    ...pullRequestDetail,
    files: [...pullRequestDetail.files, builtFile("dist/sync.js", 1840), builtFile("dist/sync.js.map", 1)],
}

/// Its progress: both bundles generated, so each is labelled and starts
/// collapsed, yet both stay files to view and count in the figures.
export const generatedProgress: Pick<PullRequestWorld, "progress"> = {
    progress: {
        "dist/sync.js": { generated: true },
        "dist/sync.js.map": { generated: true },
    },
}

/// The world's pull request adding a root `.gitattributes` that marks
/// everything under `src/` generated: were the head's attributes read, its
/// own source files would leave the review. The base branch has no such
/// file, so nothing is generated and every file under `src/` stays to be
/// viewed (`pull-request-viewer`: *A pull request cannot skip its own
/// files*).
export const gitattributesAddedDetail: PullRequestDetail = {
    ...pullRequestDetail,
    files: [
        addedFile(".gitattributes", ["# Build output", "src/** linguist-generated"]),
        ...pullRequestDetail.files,
    ],
}

// ------------------------------------------------------ OpenSpec change ----

const CHANGE = "openspec/changes/queue-offline-mutations"

/// A file the pull request adds, every line of it in the diff.
function addedFile(path: string, lines: string[]): DiffFile {
    return {
        oldPath: null,
        newPath: path,
        oldMode: null,
        newMode: "100644",
        status: { kind: "added" },
        additions: lines.length,
        deletions: 0,
        content: { kind: "hunks", hunks: [hunk(0, 1, null, lines.map((line) => `+${line}`))] },
    }
}

/// A file the pull request changes, with one hunk.
function changedFile(path: string, start: number, patch: string[], oldPath = path): DiffFile {
    const lines = hunk(start, start, null, patch)
    return {
        oldPath,
        newPath: path,
        oldMode: "100644",
        newMode: "100644",
        status: oldPath === path ? { kind: "modified" } : { kind: "renamed", similarity: 96 },
        additions: patch.filter((line) => line.startsWith("+")).length,
        deletions: patch.filter((line) => line.startsWith("-")).length,
        content: { kind: "hunks", hunks: [lines] },
    }
}

const proposalLines = [
    "# Queue Offline Mutations",
    "",
    "## Why",
    "",
    "Edits made while the connection is down are dropped today. A reader who works on a train loses",
    "everything they typed since the last tunnel.",
    "",
    "## What Changes",
    "",
    "- **A persisted queue.** Mutations made offline are queued, with their counter, and replayed",
    "  oldest first when the connection returns.",
    "- **Conflicts surface.** A mutation the server refuses on replay is shown as a conflict; the",
    "  rest of the queue still drains.",
    "",
    "```mermaid",
    "flowchart LR",
    "    E[Edit] --> Q{Online?}",
    "    Q -->|no| P[Queue]",
    "    Q -->|yes| S[Send]",
    "    P -->|reconnect| S",
    "```",
    "",
    "## Impact",
    "",
    "- `src/sync/queue.ts` (new), `src/sync/client.ts`.",
    "- No server change.",
]

const tasksLines = [
    "## 1. Queue",
    "",
    "- [x] 1.1 `src/sync/queue.ts`: a persisted queue with its counter.",
    "- [x] 1.2 Replay oldest first when the connection returns.",
    "- [ ] 1.3 Surface a refused replay as a conflict.",
    "",
    "## 2. Verification",
    "",
    "- [x] 2.1 `queue.test.ts`: a restart between two edits keeps both.",
    "- [ ] 2.2 Manual check on a throttled connection.",
]

const specLines = [
    "## ADDED Requirements",
    "",
    "### Requirement: Offline Mutations Are Queued",
    "",
    "A mutation made while offline SHALL be queued and replayed, oldest first, when the connection",
    "returns. A mutation the server refuses on replay SHALL surface as a conflict, and the rest of the",
    "queue SHALL still drain.",
    "",
    "#### Scenario: Two edits on a train",
    "- **WHEN** a reader makes two edits offline and the connection returns",
    "- **THEN** both are sent, the first edit first",
]

/// The world's pull request adding an OpenSpec change: proposal, tasks and
/// a spec delta, each whole in the diff, so the Change tab renders them
/// from the hunks and reads nothing.
export const changeAddedDetail: PullRequestDetail = {
    ...pullRequestDetail,
    files: [
        ...pullRequestDetail.files,
        addedFile(`${CHANGE}/proposal.md`, proposalLines),
        addedFile(`${CHANGE}/tasks.md`, tasksLines),
        addedFile(`${CHANGE}/specs/sync/spec.md`, specLines),
    ],
}

/// The tasks file after a push that ticks two tasks: its whole text, which
/// the Change tab reads once.
const tasksAfter = tasksLines.map((line) => line
    .replace("- [ ] 1.3", "- [x] 1.3")
    .replace("- [ ] 2.2", "- [x] 2.2"))

/// The world's pull request modifying an OpenSpec change's `tasks.md`: the
/// Change tab answers it with a file text read.
export const changeTasksDetail: PullRequestDetail = {
    ...pullRequestDetail,
    files: [
        ...pullRequestDetail.files,
        changedFile(`${CHANGE}/tasks.md`, 5, [
            "-- [ ] 1.3 Surface a refused replay as a conflict.",
            "+- [x] 1.3 Surface a refused replay as a conflict.",
            " ",
            " ## 2. Verification",
            " ",
            " - [x] 2.1 `queue.test.ts`: a restart between two edits keeps both.",
            "-- [ ] 2.2 Manual check on a throttled connection.",
            "+- [x] 2.2 Manual check on a throttled connection.",
        ]),
    ],
}

export const changeTasksTexts: Record<string, string[]> = { [`${CHANGE}/tasks.md`]: tasksAfter }

const ARCHIVED = "openspec/changes/archive/2026-12-14-retry-with-backoff"

/// The world's pull request touching two changes: it adds one and archives
/// another, whose moved artifacts are read.
export const twoChangesDetail: PullRequestDetail = {
    ...changeAddedDetail,
    files: [
        ...changeAddedDetail.files,
        changedFile(`${ARCHIVED}/proposal.md`, 1, [" # Retry With Backoff"], "openspec/changes/retry-with-backoff/proposal.md"),
        changedFile(`${ARCHIVED}/tasks.md`, 1, [" ## 1. Retry"], "openspec/changes/retry-with-backoff/tasks.md"),
    ],
}

export const twoChangesTexts: Record<string, string[]> = {
    [`${ARCHIVED}/proposal.md`]: [
        "# Retry With Backoff",
        "",
        "## Why",
        "",
        "A failed send is retried at once, and again, until the server falls over a second time.",
        "",
        "## What Changes",
        "",
        "- Retries wait 400 ms, doubling, up to eight attempts.",
    ],
    [`${ARCHIVED}/tasks.md`]: [
        "## 1. Retry",
        "",
        "- [x] 1.1 `src/sync/retry.ts`: the backoff.",
        "- [x] 1.2 Tests.",
    ],
}

/// A change whose proposal holds raw HTML and a diagram: the HTML stays
/// text, the diagram its source, and no image is read.
export const changeUntrustedDetail: PullRequestDetail = {
    ...pullRequestDetail,
    files: [
        ...pullRequestDetail.files,
        addedFile(`${CHANGE}/proposal.md`, [
            "# Hostile Proposal",
            "",
            "<script>window.__changeTabScript = true</script>",
            "",
            "<img src=\"x\" onerror=\"window.__changeTabImage = true\">",
            "",
            "Inline <b>bold</b> stays text.",
            "",
            "```mermaid",
            "flowchart LR",
            "    A --> B",
            "```",
            "",
            "![remote](https://images.example/tracker.png)",
        ]),
    ],
}
