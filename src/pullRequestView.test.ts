import { describe, expect, test } from "bun:test"
import {
    ageText,
    commitAge,
    commitMarks,
    commitPage,
    commitsFailureText,
    commitsShownText,
    freshCommitsText,
    HISTORY_CHANGED_TEXT,
    sameCommit,
    shortCommit,
    authorHue,
    changedSinceViewedWords,
    changesGitattributes,
    GITATTRIBUTES_NOTE,
    authorInitials,
    commentExcerpt,
    awaitedTeamsText,
    isReviewEvent,
    omittedText,
    pendingItemsText,
    reviewEventWords,
    stateChipText,
    announcementCallsForRead,
    answeredRead,
    askedRead,
    checkLink,
    checkStateLabel,
    deferralText,
    fileCounts,
    fileFailureText,
    textFailureText,
    fromFork,
    fileHunkStates,
    filesLeftWords,
    fileSlotSignature,
    fileViewedIn,
    endRowFor,
    END_ROW_AFTER_LINES,
    hostFileLink,
    hunkMarkKey,
    hunkMarkLabel,
    hunkStates,
    imageReadLinksToHost,
    importableViewed,
    importViewedWords,
    KEYED_BY_HEAD_REASON,
    linkedChange,
    minimisedText,
    newlySkipped,
    NO_READ,
    noticeOffersRefresh,
    noticeWords,
    popOutAddress,
    progressByPath,
    progressWords,
    readAge,
    scrollerEdges,
    shownCounterpart,
    providerPage,
    readFor,
    referenceKey,
    resolutionNotice,
    reviewNewlySubmitted,
    reviewStateLabel,
    sheetProgressText,
    shownRow,
    newlyGenerated,
    skipMark,
    splitThreads,
    threadPlace,
    unlistedFilesText,
    unresolvedThreadStep,
    viewedMark,
    type FileSlotInputs,
    type PullRequestNotice,
    type ViewRead,
    type ViewedMark,
} from "./pullRequestView"
import { TextRefusal } from "./diffContext"
import { fileTabStatus } from "./pullRequestWorkspace"
import { sameSignature } from "./slotCache"
import { shareStructure } from "./structuralShare"
import type {
    ConversationEntry,
    ArtifactStatus,
    ChangeData,
    ChangeInstance,
    DiffFile,
    FileReadFailure,
    FileReviewProgress,
    Hunk,
    PlacedInlineItem,
    PullRequestDetail,
    PullRequestLinks,
    PullRequestSummary,
    ReviewActionState,
    ReviewProgress,
    ReviewThread,
    UnplacedInlineItem,
    WorkspaceView,
} from "./types"

// ---- Fixture builders --------------------------------------------------

function row(overrides: Partial<PullRequestSummary> = {}): PullRequestSummary {
    return {
        id: 42,
        title: "Add rate limits",
        repoFullName: "acme/api",
        sourceRepoFullName: "acme/api",
        sourceBranch: "rate-limits",
        destinationBranch: "main",
        url: "https://github.com/acme/api/pull/42",
        draft: false,
        updatedAtUnix: 1_000,
        review: null,
        openTasks: 0,
        author: "ada",
        checks: "pending",
        conflicting: false,
        unresolvedThreads: 1,
        headCommit: null,
        commits: null,
        comments: null,
        ...overrides,
    }
}

function detail(overrides: Partial<PullRequestDetail> = {}): PullRequestDetail {
    return {
        reference: { provider: "github", owner: "Acme", repo: "API", number: 42 },
        row: row({ repoFullName: "Acme/API", url: "https://github.com/Acme/API/pull/42" }),
        headBranch: "rate-limits",
        baseBranch: "main",
        headCommit: "head1",
        baseCommit: "base1",
        author: "ada",
        description: "",
        conversation: [],
        checks: [],
        threads: [],
        files: [],
        unlistedFiles: 0,
        readAtUnix: 900,
        noLongerListed: false,
        state: "open",
        reviewers: [],
        awaitedReviewers: [],
        awaitedTeams: 0,
        omittedComments: 0,
        omittedThreads: 0,
        providerViewed: [],
        ...overrides,
    }
}

function thread(overrides: Partial<ReviewThread> = {}): ReviewThread {
    return {
        id: "t1",
        path: "src/api.ts",
        side: "new",
        line: 12,
        startSide: null,
        startLine: null,
        originalLine: null,
        originalStartLine: null,
        resolved: false,
        outdated: false,
        replyable: true,
        comments: [],
        ...overrides,
    }
}

function placedInline(
    id: string,
    path: string,
    side: "old" | "new",
    line: number,
): PlacedInlineItem {
    return { kind: "placedInline", id, body: `Body of ${id}`, path, side, line }
}

function unplacedInline(
    id: string,
    path: string,
    side: "old" | "new",
    line: number,
): UnplacedInlineItem {
    return {
        kind: "unplacedInline",
        id,
        body: `Body of ${id}`,
        path,
        side,
        line,
        basis: { head: "oldhead", base: "oldbase" },
    }
}

function file(newPath: string | null, oldPath: string | null = newPath): DiffFile {
    return {
        oldPath,
        newPath,
        oldMode: null,
        newMode: null,
        status: { kind: "modified" },
        additions: 1,
        deletions: 1,
        content: { kind: "withheld" },
    }
}

/// A read state as the view holds it once it has asked under `asked`.
function readAfterAsking(asked: PullRequestSummary): ViewRead {
    return askedRead(NO_READ, asked)
}

// ---- Freshness ---------------------------------------------------------

describe("readAge", () => {
    const READ = 1_000_000
    test("under a minute, and a read stamped ahead of the clock, read as just now", () => {
        expect(readAge(READ, READ)).toBe("read just now")
        expect(readAge(READ, READ + 59)).toBe("read just now")
        expect(readAge(READ, READ - 30)).toBe("read just now")
    })
    test("whole minutes, then whole hours, then whole days, each rounded down", () => {
        expect(readAge(READ, READ + 60)).toBe("read 1 min ago")
        expect(readAge(READ, READ + 4 * 60 + 59)).toBe("read 4 min ago")
        expect(readAge(READ, READ + 59 * 60 + 59)).toBe("read 59 min ago")
        expect(readAge(READ, READ + 3600)).toBe("read 1 h ago")
        expect(readAge(READ, READ + 3 * 3600 + 3599)).toBe("read 3 h ago")
        expect(readAge(READ, READ + 24 * 3600 - 1)).toBe("read 23 h ago")
        expect(readAge(READ, READ + 24 * 3600)).toBe("read 1 d ago")
        expect(readAge(READ, READ + 2 * 86400 + 86399)).toBe("read 2 d ago")
    })
    // *The status says how old it is*: a minute later, without a new read.
    test("a minute on, the same read is a minute older", () => {
        expect(readAge(READ, READ + 4 * 60)).toBe("read 4 min ago")
        expect(readAge(READ, READ + 5 * 60)).toBe("read 5 min ago")
    })
})

describe("scrollerEdges", () => {
    test("a line at rest with more past its end fades at the end alone", () => {
        expect(scrollerEdges(0, 1370, 390)).toEqual({ start: false, end: true })
    })
    test("scrolled part way it fades at both ends, and at its end at the start alone", () => {
        expect(scrollerEdges(400, 1370, 390)).toEqual({ start: true, end: true })
        expect(scrollerEdges(980, 1370, 390)).toEqual({ start: true, end: false })
        expect(scrollerEdges(979.5, 1370, 390)).toEqual({ start: true, end: false })
    })
    test("a line that fits, or has no box, fades at neither end", () => {
        expect(scrollerEdges(0, 390, 390)).toEqual({ start: false, end: false })
        expect(scrollerEdges(0, 0, 0)).toEqual({ start: false, end: false })
        expect(scrollerEdges(0.5, 391, 390)).toEqual({ start: false, end: false })
    })
})

describe("shownCounterpart", () => {
    const copies = [
        { label: "Previous unreviewed", shown: false, at: "toolbar" },
        { label: "Next unreviewed", shown: false, at: "toolbar" },
        { label: "Previous unreviewed", shown: true, at: "bar" },
        { label: "Next unreviewed", shown: true, at: "bar" },
        { label: "Viewed: a.ts", shown: true, at: "bar" },
    ]
    const find = (label: string | null) =>
        shownCounterpart(label, copies, (copy) => copy.label, (copy) => copy.shown)?.at ?? null
    test("the shown copy of the same control", () => {
        expect(find("Next unreviewed")).toBe("bar")
        expect(find("Viewed: a.ts")).toBe("bar")
    })
    test("nothing for an unnamed control or one with no shown copy", () => {
        expect(find(null)).toBeNull()
        expect(find("")).toBeNull()
        expect(find("Keys")).toBeNull()
    })
})

describe("whether an announcement calls for a read", () => {
    test("a checks change calls for a read, and a title-only change does not", () => {
        const read = readAfterAsking(row())
        expect(announcementCallsForRead(read, row({ checks: "failing" }), 2_000)).toBe(true)
        expect(announcementCallsForRead(read, row({ title: "Add rate limits, take two" }), 2_000)).toBe(
            false,
        )
    })

    test("an updated time or an unresolved-conversation count that changed calls for a read", () => {
        const read = readAfterAsking(row())
        expect(announcementCallsForRead(read, row({ updatedAtUnix: 1_001 }), 2_000)).toBe(true)
        expect(announcementCallsForRead(read, row({ unresolvedThreads: 2 }), 2_000)).toBe(true)
    })

    test("an unchanged row calls for nothing, whatever else the row says", () => {
        const read = readAfterAsking(row())
        expect(announcementCallsForRead(read, row(), 2_000)).toBe(false)
        expect(
            announcementCallsForRead(read, row({ draft: true, conflicting: true, openTasks: 3 }), 2_000),
        ).toBe(false)
    })

    // `pull-request-viewer`: *A deferred view reads at the first announcement
    // after its time*.
    test("after a deferral whose time has passed, an unchanged announcement reads, once", () => {
        const deferred = answeredRead(readAfterAsking(row()), {
            kind: "deferred",
            untilUnix: 1_600,
            detail: null,
        })
        // Before the time has passed, an unchanged announcement asks nothing,
        // and neither does a changed one: the view sends nothing meanwhile.
        expect(announcementCallsForRead(deferred, row(), 1_599)).toBe(false)
        expect(announcementCallsForRead(deferred, row({ checks: "failing" }), 1_599)).toBe(false)
        // At the time and after it, the first announcement reads.
        expect(announcementCallsForRead(deferred, row(), 1_600)).toBe(true)
        expect(announcementCallsForRead(deferred, row(), 1_700)).toBe(true)
        // Once that read is sent, a further unchanged announcement does not.
        const asked = askedRead(deferred, row())
        expect(asked.deferredUntilUnix).toBeNull()
        expect(announcementCallsForRead(asked, row(), 1_701)).toBe(false)
    })

    test("a view that has not asked under any row reads at the first announcement", () => {
        expect(announcementCallsForRead(NO_READ, row(), 2_000)).toBe(true)
        expect(announcementCallsForRead(askedRead(NO_READ, null), row(), 2_000)).toBe(true)
    })
})

