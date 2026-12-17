import type { Meta, StoryObj } from "@storybook/react-vite"
import { MINIMAL_VIEWPORTS } from "storybook/viewport"
import { WindowAt } from "../.storybook/WindowAt"
import {
    agreeingProgress,
    awkwardDetail,
    bareApprovalDetail,
    BITBUCKET_PULL_REQUEST,
    bitbucketCommits,
    bitbucketDetail,
    changedSincePush,
    changeAddedDetail,
    changeTasksDetail,
    changeTasksTexts,
    changeUntrustedDetail,
    closedDetail,
    commentingDetail,
    DECISION_UNAVAILABLE,
    generatedFilesDetail,
    generatedProgress,
    gitattributesAddedDetail,
    mergedDetail,
    mixedProgress,
    omittedDetail,
    outdatedSuggestionDetail,
    pausedOperation,
    pullRequestCommands,
    type PullRequestWorld,
    rangedThreadDetail,
    readingAidsDetail,
    reviewDraft,
    runningOperation,
    staleDraft,
    submittedOperation,
    suggestionDetail,
    suggestionDraft,
    twoChangesDetail,
    twoChangesTexts,
    viewedOnGithub,
} from "../.storybook/world/pullRequests"
import {
    bitbucketPullRequests,
    HOUR,
    NOW,
    PULL_REQUEST,
    pullRequestCommitList,
    pullRequestDetail,
    worldCommands,
} from "../.storybook/world/world"

/// One pull request in the window, in every state it can be in. Each story is
/// the world (`.storybook/world/world.ts`) with the pull request's own
/// commands replaced (`pullRequests.ts`).
const GITHUB = { kind: "pullRequest", ...PULL_REQUEST } as const
const BITBUCKET = { kind: "pullRequest", ...BITBUCKET_PULL_REQUEST } as const

/// The toolbar's viewports, with the two widths the narrow layout is held to:
/// a 390 × 844 phone, and a 1024-pixel desktop window, where it is unchanged
/// (*Narrow Panes Keep the Diff in View*).
const VIEWPORTS = {
    ...MINIMAL_VIEWPORTS,
    phone: { name: "Phone 390 × 844", styles: { width: "390px", height: "844px" }, type: "mobile" },
    desktop1024: { name: "Desktop 1024 × 768", styles: { width: "1024px", height: "768px" }, type: "desktop" },
} as const

const meta = {
    title: "Application/Pull request",
    component: WindowAt,
    parameters: {
        layout: "fullscreen",
        commands: worldCommands(pullRequestCommands()),
        viewport: { options: VIEWPORTS },
    },
    args: { at: GITHUB },
} satisfies Meta<typeof WindowAt>

export default meta
type Story = StoryObj<typeof meta>

/// The pull request in a given state.
function inState(world: PullRequestWorld, more: Parameters<typeof worldCommands>[0] = {}) {
    return { commands: worldCommands({ ...pullRequestCommands(world), ...more }) }
}

/// A tab is view state, not part of the address, so a story that shows one
/// opens the pull request and chooses it.
function onTab(name: RegExp): Pick<Story, "play"> {
    return {
        play: async ({ canvas, userEvent }) => {
            await userEvent.click(await canvas.findByRole("tab", { name }))
        },
    }
}
const DISCUSSION = onTab(/Discussion/)
const FILES = onTab(/Files/)
const CHANGE = onTab(/^Change/)

// ------------------------------------------------------ OpenSpec change ----

/// A pull request that adds an OpenSpec change: the Change tab, between
/// Overview and Discussion, renders its proposal, tasks with their count and
/// spec delta from the diff, sending nothing; the proposal's diagram shows
/// as its source (`pr-review-workspace`: *The Change Tab*).
export const ChangeAdded: Story = {
    ...CHANGE,
    parameters: inState({ detail: changeAddedDetail }),
}