describe("reviewNewlySubmitted", () => {
    function state(operation: { id: string; phase: "running" | "paused" | "submitted" } | null) {
        const shown: ReviewActionState = {
            reference: { provider: "github", owner: "acme", repo: "api", number: 7 },
            draft: null,
            capabilities: [],
            blockedReason: null,
            operation:
                operation === null
                    ? null
                    : { ...operation, ledger: [], partial: null, receipt: null },
            staleBasis: false,
        }
        return shown
    }

    test("an operation reaching submitted while the view holds a state is a submission", () => {
        expect(reviewNewlySubmitted(state(null), state({ id: "a", phase: "submitted" }))).toBe(true)
        expect(
            reviewNewlySubmitted(
                state({ id: "a", phase: "running" }),
                state({ id: "a", phase: "submitted" }),
            ),
        ).toBe(true)
        expect(
            reviewNewlySubmitted(
                state({ id: "a", phase: "submitted" }),
                state({ id: "b", phase: "submitted" }),
            ),
        ).toBe(true)
    })

    test("the first state read, a repeat, and any other phase are not", () => {
        expect(reviewNewlySubmitted(null, state({ id: "a", phase: "submitted" }))).toBe(false)
        expect(
            reviewNewlySubmitted(
                state({ id: "a", phase: "submitted" }),
                state({ id: "a", phase: "submitted" }),
            ),
        ).toBe(false)
        expect(
            reviewNewlySubmitted(state(null), state({ id: "a", phase: "paused" })),
        ).toBe(false)
        expect(reviewNewlySubmitted(state({ id: "a", phase: "running" }), state(null))).toBe(false)
        expect(reviewNewlySubmitted(state(null), null)).toBe(false)
    })
})

describe("readFor", () => {
    test("opening, a refused withheld file and a manual refresh each ask, and only the refresh is manual", () => {
        const read = readAfterAsking(row())
        expect(readFor(read, { kind: "open" })).toEqual({ manual: false })
        expect(readFor(read, { kind: "fileRefused" })).toEqual({ manual: false })
        expect(readFor(read, { kind: "manual" })).toEqual({ manual: true })
        expect(readFor(read, { kind: "submitted" })).toEqual({ manual: false })
    })

    test("an announcement asks by the freshness rule", () => {
        const read = readAfterAsking(row())
        expect(readFor(read, { kind: "announcement", row: row(), nowUnix: 2_000 })).toBeNull()
        expect(
            readFor(read, { kind: "announcement", row: row({ checks: "failing" }), nowUnix: 2_000 }),
        ).toEqual({ manual: false })
    })
})

// ---- Answers -----------------------------------------------------------

describe("what an answer leaves on screen", () => {
    const shown = detail()
    const showing: ViewRead = { ...readAfterAsking(row()), detail: shown }

    test("a detail replaces what was shown and clears the notice", () => {
        const fresh = detail({ headCommit: "head2" })
        const read = answeredRead(
            { ...showing, notice: { kind: "transient" } },
            { kind: "detail", detail: fresh },
        )
        expect(read.detail).toBe(fresh)
        expect(read.notice).toBeNull()
    })

    test("a deferral shows the detail it carries, else keeps the one shown, and names its time", () => {
        const cached = detail({ headCommit: "cached" })
        expect(
            answeredRead(showing, { kind: "deferred", untilUnix: 1_600, detail: cached }),
        ).toMatchObject({
            detail: cached,
            notice: { kind: "deferred", untilUnix: 1_600 },
            deferredUntilUnix: 1_600,
        })
        expect(answeredRead(showing, { kind: "deferred", untilUnix: 1_600, detail: null }).detail).toBe(
            shown,
        )
    })

    // So a re-read keeps the withheld files the reader loaded in the diff view,
    // which drops them with the array they were loaded for.
    test("a detail read at the same commits keeps the files on screen, and one after a push brings its own", () => {
        const again = detail({ files: [file("src/api.ts")], conversation: [] })
        const kept = answeredRead(showing, { kind: "detail", detail: again })
        expect(kept.detail?.files).toBe(shown.files)
        expect(kept.detail?.conversation).toBe(again.conversation)
        const deferredAgain = answeredRead(showing, {
            kind: "deferred",
            untilUnix: 1_600,
            detail: again,
        })
        expect(deferredAgain.detail?.files).toBe(shown.files)

        const pushed = detail({ headCommit: "head2", files: [file("src/api.ts")] })
        expect(answeredRead(showing, { kind: "detail", detail: pushed }).detail?.files).toBe(
            pushed.files,
        )
        const retargeted = detail({ baseCommit: "base2", files: [file("src/api.ts")] })
        expect(answeredRead(showing, { kind: "detail", detail: retargeted }).detail?.files).toBe(
            retargeted.files,
        )
    })

    test("a cache-only call with nothing cached paints nothing and changes nothing", () => {
        expect(answeredRead(NO_READ, { kind: "notCached" })).toBe(NO_READ)
        expect(answeredRead(showing, { kind: "notCached" })).toBe(showing)
    })

    test("a transient failure keeps the detail shown", () => {
        const read = answeredRead(showing, { kind: "transient" })
        expect(read.detail).toBe(shown)
        expect(read.notice).toEqual({ kind: "transient" })
    })

    test("not listed, refused, unauthenticated and unavailable leave only their notice", () => {
        for (const kind of ["notListed", "refused", "unauthenticated", "unavailable"] as const) {
            const read = answeredRead(showing, { kind })
            expect(read.detail).toBeNull()
            expect(read.notice).toEqual({ kind })
        }
    })

    test("asking keeps what is shown until the answer lands", () => {
        const deferred = answeredRead(showing, { kind: "deferred", untilUnix: 1_600, detail: null })
        const asked = askedRead(deferred, row({ checks: "failing" }))
        expect(asked.detail).toBe(shown)
        expect(asked.notice).toEqual({ kind: "deferred", untilUnix: 1_600 })
        expect(asked.askedWith?.checks).toBe("failing")
    })
})

// ---- Notices -----------------------------------------------------------

describe("the deferral's wording", () => {
    const clock = (unix: number) => `T${unix}`

    test("before its time it names when a read becomes possible", () => {
        expect(deferralText("github", 1_600, 1_000, false, clock)).toBe(
            "Reading from GitHub is paused until T1600, to stay within its rate limits. Refresh after then to read this pull request.",
        )
    })

    test("once its time has passed it says a refresh reads", () => {
        expect(deferralText("bitbucket", 1_600, 1_600, false, clock)).toBe(
            "Reading from BitBucket was paused until T1600. Refresh to read this pull request now.",
        )
    })

    test("it says when the last read stays on screen", () => {
        expect(deferralText("github", 1_600, 1_000, true, clock)).toStartWith(
            "Showing the last read. Reading from GitHub is paused until T1600",
        )
    })

    test("the notice carries the same words", () => {
        expect(
            noticeWords(
                "github",
                { kind: "deferred", untilUnix: 1_600 },
                { kept: false, nowUnix: 1_000, clock },
            ),
        ).toEqual({
            title: "Reading paused",
            text: deferralText("github", 1_600, 1_000, false, clock),
            settings: false,
        })
    })
})

describe("resolutionNotice", () => {
    // `view-routing`: *Pull-Request Addresses*.
    test("provider off, and an unauthenticated or unavailable list, are notices of the address", () => {
        expect(resolutionNotice({ status: "providerOff" })).toEqual({ kind: "providerOff" })
        expect(resolutionNotice({ status: "unavailable", reason: "unauthenticated" })).toEqual({
            kind: "listUnauthenticated",
        })
        expect(resolutionNotice({ status: "unavailable", reason: "unavailable" })).toEqual({
            kind: "listUnavailable",
        })
    })

    test("pending, listed and not listed are not: the view or Loading… shows instead", () => {
        expect(resolutionNotice({ status: "pending" })).toBeNull()
        expect(resolutionNotice({ status: "notListed" })).toBeNull()
        expect(
            resolutionNotice({
                status: "listed",
                row: row(),
                address: { kind: "pullRequest", provider: "github", owner: "acme", repo: "api", number: 42 },
            }),
        ).toBeNull()
    })
})

describe("noticeOffersRefresh", () => {
    test("a notice a later read may lift offers a refresh; not listed and refused do not", () => {
        expect(noticeOffersRefresh({ kind: "transient" })).toBe(true)
        expect(noticeOffersRefresh({ kind: "deferred", untilUnix: 1_600 })).toBe(true)
        expect(noticeOffersRefresh({ kind: "unauthenticated" })).toBe(true)
        expect(noticeOffersRefresh({ kind: "unavailable" })).toBe(true)
        expect(noticeOffersRefresh({ kind: "notListed" })).toBe(false)
        expect(noticeOffersRefresh({ kind: "refused" })).toBe(false)
    })
})

describe("noticeWords", () => {
    const context = { kept: false, nowUnix: 1_000 }

    test("only the notices a credential or a switch can fix point to Settings › Integrations", () => {
        const pointing: PullRequestNotice["kind"][] = [
            "providerOff",
            "refused",
            "listUnauthenticated",
            "unauthenticated",
        ]
        const notices: PullRequestNotice[] = [
            { kind: "providerOff" },
            { kind: "refused" },
            { kind: "listUnauthenticated" },
            { kind: "unauthenticated" },
            { kind: "listUnavailable" },
            { kind: "unavailable" },
            { kind: "notListed" },
            { kind: "transient" },
            { kind: "deferred", untilUnix: 2_000 },
        ]
        for (const provider of ["github", "bitbucket"] as const) {
            for (const notice of notices) {
                const words = noticeWords(provider, notice, context)
                expect(words.settings).toBe(pointing.includes(notice.kind))
                // The window shows the same words with no link, so the text
                // itself names where to go.
                if (words.settings) { expect(words.text).toContain("Settings › Integrations") }
            }
        }
    })

    test("the provider-off notice names its provider", () => {
        expect(noticeWords("bitbucket", { kind: "providerOff" }, context).title).toBe(
            "BitBucket is switched off",
        )
        expect(noticeWords("github", { kind: "providerOff" }, context).title).toBe(
            "GitHub is switched off",
        )
    })

    test("not listed says what each provider's list holds", () => {
        expect(noticeWords("github", { kind: "notListed" }, context).text).toContain(
            "you authored or were asked to review",
        )
        expect(noticeWords("bitbucket", { kind: "notListed" }, context).text).toContain(
            "you authored or were asked to review, and",
        )
    })

    test("a transient failure says whether the last read stays", () => {
        expect(noticeWords("github", { kind: "transient" }, { ...context, kept: true }).text).toContain(
            "this is the last read",
        )
        expect(noticeWords("github", { kind: "transient" }, context).text).not.toContain("last read")
    })
})

// ---- The header ----------------------------------------------------------