/// A pull request that ticks tasks in a change's `tasks.md`: the tab reads
/// the file's text at the head once, and counts its tasks.
export const ChangeTasksModified: Story = {
    ...CHANGE,
    parameters: inState({ detail: changeTasksDetail, fileTexts: changeTasksTexts }),
}

/// A pull request touching two changes, one added and one archived: a
/// selector picks the change shown.
export const TwoChanges: Story = {
    ...CHANGE,
    parameters: inState({ detail: twoChangesDetail, fileTexts: twoChangesTexts }),
}

/// The archived change of the two, chosen in the selector: its moved
/// artifacts are read.
export const TwoChangesArchived: Story = {
    parameters: inState({ detail: twoChangesDetail, fileTexts: twoChangesTexts }),
    play: async (context) => {
        await CHANGE.play!(context)
        const { canvas, userEvent } = context
        await userEvent.selectOptions(await canvas.findByRole("combobox", { name: /Change/ }), "retry-with-backoff")
    },
}

/// An artifact holding raw HTML, an image and a diagram: the HTML is text,
/// the image is not read, the diagram is its source.
export const ChangeUntrustedArtifact: Story = {
    ...CHANGE,
    parameters: inState({ detail: changeUntrustedDetail }),
}

// ------------------------------------------------------------ reading ----

export const Overview: Story = {}
export const Discussion: Story = { ...DISCUSSION }
export const Files: Story = { ...FILES }

/// Files in a 1024-pixel window: the meta and status rows, and Previous,
/// Next and the files left in the diff toolbar, as they were before the
/// narrow layout; no bottom bar.
export const DesktopFiles: Story = {
    ...FILES,
    globals: { viewport: { value: "desktop1024", isRotated: false } },
}

/// The checks status says how long ago the detail was read, "read 4 min
/// ago", kept current each minute; its tooltip gives the exact time
/// (*Actionable PR Status*).
export const ReadFourMinutesAgo: Story = {
    parameters: inState({ detail: { ...pullRequestDetail, readAtUnix: NOW - 4 * 60 } }),
}

/// Every state a file's review can be in — viewed, partly viewed, changed
/// since, skipped by a pattern — with the repository's file groups.
export const ReviewProgress: Story = {
    ...FILES,
    parameters: inState({ detail: awkwardDetail, ...mixedProgress }),
}

/// Two bundles the build wrote into `dist/`, which the base commit's root
/// `.gitattributes` marks `linguist-generated`: each stays in the tree with
/// a quiet "generated" marker and counts among the files to view, and the
/// selected one says "Generated (.gitattributes)" in its header and starts
/// collapsed (`pull-request-viewer`: *Generated Files Are Collapsed*).
export const GeneratedFiles: Story = {
    parameters: inState({ detail: generatedFilesDetail, ...generatedProgress }),
    play: async (context) => {
        await FILES.play!(context)
        const { canvas, userEvent } = context
        await userEvent.click(await canvas.findByRole("treeitem", { name: /^dist\/sync\.js;/ }))
    },
}

/// A pull request that adds `.gitattributes` marking `src/**` generated:
/// the base branch's attributes decide, and it has none, so nothing under
/// `src/` is skipped and the file list has no Skipped section. Files says
/// so above the list: "This pull request changes .gitattributes; generated
/// files follow the base branch's" (`pull-request-viewer`: *A pull request
/// cannot skip its own files*).
export const GitattributesChanged: Story = {
    parameters: inState({ detail: gitattributesAddedDetail }),
    play: async (context) => {
        await FILES.play!(context)
        const { canvas, userEvent } = context
        await userEvent.click(await canvas.findByRole("treeitem", { name: /^\.gitattributes;/ }))
    },
}

/// Back after a push: three viewed files changed since, and Files says so
/// above the diff, with Show them and Dismiss; the filter and the file stay
/// where they were (`pr-review-workspace`: *Files Offers What Changed Since
/// Viewed*).
export const ChangedSinceViewed: Story = {
    ...FILES,
    parameters: inState(changedSincePush),
}