describe("the header's row, provider page and pop-out address", () => {
    const listed = row()
    const cached = detail()

    test("the live row while listed, else the row the cached detail was read through", () => {
        expect(shownRow(listed, cached)).toBe(listed)
        expect(shownRow(null, cached)).toBe(cached.row)
        expect(shownRow(null, null)).toBeNull()
    })

    test("the provider's page opens through the snapshot while listed, and through the link opener after", () => {
        expect(providerPage(listed, cached)).toEqual({ url: listed.url, through: "snapshot" })
        expect(providerPage(null, cached)).toEqual({ url: cached.row.url, through: "link" })
        expect(providerPage(null, null)).toBeNull()
    })

    test("the pop-out control encodes the matched row's spelling, else the cached detail's", () => {
        expect(popOutAddress("github", row({ repoFullName: "Acme/API" }), null)).toEqual({
            kind: "pullRequest",
            provider: "github",
            owner: "Acme",
            repo: "API",
            number: 42,
        })
        expect(popOutAddress("github", null, cached)).toEqual({
            kind: "pullRequest",
            ...cached.reference,
        })
        expect(popOutAddress("github", null, null)).toBeNull()
    })

    test("the key ignores ASCII case, so a respelt address keeps its view", () => {
        expect(referenceKey({ provider: "github", owner: "Acme", repo: "API", number: 42 })).toBe(
            referenceKey({ provider: "github", owner: "acme", repo: "api", number: 42 }),
        )
        expect(referenceKey({ provider: "github", owner: "acme", repo: "api", number: 42 })).not.toBe(
            referenceKey({ provider: "bitbucket", owner: "acme", repo: "api", number: 42 }),
        )
        expect(referenceKey({ provider: "github", owner: "acme", repo: "api", number: 42 })).not.toBe(
            referenceKey({ provider: "github", owner: "acme", repo: "api", number: 43 }),
        )
    })
})

describe("progressWords", () => {
    function progress(overrides: Partial<ReviewProgress>): ReviewProgress {
        return {
            files: [],
            viewed: 0,
            changedSinceViewed: 0,
            skipped: 0,
            total: 0,
            lastMarkedHead: null,
            headCommit: "head",
            baseCommit: "base",
            groups: [],
            ...overrides,
        }
    }
    /// The words for a detail listing as many files as the progress counts.
    function words(overrides: Partial<ReviewProgress>) {
        const read = progress(overrides)
        return progressWords(fileCounts(listing(read.total), read))
    }

    // `pr-review-workspace`: *Files Offers What Changed Since Viewed*.
    test("the changed-since-viewed notice counts the files and names its control", () => {
        const notice = (overrides: Partial<ReviewProgress>) => {
            const read = progress({ total: 10, ...overrides })
            return changedSinceViewedWords(fileCounts(listing(read.total), read))
        }
        expect(notice({ changedSinceViewed: 3 }))
            .toEqual({ text: "3 files changed since you viewed them", show: "Show them" })
        expect(notice({ changedSinceViewed: 1 }))
            .toEqual({ text: "1 file changed since you viewed it", show: "Show it" })
        expect(notice({ changedSinceViewed: 0 })).toBeNull()
        // Progress for other commits, or none, offers nothing.
        expect(notice({ changedSinceViewed: 3, headCommit: "old" })).toBeNull()
        expect(changedSinceViewedWords(fileCounts(listing(10), null))).toBeNull()
        expect(changedSinceViewedWords(null)).toBeNull()
    })

    // `pull-request-viewer`: *The header counts progress*.
    test("ten files with four viewed and one changed", () => {
        expect(
            words({
                viewed: 4,
                changedSinceViewed: 1,
                total: 10,
                lastMarkedHead: "abc1234def567890",
            }),
        ).toEqual({
            viewed: "4 of 10 files viewed",
            skipped: null,
            changed: "1 changed since viewed",
            since: "since you last marked, at abc1234",
        })
    })

    test("nothing changed since viewed says only the viewed count", () => {
        expect(words({ viewed: 1, total: 1, lastMarkedHead: "abc1234" })).toEqual({
            viewed: "1 of 1 file viewed",
            skipped: null,
            changed: null,
            since: null,
        })
    })

    // *Skipped files are counted apart*: m is the total less the skipped,
    // which are never counted viewed.
    test("ten files with three skipped and four viewed read 4 of 7 and 3 skipped", () => {
        expect(words({ viewed: 4, skipped: 3, total: 10 })).toEqual({
            viewed: "4 of 7 files viewed",
            skipped: "3 skipped",
            changed: null,
            since: null,
        })
        const changed = words({ viewed: 4, skipped: 1, changedSinceViewed: 2, total: 10 })
        expect(changed?.viewed).toBe("4 of 9 files viewed")
        expect(changed?.skipped).toBe("1 skipped")
        expect(changed?.changed).toBe("2 changed since viewed")
    })

    // *Reviewing a skipped file*: the files counted grow by one and the
    // skipped fall by one.
    test("including a skipped file counts it and skips one fewer", () => {
        expect(words({ viewed: 4, skipped: 2, total: 10 })?.viewed).toBe("4 of 8 files viewed")
        expect(words({ viewed: 4, skipped: 2, total: 10 })?.skipped).toBe("2 skipped")
        // One file left to count, and every file skipped.
        expect(words({ skipped: 1, total: 2 })?.viewed).toBe("0 of 1 file viewed")
        expect(words({ skipped: 3, total: 3 })).toEqual({
            viewed: "No files to view",
            skipped: "3 skipped",
            changed: null,
            since: null,
        })
    })

    test("no progress, progress for another detail, or no files, says nothing", () => {
        expect(progressWords(null)).toBeNull()
        expect(progressWords(fileCounts(listing(2), null))).toBeNull()
        expect(progressWords(fileCounts(listing(2), progress({ total: 2, headCommit: "old" })))).toBeNull()
        expect(words({})).toBeNull()
    })
})

/// A detail's file counts as `fileCounts` reads them: `listed` files, of
/// commits `head` and `base`.
function listing(listed: number, unlistedFiles = 0) {
    return {
        files: Array.from({ length: listed }, (_, index) => ({ newPath: `f${index}` }) as DiffFile),
        unlistedFiles,
        headCommit: "head",
        baseCommit: "base",
    }
}

describe("one count model", () => {
    const read = (overrides: Partial<ReviewProgress>): ReviewProgress => ({
        files: [], viewed: 0, changedSinceViewed: 0, skipped: 0, total: 7,
        lastMarkedHead: null, headCommit: "head", baseCommit: "base", groups: [],
        ...overrides,
    })

    // `pr-review-workspace`: *Every count agrees*.
    test("every count agrees: seven listed, two skipped, one viewed, 37 not listed", () => {
        const detail = listing(7, 37)
        const progress = read({ viewed: 1, skipped: 2 })
        const counts = fileCounts(detail, progress)
        expect(counts).toEqual({
            listed: 7, unlisted: 37, total: 44,
            review: { toView: 5, viewed: 1, skipped: 2, left: 4, changedSinceViewed: 0, lastMarkedHead: null },
        })
        const tab = fileTabStatus(detail, progress)!
        expect(tab.review).toEqual({ completed: 1, total: 5, complete: false })
        expect(tab.label).toContain("44 changed files")
        expect(tab.label).toContain("37 files not listed")
        const header = progressWords(counts)!
        expect([header.viewed, header.skipped].join(" · ")).toBe("1 of 5 files viewed · 2 skipped")
        expect(filesLeftWords(counts)).toEqual({ text: "4 left", label: "4 files left to view" })
        expect(sheetProgressText(counts)).toBe("1 of 5 files viewed · 4 left · 2 skipped")
    })

    // *Unknown progress shows the total*.
    test("unknown progress keeps the total and words no count to view", () => {
        for (const progress of [
            null,
            read({ headCommit: "old" }),
            read({ baseCommit: "old" }),
            read({ total: 6 }),
        ]) {
            const counts = fileCounts(listing(7, 37), progress)
            expect(counts).toEqual({ listed: 7, unlisted: 37, total: 44, review: null })
            expect(filesLeftWords(counts)).toBeNull()
            expect(sheetProgressText(counts)).toBe("Review progress unavailable.")
            expect(fileTabStatus(listing(7, 37), progress)).toMatchObject({ count: 44, review: null })
        }
        expect(filesLeftWords(null)).toBeNull()
        expect(sheetProgressText(null)).toBe("Review progress unavailable.")
    })

    test("files left say one in the singular, and none once every file is viewed", () => {
        expect(filesLeftWords(fileCounts(listing(7), read({ viewed: 4, skipped: 2 }))))
            .toEqual({ text: "1 left", label: "1 file left to view" })
        const done = fileCounts(listing(7), read({ viewed: 5, skipped: 2 }))
        expect(filesLeftWords(done)).toEqual({ text: "All viewed", label: "All files viewed" })
        expect(sheetProgressText(done)).toBe("5 of 5 files viewed · 0 left · 2 skipped")
        // Files not listed were never seen: every listed one viewed is not all.
        const listedDone = fileCounts(listing(7, 37), read({ viewed: 5, skipped: 2 }))
        expect(filesLeftWords(listedDone)).toEqual({ text: "0 left", label: "All listed files viewed" })
    })

    test("a review with nothing to view says no count of files left", () => {
        const skipped = fileCounts(listing(3), read({ total: 3, skipped: 3 }))
        expect(skipped.review?.toView).toBe(0)
        expect(filesLeftWords(skipped)).toBeNull()
        // Every count site words it alike: the header, the sheet and the tab.
        const header = progressWords(skipped)!
        expect([header.viewed, header.skipped].join(" · ")).toBe("No files to view · 3 skipped")
        expect(sheetProgressText(skipped)).toBe("No files to view · 3 skipped")
        expect(fileTabStatus(listing(3), read({ total: 3, skipped: 3 }))?.label)
            .toContain("No files to view; 3 skipped")
        const empty = fileCounts(listing(0), read({ total: 0 }))
        expect(filesLeftWords(empty)).toBeNull()
        expect(sheetProgressText(empty)).toBe("This pull request changes no files.")
        // No progress read yet changes nothing about there being no files.
        expect(sheetProgressText(fileCounts(listing(0), null))).toBe("This pull request changes no files.")
        // Every changed file unlisted is not "no files".
        expect(sheetProgressText(fileCounts(listing(0, 4), read({ total: 0 }))))
            .toBe("Review progress unavailable.")
        // Nothing skipped: the sheet leaves the skipped count out.
        expect(sheetProgressText(fileCounts(listing(2), read({ total: 2, viewed: 1 }))))
            .toBe("1 of 2 files viewed · 1 left")
    })
})

describe("unresolvedThreadStep", () => {
    const order = [
        { id: "a", resolved: false },
        { id: "b", resolved: true },
        { id: "c", resolved: false },
        { id: "d", resolved: false },
    ]

    test("n goes forward and p back, skipping resolved threads and wrapping once", () => {
        expect(unresolvedThreadStep(order, null)).toBe("a")
        expect(unresolvedThreadStep(order, "a")).toBe("c")
        expect(unresolvedThreadStep(order, "d")).toBe("a")
        expect(unresolvedThreadStep(order, "c", -1)).toBe("a")
        expect(unresolvedThreadStep(order, "a", -1)).toBe("d")
        // From none, p starts at the last.
        expect(unresolvedThreadStep(order, null, -1)).toBe("d")
        // From a thread no longer listed, as from none.
        expect(unresolvedThreadStep(order, "gone", -1)).toBe("d")
        expect(unresolvedThreadStep(order, "gone")).toBe("a")
        // From a resolved thread, the neighbours either way.
        expect(unresolvedThreadStep(order, "b")).toBe("c")
        expect(unresolvedThreadStep(order, "b", -1)).toBe("a")
    })

    // *Going back a thread*.
    test("two unresolved threads: p from the second goes to the first, then wraps to the second", () => {
        const two = [{ id: "first", resolved: false }, { id: "second", resolved: false }]
        expect(unresolvedThreadStep(two, "second", -1)).toBe("first")
        expect(unresolvedThreadStep(two, "first", -1)).toBe("second")
    })

    test("no other unresolved thread goes nowhere", () => {
        expect(unresolvedThreadStep([], null)).toBeNull()
        expect(unresolvedThreadStep([{ id: "a", resolved: false }], "a", -1)).toBeNull()
        expect(unresolvedThreadStep([{ id: "a", resolved: true }], null)).toBeNull()
    })
})

// ---- Linked change -----------------------------------------------------

const PROPOSAL_ONLY: ArtifactStatus = { proposal: true, design: false, tasks: false, specs: [] }
const NOTHING: ArtifactStatus = { proposal: false, design: false, tasks: false, specs: [] }
const REPO = "/code/api/.git"
const WT = "/code/api-wt"
const URL_42 = "https://github.com/acme/api/pull/42"

function instance(modifiedAt: number, artifacts: ArtifactStatus = PROPOSAL_ONLY): ChangeInstance {
    return {
        worktreePath: WT,
        branch: "rate-limits",
        isMainWorktree: false,
        isDefaultBranch: false,
        isArchivedHere: false,
        change: { artifacts, completedTasks: 0, totalTasks: 0 } as unknown as ChangeData,
        modifiedAt,
        divergence: null,
        specCommitState: "committed",
    } as unknown as ChangeInstance
}

function repoView(logicals: { name: string; instances: ChangeInstance[] }[]): WorkspaceView {
    return {
        kind: "repo",
        repoId: REPO,
        mainWorktree: "/code/api",
        name: "api",
        defaultBranch: "main",
        active: logicals,
        displayName: null,
        color: null,
        dirty: false,
        dirtyWorktrees: [],
        hasUncommittedSpecs: false,
        worktrees: ["/code/api", WT],
    } as unknown as WorkspaceView
}

const LINKS: PullRequestLinks = {
    worktrees: [],
    pullRequests: [{ url: URL_42, worktrees: [{ repoId: REPO, worktreePath: WT, branch: "rate-limits" }] }],
    repositories: [{ url: URL_42, repoIds: [REPO] }],
}

describe("linkedChange", () => {
    // `pull-request-viewer`: *The center pane leads to the linked change*.
    test("names a worktree's single change", () => {
        const views = [repoView([{ name: "add-rate-limits", instances: [instance(100)] }])]
        expect(linkedChange(views, LINKS, URL_42)).toEqual({
            kind: "change",
            name: "add-rate-limits",
            repoId: REPO,
            worktreePath: WT,
        })
    })

    // *Several changes name the most recently modified*.
    test("names the more recently modified of two changes", () => {
        const views = [
            repoView([
                { name: "add-rate-limits", instances: [instance(100)] },
                { name: "fix-cache", instances: [instance(200)] },
            ]),
        ]
        expect(linkedChange(views, LINKS, URL_42)).toMatchObject({ kind: "change", name: "fix-cache" })
    })

    // *A worktree without a change shows its branch*.
    test("names the branch alone for a worktree with no change to open", () => {
        expect(linkedChange([repoView([])], LINKS, URL_42)).toEqual({
            kind: "branch",
            name: "rate-limits",
        })
        const nothingToOpen = [repoView([{ name: "empty", instances: [instance(100, NOTHING)] }])]
        expect(linkedChange(nothingToOpen, LINKS, URL_42)).toEqual({
            kind: "branch",
            name: "rate-limits",
        })
    })

    test("names nothing for an unlinked pull request", () => {
        const views = [repoView([{ name: "add-rate-limits", instances: [instance(100)] }])]
        expect(linkedChange(views, LINKS, "https://github.com/acme/api/pull/43")).toBeNull()
        expect(linkedChange(views, null, URL_42)).toBeNull()
        expect(linkedChange(views, LINKS, "")).toBeNull()
    })
})

// ---- Conversation and checks ---------------------------------------------

describe("checkLink", () => {
    // `pull-request-viewer`: *A check link with another scheme opens nothing*.
    test("a file:, data: or custom-scheme URL earns no link, while an https one does", () => {
        expect(checkLink("file:///etc/passwd")).toBeNull()
        expect(checkLink("data:text/html,<p>hi</p>")).toBeNull()
        expect(checkLink("vscode://ci/run/7")).toBeNull()
        expect(checkLink("javascript:alert(1)")).toBeNull()
        expect(checkLink("https://ci.example/run/7")).toBe("https://ci.example/run/7")
        expect(checkLink("http://ci.example/run/7")).toBe("http://ci.example/run/7")
    })

    test("a relative, hostless, empty or missing URL earns no link", () => {
        expect(checkLink("/runs/7")).toBeNull()
        expect(checkLink("https://")).toBeNull()
        expect(checkLink("")).toBeNull()
        expect(checkLink(null)).toBeNull()
    })
})

describe("the conversation's and the checks' words", () => {
    test("a check's state", () => {
        expect(checkStateLabel("failing")).toBe("Failed")
        expect(checkStateLabel("passing")).toBe("Passed")
        expect(checkStateLabel("unknown")).toBe("Unknown")
    })

    // *A bare approval names its reviewer*: a review without a body is a
    // one-line event, one with a body a comment.
    test("a review without a body is a one-line event", () => {
        const entry = (review: ConversationEntry["review"], body: string): ConversationEntry => ({
            review,
            comment: {
                id: "r", author: "ada", body, postedAtUnix: 0, url: null,
                minimizedReason: null, deleted: false, viewerCanEdit: false, viewerCanDelete: false,
            },
            resolved: null,
        })
        expect(isReviewEvent(entry("approved", ""))).toBe(true)
        expect(isReviewEvent(entry("commented", "  \n"))).toBe(true)
        expect(isReviewEvent(entry("approved", "Ship it"))).toBe(false)
        expect(isReviewEvent(entry(null, ""))).toBe(false)
        expect(reviewEventWords("approved")).toBe("approved these changes")
        expect(reviewEventWords("changesRequested")).toBe("requested changes")
        expect(reviewEventWords("commented")).toBe("reviewed")
        expect(reviewEventWords("dismissed")).toBe("reviewed (dismissed)")
    })

    // *Awaited reviewers are named*: teams are counted after the people.
    test("awaited teams are counted after any awaited people", () => {
        expect(awaitedTeamsText(0, 2)).toBeNull()
        expect(awaitedTeamsText(1, 1)).toBe("and 1 team")
        expect(awaitedTeamsText(2, 1)).toBe("and 2 teams")
        expect(awaitedTeamsText(1, 0)).toBe("1 team")
    })

    test("a review summary's state", () => {
        expect(reviewStateLabel("approved")).toBe("Approved")
        expect(reviewStateLabel("changesRequested")).toBe("Changes requested")
    })

    // *A minimised comment stays collapsed*.
    test("a minimised comment shows its reason in place of its body", () => {
        expect(minimisedText("outdated")).toBe("This comment was marked as outdated.")
        expect(minimisedText("")).toBe("This comment was hidden.")
    })
})

// ---- Threads -----------------------------------------------------------

// `pull-request-viewer`: *Pull-Request State and Reviewers*.
describe("stateChipText", () => {
    test("a merged or closed pull request is named so, an open one not at all", () => {
        expect(stateChipText("github", "merged")).toBe("Merged")
        expect(stateChipText("bitbucket", "merged")).toBe("Merged")
        expect(stateChipText("github", "closed")).toBe("Closed")
        expect(stateChipText("bitbucket", "closed")).toBe("Declined")
        expect(stateChipText("github", "open")).toBeNull()
        expect(stateChipText("bitbucket", "open")).toBeNull()
    })
})

// `pull-request-viewer`: *Detail Lists Keep the Newest Entries*.
describe("omittedText", () => {
    test("says how many are not shown, and nothing when none are left out", () => {
        expect(omittedText(40, "comment")).toBe("40 comments are not shown.")
        expect(omittedText(1, "comment")).toBe("1 comment is not shown.")
        expect(omittedText(3, "thread")).toBe("3 threads are not shown.")
        expect(omittedText(1, "thread")).toBe("1 thread is not shown.")
        expect(omittedText(0, "comment")).toBeNull()
        expect(omittedText(-1, "thread")).toBeNull()
    })
})

// `pull-request-actions`: the Finish review sheet's heading and Start over's
// question count a draft's items in one wording.
describe("pendingItemsText", () => {
    test("is singular for one item and plural for every other count", () => {
        expect(pendingItemsText(1)).toBe("1 pending comment or reply")
        expect(pendingItemsText(0)).toBe("0 pending comments and replies")
        expect(pendingItemsText(2)).toBe("2 pending comments and replies")
        expect(pendingItemsText(21)).toBe("21 pending comments and replies")
    })
})

describe("threadPlace", () => {
    // `pull-request-viewer`: *A thread names its file, side and line*.
    test("a LEFT-side line 12 is old line 12", () => {
        expect(threadPlace(thread({ side: "old", line: 12 }))).toBe("old line 12")
    })

    // *A BitBucket inline comment takes its side from its anchor*.
    test("an inline.to 7 is new line 7", () => {
        expect(threadPlace(thread({ path: "README.md", side: "new", line: 7 }))).toBe("new line 7")
    })

    test("a range on one side, and a range across sides", () => {
        expect(threadPlace(thread({ startLine: 10, line: 12 }))).toBe("new lines 10–12")
        expect(threadPlace(thread({ startSide: "old", startLine: 10, line: 12 }))).toBe(
            "old line 10 to new line 12",
        )
        expect(threadPlace(thread({ startSide: "new", startLine: 12, line: 12 }))).toBe("new line 12")
    })

    test("an outdated thread names the line it was written on", () => {
        expect(threadPlace(thread({ outdated: true, line: null, originalLine: 30 }))).toBe(
            "originally new line 30",
        )
        expect(
            threadPlace(
                thread({ outdated: true, line: null, originalLine: 30, originalStartLine: 28 }),
            ),
        ).toBe("originally new lines 28–30")
    })

    test("a thread with no line is on the whole file", () => {
        expect(threadPlace(thread({ line: null }))).toBe("the whole file")
        expect(threadPlace(thread({ outdated: true, line: null, originalLine: null }))).toBe(
            "the whole file",
        )
    })
})