/// Show them taken: the Changed since review filter, and the first of those
/// files in the navigator's order selected, its heading focused. A dismissal
/// lasts the session for the pull request at its commits, so this story's
/// pull request sits at a head of its own, leaving the notice in
/// `ChangedSinceViewed` until a dismissal there (a reload brings it back).
export const ChangedSinceViewedShown: Story = {
    parameters: inState({ ...changedSincePush, detail: { ...pullRequestDetail, headCommit: "5a1e5a1e".padEnd(40, "c") } }),
    play: async (context) => {
        await FILES.play!(context)
        const { canvas, userEvent } = context
        await userEvent.click(await canvas.findByRole("button", { name: "Show them" }))
    },
}

/// A review begun on GitHub: Files says above the diff that 2 files marked
/// viewed there aren't viewed here, with Mark them viewed and Dismiss; the
/// file already viewed here is not counted, nor is the one changed since
/// viewed, whose own notice shows above it (`pull-request-viewer`: *GitHub
/// Viewed Marks Can Be Imported*).
export const ViewedOnGithub: Story = {
    ...FILES,
    parameters: inState(viewedOnGithub),
}

/// Mark them viewed taken: both files marked viewed here, one write after
/// the other, the file shown still selected and open and the notice gone,
/// focus on the toolbar. Its pull request sits at a head of its own, so the
/// files it takes leave `ViewedOnGithub`'s notice alone. The marks and the
/// taken files last until a page reload, so a revisit opens on the state
/// the play leaves, and the play then has nothing to click.
export const ViewedOnGithubImported: Story = {
    parameters: inState({
        ...viewedOnGithub,
        detail: { ...viewedOnGithub.detail!, headCommit: "1a2b3c4d".padEnd(40, "e") },
    }),
    play: async (context) => {
        await FILES.play!(context)
        const { canvas, userEvent } = context
        // The tab names its progress once the progress read lands, which is
        // when the notice can show.
        await canvas.findByRole("tab", { name: /files viewed/ })
        const mark = canvas.queryByRole("button", { name: "Mark them viewed" })
        if (mark) { await userEvent.click(mark) }
    },
}

/// Seven files listed, two skipped, one viewed, 37 not listed: the Files
/// tab reads 1/5, the header 1 of 5 files viewed · 2 skipped, the toolbar
/// 4 left, and the Finish review sheet the same (`pr-review-workspace`:
/// *Every count agrees*).
export const EveryCountAgrees: Story = {
    ...FILES,
    parameters: inState({ detail: awkwardDetail, ...agreeingProgress, draft: reviewDraft }),
}

/// Scrolled until only the tab bar is pinned: the number and title sit
/// between the tabs and Finish review, which stays in reach at its trailing
/// edge (*Pinned Tab Bar*, *Finish review stays in reach*).
const PINNED: Pick<Story, "play"> = {
    play: async ({ canvas, canvasElement, userEvent }) => {
        await userEvent.click(await canvas.findByRole("tab", { name: /Discussion/ }))
        await canvas.findByRole("button", { name: /Finish review/ })
        let port = canvasElement.querySelector<HTMLElement>(".pull-request-view")
        while (port && !/auto|scroll/.test(getComputedStyle(port).overflowY)) { port = port.parentElement }
        if (port) { port.scrollTop = port.scrollHeight }
    },
}

export const PinnedTabBar: Story = {
    ...PINNED,
    parameters: inState({ detail: awkwardDetail, ...agreeingProgress, draft: reviewDraft }),
}

/// The keys `?` lists, opened from the Files toolbar's Keys control
/// (*Single-Key Review*, *The key sheet*).
export const KeySheet: Story = {
    parameters: inState({ detail: awkwardDetail, ...agreeingProgress }),
    play: async ({ canvas, userEvent }) => {
        await userEvent.click(await canvas.findByRole("tab", { name: /Files/ }))
        await userEvent.click(await canvas.findByRole("button", { name: "Keys" }))
    },
}

// ---------------------------------------------------------- reviewing ----

/// A review under way: its comments sit in the diff where they will land.
export const DraftInFiles: Story = {
    ...FILES,
    parameters: inState({ draft: reviewDraft }),
}

export const DraftInDiscussion: Story = {
    ...DISCUSSION,
    parameters: inState({ draft: reviewDraft }),
}

const FINISH: Pick<Story, "play"> = {
    play: async ({ canvas, userEvent }) => {
        await userEvent.click(await canvas.findByRole("button", { name: /Finish review/ }))
    },
}

export const FinishReview: Story = {
    ...FINISH,
    parameters: inState({ draft: reviewDraft }),
}

/// The author pushed while the review was being written: its line comments
/// no longer have a line.
export const DraftAfterAPush: Story = {
    ...FINISH,
    parameters: inState({ draft: staleDraft, staleBasis: true }),
}

/// A submission's progress is told in the review sheet, so these open it.
export const Submitting: Story = {
    ...FINISH,
    parameters: inState({ draft: reviewDraft, operation: runningOperation }),
}

/// A submission that stopped part-way: some comments posted, one unknown,
/// one refused.
export const SubmissionPaused: Story = {
    ...FINISH,
    parameters: inState({ draft: reviewDraft, operation: pausedOperation }),
}

export const Submitted: Story = {
    ...FINISH,
    parameters: inState({ operation: submittedOperation }),
}

/// The viewer's own pull request: a provider lets nobody approve their own.
export const OwnPullRequest: Story = {
    parameters: inState({
        unavailable: { approve: DECISION_UNAVAILABLE, requestChanges: DECISION_UNAVAILABLE },
    }),
    ...FINISH,
}

// ------------------------------------------------------------ blocked ----

export const BlockedByNewCommits: Story = {
    ...FILES,
    parameters: inState({ draft: reviewDraft, blockedReason: "staleCommits" }),
}

export const BlockedByChangedCredential: Story = {
    ...DISCUSSION,
    parameters: inState({ blockedReason: "credentialChanged" }),
}

export const BlockedByLegacyCredential: Story = {
    parameters: inState({ blockedReason: "legacyCredential" }),
}

export const BlockedByCorruptStore: Story = {
    parameters: inState({ blockedReason: "actionStoreCorrupt" }),
}

// ------------------------------------------------------- failed reads ----

export const NotListed: Story = { parameters: inState({ outcome: { kind: "notListed" } }) }
export const NotCached: Story = { parameters: inState({ outcome: { kind: "notCached" } }) }
export const Refused: Story = { parameters: inState({ outcome: { kind: "refused" } }) }
export const SignedOut: Story = { parameters: inState({ outcome: { kind: "unauthenticated" } }) }
export const Unavailable: Story = { parameters: inState({ outcome: { kind: "unavailable" } }) }
export const Transient: Story = { parameters: inState({ outcome: { kind: "transient" } }) }

/// Rate-limited with nothing read yet.
export const Deferred: Story = {
    parameters: inState({ outcome: { kind: "deferred", untilUnix: NOW + HOUR / 2, detail: null } }),
}

/// Rate-limited, with the last read still on screen.
export const DeferredWithLastRead: Story = {
    parameters: inState({
        outcome: {
            kind: "deferred",
            untilUnix: NOW + HOUR / 2,
            detail: { ...pullRequestDetail, readAtUnix: NOW - 3 * HOUR },
        },
    }),
}

/// Left the list while its last read said open: shown from the last read,
/// offering nothing, and saying it may have been merged or closed, or the
/// review request withdrawn.
export const NoLongerListed: Story = {
    parameters: inState(
        { detail: { ...pullRequestDetail, noLongerListed: true } },
        {
            get_github_pull_requests: () => ({
                status: "ok",
                stale: false,
                fetchedAtUnix: NOW - 60,
                authored: [],
                reviewRequested: [],
                withheld: 0,
            }),
        },
    ),
}