describe("splitThreads", () => {
    // *A thread on an unlisted file follows the files*.
    test("a thread on a listed file sits with it, and one on any other path follows the files", () => {
        const onApi = thread({ id: "a", path: "src/api.ts" })
        const pastTheThousandth = thread({ id: "b", path: "src/file-1001.ts" })
        const split = splitThreads([onApi, pastTheThousandth], [file("src/api.ts"), file("README.md")])
        expect(split.byFile.get("src/api.ts")).toEqual([onApi])
        expect(split.byFile.has("README.md")).toBe(false)
        expect(split.unlisted).toEqual([pastTheThousandth])
    })

    test("threads keep their order within a file", () => {
        const first = thread({ id: "1" })
        const second = thread({ id: "2" })
        expect(splitThreads([first, second], [file("src/api.ts")]).byFile.get("src/api.ts")).toEqual([
            first,
            second,
        ])
    })

    test("a thread on a renamed or deleted file's old path sits with that file", () => {
        const onOldName = thread({ id: "r", path: "src/old.ts", side: "old" })
        const onDeleted = thread({ id: "d", path: "src/gone.ts", side: "old" })
        const split = splitThreads(
            [onOldName, onDeleted],
            [file("src/new.ts", "src/old.ts"), file(null, "src/gone.ts")],
        )
        expect(split.byFile.get("src/new.ts")).toEqual([onOldName])
        expect(split.byFile.get("src/gone.ts")).toEqual([onDeleted])
        expect(split.unlisted).toEqual([])
    })

    test("a path one file was renamed to keeps its threads when another was renamed from it", () => {
        const onA = thread({ path: "a.ts" })
        // `c.ts` became `a.ts`, and `a.ts` became `b.ts`: a thread on `a.ts`
        // is on the file now called `a.ts`.
        const split = splitThreads([onA], [file("b.ts", "a.ts"), file("a.ts", "c.ts")])
        expect(split.byFile.get("a.ts")).toEqual([onA])
        expect(split.byFile.has("b.ts")).toBe(false)
    })

    test("no threads, no files", () => {
        expect(splitThreads([], [])).toEqual({ byFile: new Map(), unlisted: [] })
    })
})

describe("changesGitattributes", () => {
    test("holds for a listed root .gitattributes added, modified, renamed or deleted", () => {
        for (const changed of [
            file(".gitattributes", null),
            file(".gitattributes"),
            file(".gitattributes", "attributes.txt"),
            file("attributes.txt", ".gitattributes"),
            file(null, ".gitattributes"),
            file(".GitAttributes", null),
            file("attributes.txt", ".GITATTRIBUTES"),
        ]) {
            expect(changesGitattributes(detail({ files: [file("src/a.ts"), changed] }))).toBe(true)
        }
    })

    test("does not hold for other files, a nested one included", () => {
        expect(changesGitattributes(detail({ files: [] }))).toBe(false)
        expect(changesGitattributes(detail({
            files: [file("src/a.ts"), file("docs/.gitattributes"), file(".gitattributes.bak"), file(".gitignore")],
        }))).toBe(false)
    })

    test("the note says the base branch's attributes still decide", () => {
        expect(GITATTRIBUTES_NOTE).toBe(
            "This pull request changes .gitattributes; generated files follow the base branch's",
        )
    })
})

describe("unlistedFilesText", () => {
    test("says how many files are not listed and where every file is", () => {
        expect(unlistedFilesText(200, "github")).toBe(
            "200 more changed files aren't listed here. Open the pull request on GitHub to see every file.",
        )
        expect(unlistedFilesText(1, "bitbucket")).toStartWith("1 more changed file isn't listed here.")
        expect(unlistedFilesText(0, "github")).toBeNull()
    })
})

// ---- Viewed marks --------------------------------------------------------

describe("viewedMark", () => {
    const file = (
        state: FileReviewProgress["state"],
        keyedByHead = false,
        hunks: boolean[] | null = null,
    ): FileReviewProgress => ({
        path: "a.ts",
        state,
        keyedByHead,
        hunks,
        matched: null,
        reason: null,
        generated: false,
        included: false, group: null,
    })

    // *A skipped file opens collapsed*: its box unchecked, so activating it
    // marks the file as for any unviewed file.
    test("a skipped file's box is unchecked, with nothing beside it", () => {
        expect(viewedMark({ ...file("skipped", false, [false, false]), matched: "**/tests/**", reason: "pattern" })).toEqual({
            box: "unchecked",
            note: null,
            changed: false,
            reason: null,
        })
    })

    test("a viewed file's box is checked, with nothing beside it", () => {
        expect(viewedMark(file("viewed"), [true, true])).toEqual({
            box: "checked",
            note: null,
            changed: false,
            reason: null,
        })
    })

    test("an unviewed file, and one progress has not been read for, show unchecked", () => {
        const unchecked: ViewedMark = { box: "unchecked", note: null, changed: false, reason: null }
        expect(viewedMark(file("unviewed"), [false])).toEqual(unchecked)
        expect(viewedMark(undefined)).toEqual(unchecked)
    })

    // *A viewed hunk folds*: "1 of 3 hunks viewed".
    test("a partly viewed file's box is mixed and counts its hunks", () => {
        expect(viewedMark(file("partlyViewed"), [false, true, false])).toEqual({
            box: "mixed",
            note: "1 of 3 hunks viewed",
            changed: false,
            reason: null,
        })
        expect(viewedMark(file("partlyViewed"), [true, true, false, true]).note).toBe(
            "3 of 4 hunks viewed",
        )
        // Its hunks not given, it says so without counting.
        expect(viewedMark(file("partlyViewed"), null).note).toBe("some hunks viewed")
    })

    // *A changed file says how many hunks to review*.
    test("a changed file counts its hunks to review, mixed while one is viewed", () => {
        expect(viewedMark(file("changedSinceViewed"), [true, false, true, false, true])).toEqual({
            box: "mixed",
            note: "changed since viewed · 2 hunks to review",
            changed: true,
            reason: null,
        })
        expect(viewedMark(file("changedSinceViewed"), [true, false]).note).toBe(
            "changed since viewed · 1 hunk to review",
        )
        const allChanged = viewedMark(file("changedSinceViewed"), [false, false])
        expect(allChanged.box).toBe("unchecked")
        expect(allChanged.note).toBe("changed since viewed · 2 hunks to review")
        // *A push that changes a file flags it*, its hunks not given.
        expect(viewedMark(file("changedSinceViewed"), null)).toEqual({
            box: "unchecked",
            note: "changed since viewed",
            changed: true,
            reason: null,
        })
    })

    // *A file keyed by the head commit says why it changed*.
    test("a file keyed by the head commit says why it changed", () => {
        expect(viewedMark(file("changedSinceViewed", true))).toEqual({
            box: "unchecked",
            note: "changed since viewed",
            changed: true,
            reason: KEYED_BY_HEAD_REASON,
        })
        // Viewed, it has nothing to explain.
        expect(viewedMark(file("viewed", true)).reason).toBeNull()
    })

    // *Each file carries its viewed mark*.
    test("progress is looked up by each file's key path", () => {
        const byPath = progressByPath({
            files: [
                {
                    path: "src/api.ts",
                    state: "viewed",
                    keyedByHead: false,
                    hunks: null,
                    matched: null,
                    reason: null,
                    generated: false,
                    included: false, group: null,
                },
                {
                    path: "README.md",
                    state: "unviewed",
                    keyedByHead: false,
                    hunks: null,
                    matched: null,
                    reason: null,
                    generated: false,
                    included: false, group: null,
                },
            ],
            viewed: 1,
            changedSinceViewed: 0,
            skipped: 0,
            total: 2,
            lastMarkedHead: "abc1234",
            headCommit: "head",
            baseCommit: "base",
            groups: [],
        })
        expect(viewedMark(byPath.get("src/api.ts")).box).toBe("checked")
        expect(viewedMark(byPath.get("README.md")).box).toBe("unchecked")
        expect(progressByPath(null).size).toBe(0)
    })
})

describe("hunk marks", () => {
    const progress: ReviewProgress = {
        files: [
            {
                path: "a.ts",
                state: "partlyViewed",
                keyedByHead: false,
                hunks: [true, false],
                matched: null,
                reason: null,
                generated: false,
                included: false, group: null,
            },
            {
                path: "logo.png",
                state: "viewed",
                keyedByHead: false,
                hunks: null,
                matched: null,
                reason: null,
                generated: false,
                included: false, group: null,
            },
        ],
        viewed: 1,
        changedSinceViewed: 0,
        skipped: 0,
        total: 2,
        lastMarkedHead: "abc1234",
        headCommit: "abc1234",
        baseCommit: "0f1e2d3",
        groups: [],
    }

    // *Hunk states of another detail are not applied*.
    test("hunk states hold only for the detail whose commits the progress names", () => {
        const shown = { headCommit: "abc1234", baseCommit: "0f1e2d3" }
        expect(hunkStates(progress, shown, "a.ts")).toEqual([true, false])
        expect(hunkStates(progress, shown, "logo.png")).toBeNull()
        expect(hunkStates(progress, shown, "missing.ts")).toBeNull()
        expect(hunkStates(progress, { ...shown, headCommit: "def5678" }, "a.ts")).toBeNull()
        expect(hunkStates(progress, { ...shown, baseCommit: "def5678" }, "a.ts")).toBeNull()
        expect(hunkStates(null, shown, "a.ts")).toBeNull()
    })

    // *Marking the last hunk collapses the file*: only progress read for the
    // detail shown, with the file viewed, completes it.
    test("a file is completed only by progress for the detail shown that has it viewed", () => {
        const shown = { headCommit: "abc1234", baseCommit: "0f1e2d3" }
        expect(fileViewedIn(progress, shown, "logo.png")).toBe(true)
        expect(fileViewedIn(progress, shown, "a.ts")).toBe(false)
        expect(fileViewedIn(progress, shown, "missing.ts")).toBe(false)
        expect(fileViewedIn(progress, { ...shown, headCommit: "def5678" }, "logo.png")).toBe(false)
        expect(fileViewedIn(progress, { ...shown, baseCommit: "def5678" }, "logo.png")).toBe(false)
        expect(fileViewedIn(null, shown, "logo.png")).toBe(false)
    })

    // *A long hunk is marked where it ends*, *A hunk of 40 lines has no end row*.
    test("an unviewed hunk of more than 40 lines ends with a row that marks it", () => {
        expect(END_ROW_AFTER_LINES).toBe(40)
        expect(endRowFor(41, false)).toBe(true)
        expect(endRowFor(120, false)).toBe(true)
        expect(endRowFor(40, false)).toBe(false)
        expect(endRowFor(120, true)).toBe(false)
    })

    test("a hunk's checkbox is named by its file and first line", () => {
        const hunk: Hunk = {
            oldStart: 140,
            oldLines: 1,
            newStart: 143,
            newLines: 2,
            section: null,
            lines: [
                { kind: "context", oldNo: 140, newNo: 143, text: "a" },
                { kind: "added", oldNo: null, newNo: 144, text: "b" },
            ],
        }
        expect(hunkMarkLabel("src/big.rs", hunk)).toBe(
            "Viewed: src/big.rs, hunk from new line 143",
        )
    })
})

// ---- Skipped files ---------------------------------------------------------

/// A file's progress: `state`, matched by `matched`, `included` or not,
/// generated or not.
function fileProgress(
    path: string,
    state: FileReviewProgress["state"],
    matched: string | null = null,
    included = false,
    generated = false,
): FileReviewProgress {
    const reason = matched === null ? null : "pattern"
    return { path, state, keyedByHead: false, hunks: null, matched, reason, generated, included, group: null }
}

/// Progress of `files` read for the detail at `head`.
function progressOf(files: FileReviewProgress[], head = "head1"): ReviewProgress {
    return {
        files,
        viewed: files.filter((file) => file.state === "viewed").length,
        changedSinceViewed: 0,
        skipped: files.filter((file) => file.state === "skipped").length,
        total: files.length,
        lastMarkedHead: null,
        headCommit: head,
        baseCommit: "base1",
        groups: [],
    }
}