// --------------------------------------------- state, reviewers, reads ----

/// Merged and read again while still listed: the header says Merged, and the
/// merge section says so and offers nothing.
export const Merged: Story = { parameters: inState({ detail: mergedDetail }) }

/// Closed without merging: Reopen is offered, Merge and Close are not.
export const Closed: Story = { parameters: inState({ detail: closedDetail }) }

/// A reviewer who approved without writing anything is named in Overview,
/// beside the person and the team still awaited.
export const BareApprovalAndAwaited: Story = { parameters: inState({ detail: bareApprovalDetail }) }

/// The same approval in Discussion: one line, no card, no Reply.
export const BareApprovalInDiscussion: Story = {
    ...DISCUSSION,
    parameters: inState({ detail: bareApprovalDetail }),
}

/// A current thread across a range renders under the range's last line.
export const RangedThreadAtItsLine: Story = {
    parameters: inState({ detail: rangedThreadDetail }),
    play: async ({ canvas, userEvent }) => {
        await userEvent.click(await canvas.findByRole("tab", { name: /Files/ }))
        await userEvent.click(await canvas.findByRole("treeitem", { name: /client\.ts/ }))
    },
}

// ---------------------------------------- ranges and suggestions ----

/// Files, showing `src/sync/api.ts`: the file the range and suggestion
/// stories are about.
const API_FILE: Pick<Story, "play"> = {
    play: async ({ canvas, userEvent }) => {
        await userEvent.click(await canvas.findByRole("tab", { name: /Files/ }))
        await userEvent.click(await canvas.findByRole("treeitem", { name: /api\.ts/ }))
    },
}

/// A thread on new lines 24–25 whose comment suggests a change: those lines
/// removed, the suggestion's added (`pull-request-viewer`: *Suggested
/// Changes Render as Changes*).
export const SuggestionOnCurrentLines: Story = {
    ...API_FILE,
    parameters: inState({ detail: suggestionDetail }),
}

/// The same kind of suggestion on an outdated thread, in the file's
/// preamble: its own lines alone.
export const OutdatedSuggestion: Story = {
    ...API_FILE,
    parameters: inState({ detail: outdatedSuggestionDetail }),
}

/// A draft comment on new lines 24–27 that suggests a change, as the Finish
/// review sheet lists it.
export const SuggestionInFinishReview: Story = {
    ...FINISH,
    parameters: inState({ detail: commentingDetail, draft: suggestionDraft }),
}

/// The same draft comment as its card in the diff.
export const SuggestionInDraft: Story = {
    ...API_FILE,
    parameters: inState({ detail: commentingDetail, draft: suggestionDraft }),
}

/// A new comment over new lines 24–27, the lines it covers highlighted in
/// the diff and "From line" showing 24 (`pull-request-actions`: *A Range Is
/// Chosen on Its Lines*). Dragging between line controls, or a shift-click
/// on another line's control, chooses the same range with the pointer.
export const ComposerOverRange: Story = {
    parameters: inState({ detail: commentingDetail }),
    play: async (context) => {
        await API_FILE.play!(context)
        const { canvas, userEvent } = context
        await userEvent.click(await canvas.findByRole("button", { name: "Comment on new line 27 of src/sync/api.ts" }))
        await userEvent.selectOptions(await canvas.findByRole("combobox", { name: /From line/ }), "24")
    },
}

// ---------------------------------------------------- reading aids ----

/// Sets this surface's stored view state before the window mounts, and clears
/// it afterwards, with whatever the story's own clicks stored.
function stored(entries: Record<string, string>): Pick<Story, "beforeEach"> {
    const keys = [...Object.keys(entries), "specforge.diffLayout", "specforge.diffWrap"]
    return {
        beforeEach: () => {
            for (const [key, value] of Object.entries(entries)) { localStorage.setItem(key, value) }
            return () => {
                for (const key of keys) { localStorage.removeItem(key) }
            }
        },
    }
}

/// Files, showing the named file from the tree, then, for side by side,
/// choosing it: the navigator folds away beside side by side at desktop
/// widths, so the tree is used while unified.
function showing(file: RegExp, sideBySide = false): Pick<Story, "play"> {
    return {
        play: async ({ canvas, userEvent }) => {
            await userEvent.click(await canvas.findByRole("tab", { name: /Files/ }))
            await userEvent.click(await canvas.findByRole("treeitem", { name: file }))
            if (sideBySide) { await userEvent.click(await canvas.findByRole("radio", { name: "Side by side" })) }
        },
    }
}

/// One-word edits in Files, unified: the changed words carry a stronger tint
/// than their line, over the syntax colours (`diff-view`: *Changed Words
/// Are Emphasised*).
export const ChangedWordsInFiles: Story = {
    ...stored({}),
    ...showing(/retry\.ts/),
    parameters: inState({ detail: readingAidsDetail }),
}

/// The same edits side by side.
export const ChangedWordsSideBySide: Story = {
    ...stored({}),
    ...showing(/retry\.ts/, true),
    parameters: inState({ detail: readingAidsDetail }),
}

/// Wrap lines on, unified: long Markdown lines wrap within the column, their
/// numbers and markers on the first visual line (`diff-view`: *Lines Can
/// Wrap*).
export const WrappedLinesInFiles: Story = {
    ...stored({ "specforge.diffWrap": "on" }),
    ...showing(/offline-sync\.md/),
    parameters: inState({ detail: readingAidsDetail }),
}

/// Wrap lines on, side by side: each half wraps within its own column.
export const WrappedLinesSideBySide: Story = {
    ...stored({ "specforge.diffWrap": "on" }),
    ...showing(/offline-sync\.md/, true),
    parameters: inState({ detail: readingAidsDetail }),
}

/// Context expanded around `src/sync/client.ts`'s hunks (`diff-view`:
/// *Hidden Context Can Be Expanded*): the 11 lines above the first hunk, then
/// the 21 between the two, which join them. The first step reads the file's
/// new version once; the others read nothing. Revealed lines take no comment
/// action.
export const ExpandedContextInFiles: Story = {
    ...stored({}),
    play: async (context) => {
        await showing(/client\.ts/).play!(context)
        const { canvas, userEvent } = context
        const control = (name: RegExp) => canvas.findByRole("button", { name })
        await userEvent.click(await control(/^Show 11 hidden lines: src\/sync\/client\.ts, before hunk 1$/))
        await userEvent.click(await control(/^Show 20 lines below: src\/sync\/client\.ts, between hunks 1 and 2$/))
        await userEvent.click(await control(/^Show 1 hidden line: src\/sync\/client\.ts, between hunks 1 and 2$/))
    },
}

/// A busy pull request: Discussion says how many comments and threads
/// the read left out, with the way to GitHub.
export const OmittedEntries: Story = { ...DISCUSSION, parameters: inState({ detail: omittedDetail }) }

/// Files says how many threads the read left out.
export const OmittedThreadsInFiles: Story = { ...FILES, parameters: inState({ detail: omittedDetail }) }

// ---------------------------------------------------- awkward content ----

/// Mixed checks, an image in the description, a comment stripped from it.
export const AwkwardOverview: Story = {
    parameters: inState({ detail: awkwardDetail }),
}

/// A minimised comment, a deleted one, a dismissed review, a vanished
/// account, an outdated thread and a thread across a range.
export const AwkwardDiscussion: Story = {
    ...DISCUSSION,
    parameters: inState({ detail: awkwardDetail }),
}

/// An image, a file held back by the budgets, a file too large to show, and
/// more files than the provider lists.
export const AwkwardFiles: Story = {
    ...FILES,
    parameters: inState({ detail: awkwardDetail }),
}