// `pull-request-viewer`: *GitHub Viewed Marks Can Be Imported*.
describe("importing the provider's viewed marks", () => {
    const paths = ["a.rs", "b.rs", "c.rs", "d.rs", "e.rs", "f.rs", "g.rs"]
    const shown = detail({
        files: paths.map((path) => file(path)),
        providerViewed: ["g.rs", "a.rs", "b.rs", "c.rs", "d.rs", "e.rs", "elsewhere.rs"],
    })
    const states = progressOf([
        fileProgress("a.rs", "unviewed"),
        fileProgress("b.rs", "partlyViewed"),
        fileProgress("c.rs", "viewed"),
        fileProgress("d.rs", "changedSinceViewed"),
        fileProgress("e.rs", "skipped", "*.rs.gen"),
        fileProgress("f.rs", "unviewed"),
        fileProgress("g.rs", "unviewed"),
    ])

    test("only the reported files unviewed or partly viewed here, in the detail's order", () => {
        expect(importableViewed(shown, states)).toEqual(["a.rs", "b.rs", "g.rs"])
    })

    // *Local marks win*: a file changed since viewed here is neither counted
    // nor marked, nor is a skipped or viewed one.
    test("local marks win", () => {
        const only = (state: FileReviewProgress["state"]) =>
            importableViewed(detail({ files: [file("a.rs")], providerViewed: ["a.rs"] }),
                progressOf([fileProgress("a.rs", state)]))
        expect(only("changedSinceViewed")).toEqual([])
        expect(only("viewed")).toEqual([])
        expect(only("skipped")).toEqual([])
        expect(only("unviewed")).toEqual(["a.rs"])
        expect(only("partlyViewed")).toEqual(["a.rs"])
    })

    test("a deleted file goes by its old path; a path the progress does not name is left alone", () => {
        const deleted = detail({ files: [file(null, "gone.rs"), file("new.rs")], providerViewed: ["gone.rs", "new.rs"] })
        expect(importableViewed(deleted, progressOf([fileProgress("gone.rs", "unviewed"), fileProgress("other.rs", "unviewed")])))
            .toEqual(["gone.rs"])
    })

    test("nothing while progress is unknown or read for another detail", () => {
        expect(importableViewed(shown, null)).toEqual([])
        expect(importableViewed(shown, progressOf(states.files, "head0"))).toEqual([])
        expect(importableViewed(shown, { ...states, baseCommit: "base0" })).toEqual([])
        expect(importableViewed(shown, { ...states, total: 6 })).toEqual([])
        expect(importableViewed(detail({ ...shown, providerViewed: [] }), states)).toEqual([])
    })

    test("the notice names how many and its controls", () => {
        expect(importViewedWords(12, "github", 40)).toEqual({
            text: "12 files you marked viewed on GitHub aren't viewed here",
            mark: "Mark them viewed",
            dismiss: "Dismiss the GitHub viewed marks notice",
        })
        expect(importViewedWords(1, "github", 40)).toEqual({
            text: "1 file you marked viewed on GitHub isn't viewed here",
            mark: "Mark it viewed",
            dismiss: "Dismiss the GitHub viewed marks notice",
        })
        expect(importViewedWords(0, "github", 40)).toBeNull()
    })

    // Only the first 100 files' marks are read: past them, the notice says so.
    test("past the first 100 files, the notice says its count is of those", () => {
        expect(importViewedWords(3, "github", 100)?.text)
            .toBe("3 files you marked viewed on GitHub aren't viewed here")
        expect(importViewedWords(3, "github", 101)?.text)
            .toBe("3 files you marked viewed on GitHub aren't viewed here (of the first 100 files)")
        expect(importViewedWords(1, "github", 1000)?.text)
            .toBe("1 file you marked viewed on GitHub isn't viewed here (of the first 100 files)")
    })
})

describe("skipMark", () => {
    // *A skipped file opens collapsed*: "skipped · matches `**/tests/**`"
    // beside a Review control.
    test("a skipped file names its pattern and offers Review", () => {
        expect(skipMark(fileProgress("tests/a.rs", "skipped", "**/tests/**"))).toEqual({
            words: "skipped · matches",
            pattern: "**/tests/**",
            control: "review",
        })
    })

    // *Reviewing a skipped file*: "matches `**/tests/**`" beside a Skip
    // control, whatever its state.
    test("an included file names its pattern beside its state and offers Skip", () => {
        for (const state of ["unviewed", "viewed", "partlyViewed", "changedSinceViewed"] as const) {
            expect(skipMark(fileProgress("tests/a.rs", state, "**/tests/**", true))).toEqual({
                words: "matches",
                pattern: "**/tests/**",
                control: "skip",
            })
        }
    })

    // *An older entry's marks outrank the patterns*: neither control would
    // change its state, so it offers none.
    test("a file no pattern matches, or one its own marks keep, offers nothing", () => {
        expect(skipMark(fileProgress("src/a.rs", "unviewed"))).toBeNull()
        expect(skipMark(fileProgress("src/a.rs", "unviewed", null, true))).toBeNull()
        expect(skipMark(fileProgress("src/a.test.ts", "viewed", "*.test.ts"))).toBeNull()
        expect(skipMark(undefined)).toBeNull()
    })

    // *Generated Files Are Collapsed*: the attribute never skips, so it offers
    // neither control; a pattern that matches a generated file does.
    test("a generated file offers no skip control, and a pattern is named as for any file", () => {
        for (const state of ["unviewed", "viewed", "partlyViewed", "changedSinceViewed"] as const) {
            expect(skipMark(fileProgress("dist/app.js", state, null, false, true))).toBeNull()
        }
        expect(skipMark(fileProgress("dist/app.js", "skipped", "dist/**", false, true))).toEqual({
            words: "skipped · matches",
            pattern: "dist/**",
            control: "review",
        })
    })
})

describe("newlyGenerated", () => {
    // *A generated file is counted and collapsed*: it starts collapsed, once.
    test("with no previous read, every generated file is new, whatever its state", () => {
        const next = progressOf([
            fileProgress("dist/a.js", "unviewed", null, false, true),
            fileProgress("src/a.rs", "unviewed"),
            fileProgress("dist/b.js", "viewed", null, false, true),
        ])
        expect(newlyGenerated(null, next)).toEqual(["dist/a.js", "dist/b.js"])
    })

    // A later read, a push included, never collapses a generated file the
    // reader expanded; a file newly generated, as after a retarget, is new.
    test("a file still generated is not new, and one newly generated is", () => {
        const before = progressOf([
            fileProgress("dist/a.js", "unviewed", null, false, true),
            fileProgress("dist/b.js", "unviewed"),
        ], "head1")
        const after = progressOf([
            fileProgress("dist/a.js", "viewed", null, false, true),
            fileProgress("dist/b.js", "unviewed", null, false, true),
            fileProgress("dist/c.js", "unviewed"),
        ], "head2")
        expect(newlyGenerated(before, after)).toEqual(["dist/b.js"])
    })
})

describe("newlySkipped", () => {
    // *A skipped file opens collapsed*: the first read shows every skipped
    // file as new.
    test("with no previous read, every skipped file is new", () => {
        const next = progressOf([
            fileProgress("tests/a.rs", "skipped", "**/tests/**"),
            fileProgress("src/a.rs", "unviewed"),
            fileProgress("tests/b.rs", "unviewed", "**/tests/**", true),
            fileProgress("tests/c.rs", "skipped", "**/tests/**"),
        ])
        expect(newlySkipped(null, next)).toEqual(["tests/a.rs", "tests/c.rs"])
    })

    // *A skipped section the reader expanded stays expanded*: a push that
    // leaves a file skipped collapses nothing, whatever detail each read is
    // for.
    test("a file still skipped after a push is not new", () => {
        const before = progressOf([fileProgress("tests/a.rs", "skipped", "**/tests/**")], "head1")
        const after = progressOf([fileProgress("tests/a.rs", "skipped", "**/tests/**")], "head2")
        expect(newlySkipped(before, after)).toEqual([])
    })

    // *Skipping again collapses*, and *A change reaches every open pull
    // request*: an included file skipped again, and a file a new pattern
    // matches, are new; a file included since is not.
    test("a file skipped again or newly matched is new, and one included since is not", () => {
        const before = progressOf([
            fileProgress("tests/a.rs", "unviewed", "**/tests/**", true),
            fileProgress("docs/guide.md", "unviewed"),
            fileProgress("tests/b.rs", "skipped", "**/tests/**"),
        ])
        const after = progressOf([
            fileProgress("tests/a.rs", "skipped", "**/tests/**"),
            fileProgress("docs/guide.md", "skipped", "docs/**"),
            fileProgress("tests/b.rs", "unviewed", "**/tests/**", true),
        ])
        expect(newlySkipped(before, after)).toEqual(["tests/a.rs", "docs/guide.md"])
    })

    test("a read with no skipped file has none new", () => {
        expect(newlySkipped(null, progressOf([fileProgress("src/a.rs", "viewed")]))).toEqual([])
    })
})

describe("fileFailureText", () => {
    const clock = (unix: number) => `at ${unix}`

    test("words each reason a load could not complete, naming the provider", () => {
        expect(fileFailureText("github", "deferred", 1_700, clock)).toBe(
            "GitHub's rate limit holds until at 1700. Try again after then.",
        )
        expect(fileFailureText("github", "deferred", null, clock)).toBe(
            "GitHub's rate limit holds. Try again later.",
        )
        expect(fileFailureText("bitbucket", "unauthenticated", null, clock)).toBe(
            "BitBucket refused the credential. Check Settings › Integrations.",
        )
        expect(fileFailureText("github", "unavailable", null, clock)).toBe(
            "GitHub no longer has this file at these commits.",
        )
        expect(fileFailureText("github", "refused", null, clock)).toBe("GitHub is switched off.")
        expect(fileFailureText("github", "transient", null, clock)).toBe(
            "GitHub did not answer. Try again.",
        )
        expect(fileFailureText("bitbucket", "redirected", null, clock)).toBe(
            "BitBucket sent this file from somewhere SpecForge does not follow.",
        )
    })
})

describe("textFailureText", () => {
    const clock = (unix: number) => `at ${unix}`

    test("a refusal is the version's own and final; every other reason is a load's", () => {
        for (const fork of [false, true]) {
            expect(textFailureText("github", "refused", null, fork, clock)).toEqual(
                new TextRefusal("Can't expand: the new version is deleted, larger than 8 MiB, or not text."),
            )
        }
        for (const reason of ["deferred", "unauthenticated", "unavailable", "transient", "redirected"] as const) {
            for (const provider of ["github", "bitbucket"] as const) {
                expect(textFailureText(provider, reason, 1_700, false, clock)).toBe(
                    fileFailureText(provider, reason, 1_700, clock),
                )
            }
        }
        expect(textFailureText("github", "deferred", 1_700, false)).toBe(fileFailureText("github", "deferred", 1_700))
    })

    test("BitBucket's unavailable file in a fork's pull request is said as such, and final", () => {
        expect(textFailureText("bitbucket", "unavailable", null, true, clock)).toEqual(
            new TextRefusal("Can't expand: this file's text isn't available from BitBucket for a pull request from a fork."),
        )
        // GitHub serves a fork's commits from the destination repository.
        expect(textFailureText("github", "unavailable", null, true, clock)).toBe(
            fileFailureText("github", "unavailable", null, clock),
        )
        for (const reason of ["deferred", "unauthenticated", "transient", "redirected"] as const) {
            expect(textFailureText("bitbucket", reason, 1_700, true, clock)).toBe(
                fileFailureText("bitbucket", reason, 1_700, clock),
            )
        }
    })
})