/// Images are not fetched until asked for.
export const ImagesOnRequest: Story = {
    parameters: inState(
        { detail: awkwardDetail },
        { get_pr_content_loading: () => ({ autoShowImages: false, autoLoadLargeDiffs: false }) },
    ),
}

export const ImageRefused: Story = {
    parameters: inState({
        detail: awkwardDetail,
        contentImage: { kind: "failed", reason: "unsafeSource", untilUnix: null },
    }),
}

// ------------------------------------------------------------ commits ----

/// The rail lists the pull request's commits, newest first, in place of the
/// repository's graph; two were pushed after the reader's last mark and are
/// marked new (`pull-request-viewer`: *Pull-Request Commit Reads*).
export const CommitsSinceLastMark: Story = {
    parameters: inState({ lastMarkedHead: pullRequestCommitList[2]!.id }),
}

/// The last mark was made at a commit a force-push rewrote away: none is
/// marked new, and the rail says the history changed.
export const CommitsAfterARewrite: Story = {
    parameters: inState({ lastMarkedHead: "0badc0de".padEnd(40, "0") }),
}

/// More commits than the provider lists: the rail says how many it shows,
/// with the way to the pull request's page.
export const CommitsPastTheList: Story = {
    parameters: inState({
        lastMarkedHead: pullRequestCommitList[1]!.id,
        commits: { kind: "commits", commits: pullRequestCommitList, total: 240 },
    }),
}

/// The last mark lies past a truncated list: every listed commit is new,
/// and the rail says more than that many are.
export const CommitsMarkPastTheList: Story = {
    parameters: inState({
        lastMarkedHead: "0badc0de".padEnd(40, "0"),
        commits: { kind: "commits", commits: pullRequestCommitList, total: 240 },
    }),
}

/// The commits read failed: the rail's placeholder says why.
export const CommitsUnavailable: Story = {
    parameters: inState({ commits: { kind: "failed", reason: "unavailable", untilUnix: null } }),
}

/// The commits read waits out the provider's rate limit.
export const CommitsRateLimited: Story = {
    parameters: inState({ commits: { kind: "failed", reason: "deferred", untilUnix: NOW + 20 * 60 } }),
}

// ---------------------------------------------------------- bitbucket ----

const bitbucket = inState({ detail: bitbucketDetail })

export const BitbucketOverview: Story = { args: { at: BITBUCKET }, parameters: bitbucket }
export const BitbucketDiscussion: Story = { ...DISCUSSION, args: { at: BITBUCKET }, parameters: bitbucket }
export const BitbucketFiles: Story = { ...FILES, args: { at: BITBUCKET }, parameters: bitbucket }

/// A quiet Overview: no review decisions and only passing checks.
const unreviewed = { ...bitbucketDetail.row, review: { approvals: 0, changesRequested: 0, pending: 0 } }
export const BitbucketAwaitingReview: Story = {
    args: { at: BITBUCKET },
    parameters: inState({
        detail: {
            ...bitbucketDetail,
            row: unreviewed,
            awaitedReviewers: [],
            checks: pullRequestDetail.checks.filter(check => check.state === "passing"),
        },
    }, {
        get_bitbucket_pull_requests: () => ({ ...bitbucketPullRequests, pullRequests: [unreviewed] }),
    }),
}

/// BitBucket's commits, the last mark named by the 12-character hash its
/// payload carries: the commit after it is new.
export const BitbucketCommitsSinceLastMark: Story = {
    args: { at: BITBUCKET },
    parameters: inState({
        detail: bitbucketDetail,
        commits: bitbucketCommits,
        lastMarkedHead: "a7b6c5d4".padEnd(12, "1"),
    }),
}

// ------------------------------------------------- other views of it ----

/// One file chosen from the navigator: the image, compared.
export const ImageFile: Story = {
    parameters: inState({ detail: awkwardDetail }),
    play: async ({ canvas, userEvent }) => {
        await userEvent.click(await canvas.findByRole("tab", { name: /Files/ }))
        // By role: a long file name is drawn in two parts, so no one text
        // node holds it.
        await userEvent.click(await canvas.findByRole("treeitem", { name: /status-waiting\.png/ }))
    },
}

/// The window on a 390 × 844 phone, as it is once both side panes are put
/// away — which a phone's reader does first, and the application remembers.
/// The story sets what it remembers before the window mounts, and clears it
/// after. Below 640 pixels the header's meta and status are one line that
/// scrolls sideways, and in Files the stepping controls and Viewed sit in a
/// bar at the bottom (*Narrow Panes Keep the Diff in View*).
const PHONE: Pick<Story, "globals" | "beforeEach"> = {
    globals: { viewport: { value: "phone", isRotated: false } },
    beforeEach: () => {
        const keys = ["specforge.sidebarHidden", "specforge.railHidden"]
        for (const key of keys) { localStorage.setItem(key, "true") }
        return () => {
            for (const key of keys) { localStorage.removeItem(key) }
        }
    },
}

export const PhoneOverview: Story = { ...PHONE }

export const PhoneFiles: Story = {
    ...PHONE,
    ...FILES,
    parameters: inState({ draft: reviewDraft }),
}

/// A phone with the import notice: its words wrap above the diff, and its
/// controls stay in reach (`pull-request-viewer`: *GitHub Viewed Marks Can
/// Be Imported*). At a head of its own, as `ViewedOnGithubImported` is.
export const PhoneViewedOnGithub: Story = {
    ...PHONE,
    ...FILES,
    parameters: inState({
        ...viewedOnGithub,
        detail: { ...viewedOnGithub.detail!, headCommit: "9f8e7d6c".padEnd(40, "a") },
    }),
}

/// A phone with Wrap lines on: the Markdown file's long lines wrap at the
/// phone's width.
export const PhoneWrappedLines: Story = {
    ...PHONE,
    beforeEach: () => {
        const keys = ["specforge.sidebarHidden", "specforge.railHidden", "specforge.diffWrap"]
        localStorage.setItem("specforge.sidebarHidden", "true")
        localStorage.setItem("specforge.railHidden", "true")
        localStorage.setItem("specforge.diffWrap", "on")
        return () => {
            for (const key of keys) { localStorage.removeItem(key) }
        }
    },
    play: async ({ canvas, userEvent }) => {
        await userEvent.click(await canvas.findByRole("tab", { name: /Files/ }))
        await userEvent.click(await canvas.findByRole("button", { name: "Files and filters" }))
        await userEvent.click(await canvas.findByRole("treeitem", { name: /offline-sync\.md/ }))
    },
    parameters: inState({ detail: readingAidsDetail }),
}

/// A phone's bar, pinned: the tabs and Finish review fill it, and the title
/// gives way first.
export const PhonePinnedTabBar: Story = {
    ...PHONE,
    ...PINNED,
    parameters: inState({ detail: awkwardDetail, ...agreeingProgress, draft: reviewDraft }),
}

/// A phone with the Change tab: four tabs and Finish review in the bar.
export const PhoneChangeAdded: Story = {
    ...PHONE,
    ...CHANGE,
    parameters: inState({ detail: changeAddedDetail, ...agreeingProgress, draft: reviewDraft }),
}

/// Merging asks first.
export const ConfirmMerge: Story = {
    play: async ({ canvas, userEvent }) => {
        await userEvent.click(await canvas.findByRole("button", { name: /^Merge/ }))
    },
}

export const BitbucketMerge: Story = {
    ...BitbucketOverview,
    beforeEach: PHONE.beforeEach,
    play: async ({ canvas }) => {
        const merge = await canvas.findByRole("button", { name: "Merge…" })
        merge.scrollIntoView({ block: "center" })
    },
}