describe("fromFork", () => {
    const between = (repoFullName: string, sourceRepoFullName: string) =>
        fromFork(row({ repoFullName, sourceRepoFullName }))

    test("a source repository other than the destination, or none, is a fork", () => {
        expect(between("acme/api", "acme/api")).toBe(false)
        expect(between("acme/api", "Acme/API")).toBe(false)
        expect(between("acme/api", "someone/api")).toBe(true)
        expect(between("acme/api", "")).toBe(true)
    })
})

describe("imageReadLinksToHost", () => {
    const image = { kind: "image", mime: "image/png", width: 3, height: 2, data: "" } as const

    test("a read with a refused version links to the host", () => {
        for (const reason of ["lfs", "tooLarge", "notImage", "tooManyPixels"] as const) {
            const refused = { kind: "refused", reason } as const
            expect(imageReadLinksToHost({ kind: "images", old: refused, new: image })).toBe(true)
            expect(imageReadLinksToHost({ kind: "images", old: image, new: refused })).toBe(true)
        }
    })

    test("two shown versions, or one and an absent side, do not", () => {
        expect(imageReadLinksToHost({ kind: "images", old: image, new: image })).toBe(false)
        expect(imageReadLinksToHost({ kind: "images", old: { kind: "absent" }, new: image })).toBe(
            false,
        )
        expect(imageReadLinksToHost({ kind: "changed" })).toBe(false)
    })

    test("a redirected or unavailable read links, and no other failure does", () => {
        const failed = (reason: FileReadFailure) =>
            imageReadLinksToHost({ kind: "failed", reason, untilUnix: null })
        expect(failed("redirected")).toBe(true)
        expect(failed("unavailable")).toBe(true)
        for (const reason of ["deferred", "unauthenticated", "refused", "transient"] as const) {
            expect(failed(reason)).toBe(false)
        }
    })
})

describe("hostFileLink", () => {
    const page = "https://github.com/acme/api/pull/42"

    test("anchors a GitHub file at the SHA-256 of its path in the files tab", () => {
        expect(
            hostFileLink("github", page, { oldPath: "src/huge.json", newPath: "src/huge.json" }),
        ).toBe(
            "https://github.com/acme/api/pull/42/files#diff-dd89c4cf549b7418f9dde6cfa5beea228450b2df2f433c9d98d2c949c9c3fc2e",
        )
    })

    test("takes the new path, or a deleted file's old one, and ignores a trailing slash", () => {
        const renamed = hostFileLink("github", `${page}/`, {
            oldPath: "a.json",
            newPath: "src/huge.json",
        })
        expect(renamed).toBe(hostFileLink("github", page, { oldPath: null, newPath: "src/huge.json" }))
        expect(hostFileLink("github", page, { oldPath: "src/huge.json", newPath: null })).toBe(renamed)
    })

    test("anchors a BitBucket file at its encoded path on the diff page", () => {
        expect(
            hostFileLink("bitbucket", "https://bitbucket.org/acme/api/pull-requests/7", {
                oldPath: null,
                newPath: "docs/read me.md",
            }),
        ).toBe("https://bitbucket.org/acme/api/pull-requests/7/diff#chg-docs/read%20me.md")
    })

    test("gives no link without a page or a path", () => {
        expect(hostFileLink("github", "", { oldPath: null, newPath: "a" })).toBeNull()
        expect(hostFileLink("github", page, { oldPath: null, newPath: null })).toBeNull()
    })
})

// ---- Per-file slot signatures ---------------------------------------------

// `pull-request-viewer`: *Review Marks Re-render Only the Marked File*;
// `diff-view`: *Host Slot Updates Re-render Only Their File*; design D5.
describe("fileSlotSignature", () => {
    const A = file("src/a.ts")
    const B = file("src/b.ts")

    function readProgress(): ReviewProgress {
        return progressOf([
            { ...fileProgress("src/a.ts", "partlyViewed"), hunks: [true, false] },
            { ...fileProgress("src/b.ts", "unviewed"), hunks: [false] },
        ])
    }

    function inputs(overrides: Partial<FileSlotInputs> = {}): FileSlotInputs {
        const progress = overrides.progress === undefined ? readProgress() : overrides.progress
        return {
            progress,
            byPath: progressByPath(progress),
            head: "head1",
            base: "base1",
            page: "https://github.com/Acme/API/pull/42",
            reference: { provider: "github", owner: "Acme", repo: "API", number: 42 },
            pending: new Map(),
            hunkPending: new Map(),
            includePending: new Map(),
            failed: new Map(),
            threads: new Map(),
            repliesByThread: new Map(),
            linked: new Set(),
            inlineAffordances: false,
            composing: null,
            selecting: null,
            inlineDrafts: new Map(),
            unplacedInline: new Map(),
            ...overrides,
        }
    }

    /// Whether `file`'s signature differs between the two inputs.
    function changed(f: DiffFile, before: FileSlotInputs, after: FileSlotInputs): boolean {
        return !sameSignature(fileSlotSignature(f, before), fileSlotSignature(f, after))
    }

    test("equal inputs give an equal signature", () => {
        const base = inputs()
        expect(changed(A, base, { ...base })).toBe(false)
        expect(changed(B, base, { ...base })).toBe(false)
    })

    test("a new file object changes that file's signature", () => {
        const base = inputs()
        expect(
            sameSignature(fileSlotSignature(A, base), fileSlotSignature(file("src/a.ts"), base)),
        ).toBe(false)
    })

    // Each of the file's own inputs, changed for `src/a.ts` alone: its
    // signature changes and `src/b.ts`'s does not.
    const own: Array<[string, (base: FileSlotInputs) => FileSlotInputs]> = [
        [
            "its progress entry",
            (base) => {
                const progress = shareStructure(base.progress, {
                    ...base.progress!,
                    files: [
                        { ...base.progress!.files[0]!, state: "viewed" as const },
                        { ...base.progress!.files[1]! },
                    ],
                })
                return { ...base, progress, byPath: progressByPath(progress) }
            },
        ],
        [
            "its hunk states",
            (base) => {
                const progress = shareStructure(base.progress, {
                    ...base.progress!,
                    files: [
                        { ...base.progress!.files[0]!, hunks: [true, true] },
                        { ...base.progress!.files[1]! },
                    ],
                })
                return { ...base, progress, byPath: progressByPath(progress) }
            },
        ],
        ["its pending mark", (base) => ({ ...base, pending: new Map([["src/a.ts", true]]) })],
        [
            "a pending mark of one of its hunks",
            (base) => ({ ...base, hunkPending: new Map([[hunkMarkKey("src/a.ts", 1), true]]) }),
        ],
        [
            "its inclusion in flight",
            (base) => ({ ...base, includePending: new Map([["src/a.ts", true]]) }),
        ],
        ["its refusal", (base) => ({ ...base, failed: new Map([["src/a.ts", "Not saved"]]) })],
        [
            "its threads",
            (base) => ({ ...base, threads: new Map([["src/a.ts", [thread({ path: "src/a.ts" })]]]) }),
        ],
        ["its linked image", (base) => ({ ...base, linked: new Set(["src/a.ts"]) })],
        [
            "the comment open on it",
            (base) => ({ ...base, composing: { path: "src/a.ts", side: "new", line: 22 } }),
        ],
        [
            "a drag choosing its lines",
            (base) => ({ ...base, selecting: { path: "src/a.ts", side: "new", startLine: 20, line: 22 } }),
        ],
        [
            "its placed draft comments",
            (base) => ({
                ...base,
                inlineDrafts: new Map([
                    ["src/a.ts", [placedInline("draft-1", "src/a.ts", "new", 22)]],
                ]),
            }),
        ],
        [
            "its unplaced draft comments",
            (base) => ({
                ...base,
                unplacedInline: new Map([
                    ["src/a.ts", [unplacedInline("draft-2", "src/a.ts", "old", 9)]],
                ]),
            }),
        ],
    ]
    for (const [name, change] of own) {
        test(`${name} changes that file's signature alone`, () => {
            const base = inputs()
            const after = change(base)
            expect(changed(A, base, after)).toBe(true)
            expect(changed(B, base, after)).toBe(false)
        })
    }

    test("widening the open comment's range changes its file's signature alone", () => {
        const base = inputs({ composing: { path: "src/a.ts", side: "new", line: 22 } })
        const after = { ...base, composing: { path: "src/a.ts", side: "new" as const, line: 22, startLine: 20 } }
        expect(changed(A, base, after)).toBe(true)
        expect(changed(B, base, after)).toBe(false)
    })

    test("a draft reply changes only the signatures of the files whose threads it answers", () => {
        const base = {
            ...inputs(),
            threads: new Map([
                ["src/a.ts", [thread({ path: "src/a.ts" })]],
                ["src/b.ts", [thread({ id: "t2", path: "src/b.ts" })]],
            ]),
        }
        const after = {
            ...base,
            repliesByThread: new Map([
                [
                    "t1",
                    [
                        {
                            kind: "placedReply" as const,
                            id: "reply-1",
                            body: "A reply",
                            target: "t1",
                        },
                    ],
                ],
            ]),
        }
        expect(changed(A, base, after)).toBe(true)
        expect(changed(B, base, after)).toBe(false)
    })

    // What every file's slots read: a change changes every signature.
    const shared: Array<[string, (base: FileSlotInputs) => FileSlotInputs]> = [
        [
            "the reference's provider",
            (base) => ({ ...base, reference: { ...base.reference, provider: "bitbucket" } }),
        ],
        ["the reference's owner", (base) => ({ ...base, reference: { ...base.reference, owner: "acme" } })],
        ["the reference's repo", (base) => ({ ...base, reference: { ...base.reference, repo: "api" } })],
        ["the reference's number", (base) => ({ ...base, reference: { ...base.reference, number: 7 } })],
        ["the page", (base) => ({ ...base, page: "https://github.com/Acme/API/pull/43" })],
        ["the head", (base) => ({ ...base, head: "head2" })],
        ["the base", (base) => ({ ...base, base: "base2" })],
        ["whether lines carry comment affordances", (base) => ({ ...base, inlineAffordances: true })],
    ]
    for (const [name, change] of shared) {
        test(`${name} changes every file's signature`, () => {
            const base = inputs()
            const after = change(base)
            expect(changed(A, base, after)).toBe(true)
            expect(changed(B, base, after)).toBe(true)
        })
    }

    test("an equal reference rebuilt by the caller leaves every signature equal", () => {
        const base = inputs()
        const after = { ...base, reference: { ...base.reference } }
        expect(changed(A, base, after)).toBe(false)
    })

    test("an equal progress reply passed through shareStructure leaves every signature equal", () => {
        const base = inputs()
        const progress = shareStructure(base.progress, readProgress())
        expect(progress).toBe(base.progress)
        // Even a reply that changes another file keeps this file's entry.
        const other = shareStructure(base.progress, {
            ...readProgress(),
            viewed: 1,
            files: [readProgress().files[0]!, { ...readProgress().files[1]!, state: "viewed" as const }],
        })
        const after = { ...base, progress: other, byPath: progressByPath(other) }
        expect(changed(A, base, after)).toBe(false)
        expect(changed(B, base, after)).toBe(true)
    })

    test("another file's pending mark leaves this file's signature equal", () => {
        const base = inputs()
        const after = {
            ...base,
            pending: new Map([["src/b.ts", true]]),
            hunkPending: new Map([[hunkMarkKey("src/b.ts", 0), true]]),
            includePending: new Map([["src/b.ts", false]]),
            failed: new Map([["src/b.ts", "Not saved"]]),
        }
        expect(changed(A, base, after)).toBe(false)
        expect(changed(B, base, after)).toBe(true)
    })

    test("a file whose name extends another's does not share its hunk marks", () => {
        const base = inputs()
        const prefixed = file("src/a.tsx")
        const after = { ...base, hunkPending: new Map([[hunkMarkKey("src/a.tsx", 0), true]]) }
        expect(changed(A, base, after)).toBe(false)
        expect(changed(prefixed, base, after)).toBe(true)
    })

    test("fileHunkStates answers as hunkStates does, from the entry by path", () => {
        const base = inputs()
        const detailShown = { headCommit: base.head, baseCommit: base.base }
        for (const path of ["src/a.ts", "src/b.ts", "src/missing.ts"]) {
            expect(fileHunkStates(base, path)).toBe(hunkStates(base.progress, detailShown, path))
        }
        expect(fileHunkStates({ ...base, head: "head2" }, "src/a.ts")).toBeNull()
        expect(fileHunkStates({ ...base, base: "base2" }, "src/a.ts")).toBeNull()
        expect(fileHunkStates({ ...base, progress: null, byPath: new Map() }, "src/a.ts")).toBeNull()
    })

    test("progress for another head or base gives no hunk states, whatever it holds", () => {
        const base = inputs({ progress: progressOf([], "elsewhere") })
        const progress = progressOf([{ ...fileProgress("src/a.ts", "viewed"), hunks: [true] }], "elsewhere")
        const after = { ...base, progress, byPath: progressByPath(progress) }
        // The entry changed, so the file renders, but its hunk states are null
        // both times: they name another detail.
        expect(fileSlotSignature(A, base)[2]).toBeNull()
        expect(fileSlotSignature(A, after)[2]).toBeNull()
    })
})

describe("commentExcerpt", () => {
    test("is the first line of prose, without Markdown's marks", () => {
        expect(commentExcerpt("**Updated** `source` and _specs_.\n\nMore below.")).toBe("Updated source and specs.")
        expect(commentExcerpt("\n\n## Rollout\n\nBackend first.")).toBe("Rollout")
        expect(commentExcerpt("> quoted line\nreply")).toBe("quoted line")
        expect(commentExcerpt("- first item\n- second")).toBe("first item")
        expect(commentExcerpt("1. first step")).toBe("first step")
    })

    test("reads a link or an image as its text", () => {
        expect(commentExcerpt("See [the run](https://ci.example/1) and ![a chart](x.png)."))
            .toBe("See the run and a chart.")
    })

    test("skips lines that hold no prose", () => {
        expect(commentExcerpt("---\n\n***\n\nText")).toBe("Text")
        expect(commentExcerpt("")).toBe("")
        expect(commentExcerpt("  \n```\n")).toBe("")
    })

    test("cuts a long line at a word, and a wordless one at the limit", () => {
        expect(commentExcerpt("one two three four", 10)).toBe("one two…")
        expect(commentExcerpt("one two three four", 18)).toBe("one two three four")
        expect(commentExcerpt("abcdefghijklmnop", 10)).toBe("abcdefghij…")
        expect(commentExcerpt("a bcdefghijklmnop", 10)).toBe("a bcdefghi…")
    })
})

describe("an author's initials and hue", () => {
    test("a display name gives its first and last initials, a login its first letter", () => {
        expect(authorInitials("Dana Whitfield")).toBe("DW")
        expect(authorInitials("Ana María de Soto")).toBe("AS")
        expect(authorInitials("octocat")).toBe("O")
        expect(authorInitials("marek-olsen")).toBe("MO")
        expect(authorInitials("éva")).toBe("É")
    })

    test("no author, or a name with no letters, gives a question mark", () => {
        expect(authorInitials(null)).toBe("?")
        expect(authorInitials("--")).toBe("?")
    })

    test("the hue is stable per author and within the wheel", () => {
        expect(authorHue("Dana Whitfield")).toBe(authorHue("Dana Whitfield"))
        expect(authorHue("Dana Whitfield")).not.toBe(authorHue("Priya Raman"))
        expect(authorHue(null)).toBe(0)
        for (const name of ["a", "octocat", "Ana María de Soto"]) {
            expect(authorHue(name)).toBeGreaterThanOrEqual(0)
            expect(authorHue(name)).toBeLessThan(360)
        }
    })
})

describe("the rail's commits", () => {
    const full = (digit: string) => digit.repeat(40)
    const commits = ["d", "c", "b", "a"].map((digit) => ({ id: full(digit) }))

    test("a commit is the same by its full id or a prefix of at least seven, ignoring case", () => {
        expect(sameCommit(full("a"), full("a"))).toBe(true)
        expect(sameCommit(full("a"), "aaaaaaa")).toBe(true)
        expect(sameCommit("AAAAAAAAAAAA", full("a"))).toBe(true)
        expect(sameCommit(full("a"), "aaaaaa")).toBe(false)
        expect(sameCommit(full("a"), "aaaaaab")).toBe(false)
        expect(sameCommit("", full("a"))).toBe(false)
    })

    test("every commit after the last mark is new", () => {
        const marks = commitMarks(commits, full("b"), 4)
        expect([...marks.fresh]).toEqual([full("d"), full("c")])
        expect(marks.historyChanged).toBe(false)
    })

    test("a BitBucket mark's short hash finds its commit", () => {
        expect([...commitMarks(commits, "cccccccccccc", 4).fresh]).toEqual([full("d")])
    })

    test("a mark at the newest commit marks none", () => {
        expect(commitMarks(commits, full("d"), 4)).toEqual({ fresh: new Set(), historyChanged: false, pastTheList: false })
    })

    test("a mark at the oldest listed commit marks all the others", () => {
        expect(commitMarks(commits, full("a"), 4).fresh.size).toBe(3)
    })

    test("no mark marks none and says nothing", () => {
        expect(commitMarks(commits, null, null)).toEqual({ fresh: new Set(), historyChanged: false, pastTheList: false })
    })

    test("a mark the list does not hold marks none and says the history changed", () => {
        expect(commitMarks(commits, full("e"), 4)).toEqual({ fresh: new Set(), historyChanged: true, pastTheList: false })
        expect(commitMarks(commits, full("e"), 3)).toEqual({ fresh: new Set(), historyChanged: true, pastTheList: false })
        expect(commitMarks([], full("e"), 0).historyChanged).toBe(true)
        expect(HISTORY_CHANGED_TEXT).toContain("history changed")
    })

    test("a mark past a truncated list marks every listed commit new", () => {
        for (const total of [5, 240, null]) {
            const marks = commitMarks(commits, full("e"), total)
            expect([...marks.fresh]).toEqual(commits.map((commit) => commit.id))
            expect(marks.historyChanged).toBe(false)
            expect(marks.pastTheList).toBe(true)
        }
        expect(commitMarks(commits, full("b"), 240).pastTheList).toBe(false)
        expect(freshCommitsText(4, true)).toBe("More than 4 new commits since your last mark")
        expect(freshCommitsText(1, true)).toBe("More than 1 new commit since your last mark")
        expect(freshCommitsText(0, true)).toBeNull()
    })

    test("the new commits are counted once", () => {
        expect(freshCommitsText(0)).toBeNull()
        expect(freshCommitsText(1)).toBe("1 new commit since your last mark")
        expect(freshCommitsText(2)).toBe("2 new commits since your last mark")
    })

    test("the notice says how many are shown of the total, only when more exist", () => {
        expect(commitsShownText(100, 240)).toBe("Showing the newest 100 of 240 commits.")
        expect(commitsShownText(50, null)).toBe("Showing the newest 50 commits.")
        expect(commitsShownText(1, null)).toBe("Showing the newest 1 commit.")
        expect(commitsShownText(12, 12)).toBeNull()
        expect(commitsShownText(12, 11)).toBeNull()
        expect(commitsShownText(12, 13)).toBe("Showing the newest 12 of 13 commits.")
    })

    test("a commit's age is the header's, and absent with no time", () => {
        const now = 1_800_000_000
        expect(ageText(now, now)).toBe("just now")
        expect(ageText(now - 59, now)).toBe("just now")
        expect(ageText(now - 60, now)).toBe("1 min ago")
        expect(ageText(now - 3600, now)).toBe("1 h ago")
        expect(ageText(now - 86_400 * 3, now)).toBe("3 d ago")
        expect(ageText(now + 600, now)).toBe("just now")
        expect(commitAge(now - 120, now)).toBe("2 min ago")
        expect(commitAge(0, now)).toBeNull()
    })

    test("a commit is named by seven characters", () => {
        expect(shortCommit(full("a"))).toBe("aaaaaaa")
        expect(shortCommit("abc")).toBe("abc")
    })

    test("a commit links only to its own provider's site", () => {
        expect(commitPage("github", "https://github.com/acme/api/commit/a")).toBe("https://github.com/acme/api/commit/a")
        expect(commitPage("github", "https://bitbucket.org/acme/api/commits/a")).toBeNull()
        expect(commitPage("bitbucket", "https://bitbucket.org/acme/api/commits/a")).toBe("https://bitbucket.org/acme/api/commits/a")
        expect(commitPage("bitbucket", "https://bitbucket.org.evil.example/x")).toBeNull()
        expect(commitPage("github", "https://github.com.evil.example/x")).toBeNull()
        expect(commitPage("github", "javascript:alert(1)")).toBeNull()
        expect(commitPage("github", null)).toBeNull()
    })

    test("the placeholder says why there are no commits", () => {
        const clock = (unix: number) => `@${unix}`
        expect(commitsFailureText("github", "deferred", 1_800, clock))
            .toBe("GitHub's rate limit holds until @1800. Its commits show after then.")
        expect(commitsFailureText("github", "deferred", null, clock))
            .toBe("GitHub's rate limit holds. Show the pull request again later.")
        expect(commitsFailureText("bitbucket", "unauthenticated", null, clock))
            .toBe("BitBucket refused the credential. Check Settings › Integrations.")
        expect(commitsFailureText("bitbucket", "unavailable", null, clock))
            .toBe("BitBucket did not give this pull request's commits.")
        expect(commitsFailureText("bitbucket", "redirected", null, clock))
            .toBe("BitBucket did not give this pull request's commits.")
        expect(commitsFailureText("github", "refused", null, clock)).toBe("GitHub is switched off.")
        expect(commitsFailureText("github", "transient", null, clock))
            .toBe("GitHub did not answer. Show the pull request again to retry.")
    })
})

