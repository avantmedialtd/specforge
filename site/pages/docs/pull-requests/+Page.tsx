import { DocsLayout, DocsSection, Note } from '../../../src/components/DocsLayout';

export default function PullRequests() {
    return (
        <DocsLayout
            title="Pull requests"
            intro="SpecForge lists your open GitHub and BitBucket pull requests beside the changes they belong to, and opens one the way it opens a document: description, checks, conversation and diff in one place. You can track what you have read, write a review, and merge or close — each only after you say so."
            currentPath="/docs/pull-requests"
        >
            <DocsSection id="setup" heading="Turning it on">
                <p>
                    GitHub and BitBucket are two separate switches, both off by default. Until you
                    turn one on, no credential is read and no request is made to that provider. Turn
                    either on, or both, under <strong>Settings ▸ Integrations</strong>; turning one
                    off stops its polling and removes its rows without a restart.
                </p>
                <p>
                    Each provider needs a credential, entered in the desktop app&rsquo;s Settings
                    and kept in the operating system&rsquo;s credential store. It is write-only: no
                    command on any surface returns it.
                </p>
                <ul>
                    <li>
                        <strong>GitHub</strong> takes one token. A classic token needs the{' '}
                        <code>repo</code> scope to see private repositories; a fine-grained token
                        needs read access for the list and the diff, and read/write pull-request
                        access to submit reviews. <code>GH_TOKEN</code>, then{' '}
                        <code>GITHUB_TOKEN</code>, override the stored token when set.
                    </li>
                    <li>
                        <strong>BitBucket</strong> takes a username (or email) and a BitBucket API
                        token as a pair — a Jira or Confluence token is not accepted. Setting both{' '}
                        <code>BITBUCKET_USERNAME</code> and <code>BITBUCKET_API_TOKEN</code>{' '}
                        overrides the stored pair.
                    </li>
                </ul>
                <p>
                    A read-only token still powers the list and the pull-request view; it cannot
                    post a review.
                </p>
                <Note>
                    <strong>What is listed.</strong> Open pull requests only. From GitHub: those you
                    authored and those awaiting your review, directly or through a team, up to the
                    first 50 of each, leaving out archived repositories. From BitBucket: those you
                    authored, across every workspace your account belongs to.
                </Note>
            </DocsSection>

            <DocsSection id="where" heading="Where pull requests appear">
                <p>
                    Pull requests are rows in the workspace tree, placed under the repository they
                    belong to and the branch they come from. There is no separate panel. A pull
                    request belongs to a tracked repository when one of that repository&rsquo;s
                    remotes points at its destination or its head repository; deciding that needs no
                    network request.
                </p>
                <p>
                    A GitHub row shows the title, the number, draft and conflict markers, a review
                    summary of approvals, changes requested and pending reviews, a checks indicator,
                    the count of unresolved conversations and when it was last updated. A row
                    awaiting your review carries a &ldquo;Review&rdquo; tag and its author.
                </p>
                <p>
                    When a pull request&rsquo;s head branch is checked out in a worktree SpecForge
                    tracks, the two are linked. The pull-request header then names the OpenSpec
                    change that worktree holds, and clicking the name takes you to the change; the
                    change&rsquo;s own header carries a chip that leads back to the pull request.
                </p>
            </DocsSection>

            <DocsSection id="view" heading="The pull-request view">
                <p>
                    Click a row and the pull request opens in the main window, with its own address
                    and a history entry, so back returns to where you were. Cmd-click on macOS, or
                    Ctrl-click elsewhere, opens it in a window of its own instead — a browser tab in
                    the web UI — and so does the &ldquo;Open in its own window&rdquo; control in the
                    header. Either way the view is the same.
                </p>
                <p>There are two tabs:</p>
                <ul>
                    <li>
                        <strong>Overview</strong> — the description, who has reviewed and where
                        they stand, the checks with failing and pending ones first, the general
                        conversation, and an index of every review thread that can be filtered to
                        unresolved or outdated and jumps to the thread in the diff.
                    </li>
                    <li>
                        <strong>Files</strong> — the diff, one file at a time, with a file tree
                        beside it.
                    </li>
                </ul>
                <p>
                    The header summarises reviews, checks and unresolved discussions, and each
                    summary is a jump to the matching part of Overview. An unknown state is shown as
                    unknown, never as zero. The header also has a manual refresh, a control that
                    opens the pull request on GitHub or BitBucket, and a branch chip that copies the
                    head branch&rsquo;s name. Reopening a pull request restores the tab and file you
                    left it on.
                </p>
                <p>
                    Pull-request text is treated as untrusted: it renders without raw HTML or
                    scripts, and its links open outside SpecForge.
                </p>
            </DocsSection>

            <DocsSection id="diff" heading="Reading the diff">
                <p>
                    The diff reads <strong>Unified</strong> or <strong>Side by side</strong>, chosen
                    from the toolbar. The choice belongs to the surface, not to Settings: the
                    desktop app&rsquo;s windows share one, and each browser keeps its own. Side by
                    side falls back to unified when the pane is too narrow for two columns.
                </p>
                <p>
                    The file tree has a path search and one filter — All, Unreviewed, Changed since
                    review, Has discussion or Skipped. Which filter a pull request starts on is a
                    setting; a filter you pick in a view holds for that view. Each row shows the
                    file&rsquo;s change status and a review-state icon, and the tree can be resized
                    by dragging its edge.
                </p>
                <p>Two settings shape the tree:</p>
                <ul>
                    <li>
                        <strong>Skip patterns</strong> name files you do not intend to review. They
                        are globs, or regular expressions written between slashes, shared by both
                        providers and empty until you add some.
                        Skipped files move to a closed &ldquo;Skipped&rdquo; section at the foot of
                        the tree and do not count towards progress.
                    </li>
                    <li>
                        <strong>File groups</strong> are named pattern lists kept per repository —
                        &ldquo;Tests&rdquo;, &ldquo;Docs&rdquo;. A group&rsquo;s files are listed
                        under its name, below the ungrouped files. Grouping is presentation only.
                    </li>
                </ul>
                <p>
                    Large diffs are withheld behind a control that loads them, and a changed image
                    behind &ldquo;Show image&rdquo;. Two switches,{' '}
                    <strong>Automatically load large diffs</strong> and{' '}
                    <strong>Automatically show images</strong>, load them as they near the viewport
                    instead; both are off by default. Two versions of an image can be compared as
                    Diff, Before, After, Side by side, Slider or Blink.
                </p>
            </DocsSection>

            <DocsSection id="progress" heading="Tracking what you have viewed">
                <p>
                    Mark a file viewed, or mark it hunk by hunk. Marking the selected file moves on
                    to the next unreviewed one. The Files tab shows progress as viewed over eligible
                    files — &ldquo;4/7&rdquo; — and a completion mark once every eligible file is
                    viewed.
                </p>
                <p>
                    Marks are tied to what each patch was when you marked it, so a push flags only
                    the files it changed as <em>changed since review</em>, and a hunk whose lines
                    the push left alone stays viewed. Previous and Next in the toolbar step through
                    the unreviewed files in tree order.
                </p>
                <p>
                    With Files shown, <code>j</code> and <code>k</code> step to the next and
                    previous unreviewed file, <code>v</code> marks the selected file viewed and
                    moves on, and <code>n</code> goes to the next unresolved thread.
                </p>
                <Note>
                    Viewed marks stay on your machine. SpecForge does not send them to either
                    provider and does not write GitHub&rsquo;s own viewed state.
                </Note>
            </DocsSection>

            <DocsSection id="reviewing" heading="Commenting and reviewing">
                <p>
                    A review is built as a draft: an optional summary, comments on a line or a range
                    of lines within one hunk, replies to existing threads, and one decision —
                    Comment, Approve or Request changes. Hover or focus a line and its gutter offers
                    a comment action. Comment bodies are Markdown, sent as you wrote them; a
                    suggested change is written as Markdown in the body.
                </p>
                <p>
                    <strong>Finish review</strong> is always in reach and shows how many items are
                    pending. It opens a sheet with the pending comments, your viewing progress, the
                    summary, the decision and Submit. Unviewed files never block a submission.
                </p>
                <p>
                    Submitting freezes that exact draft, and the frozen draft is what gets posted; a
                    later edit cannot change it. In the desktop app, Submit in the sheet is the
                    decision. In the browser the sheet first shows what is about to be posted and
                    asks you to confirm, and cancelling posts nothing. If a submission is
                    interrupted partway, nothing more is sent until you choose Resume or Abandon.
                </p>
                <p>
                    The decisions on offer follow the pull request. On GitHub, one awaiting your
                    review offers all three, and one you authored offers Comment only. On BitBucket,
                    where only your own pull requests are listed, Comment is the only decision.
                </p>
                <p>
                    If the branch receives a push while a draft holds content, commenting pauses and
                    the view says why. Moving the draft onto the new commits is an explicit step,
                    and it never guesses: inline comments keep their text but become unplaced until
                    you put each on a current line.
                </p>
            </DocsSection>

            <DocsSection id="immediate" heading="Threads, merging and closing">
                <p>
                    Five actions take effect at once, outside any review draft. A review itself
                    never merges, closes or resolves anything.
                </p>
                <ul>
                    <li>
                        <strong>Resolve</strong> or <strong>unresolve</strong> a review thread. The
                        control follows the thread&rsquo;s last comment, and a resolved thread
                        collapses to its heading, as it does on GitHub and BitBucket.
                    </li>
                    <li>
                        <strong>Merge</strong> the pull request — with a merge commit, squashed, or
                        rebased (fast-forward on BitBucket).
                    </li>
                    <li>
                        <strong>Close</strong> it without merging; on BitBucket this is a decline.
                    </li>
                    <li>
                        <strong>Reopen</strong> a closed pull request, on GitHub only. BitBucket
                        offers no reopening of a declined pull request.
                    </li>
                </ul>
                <p>
                    A merge and a close each ask once more in the page before anything is sent. A
                    merge is tied to the commits you last read: if the branch has received a push
                    since, it is refused and nothing is merged. A refusal is shown beside the
                    control that sent it, in the provider&rsquo;s words where it gave any.
                </p>
                <Note>
                    These act on the pull request at the provider. None of them changes your local
                    repository: SpecForge offers no action that alters repository content or local
                    git state.
                </Note>
            </DocsSection>

            <DocsSection id="surfaces" heading="Which surface can do what">
                <ul>
                    <li>
                        <strong>The desktop app</strong> reads, reviews and acts, in the main window
                        and in a pull-request window alike. It is also the only place a credential
                        can be set or cleared.
                    </li>
                    <li>
                        <strong>The web UI on a loopback bind</strong> — including one reached
                        through Tailscale Serve — does the same, working on the same draft the
                        desktop app shows. See{' '}
                        <a href="/docs/web-ui#review-actions">Review actions and the browser</a> for
                        who that admits.
                    </li>
                    <li>
                        <strong>The web UI on a network bind</strong> reads pull requests but
                        refuses every review action. No setting or flag changes that.
                    </li>
                    <li>
                        <strong>The terminal UI</strong> shows no pull requests and writes nothing
                        to a provider. Its Settings screen has the two provider switches only.
                    </li>
                </ul>
            </DocsSection>

            <DocsSection id="storage" heading="What is stored, and where">
                <p>
                    Viewing progress is kept in <code>review-progress.json</code> in
                    SpecForge&rsquo;s configuration directory. An entry untouched for 90 days whose
                    pull request is no longer listed is pruned.
                </p>
                <p>
                    Review drafts and the record of each submission are kept in{' '}
                    <code>pull-request-actions.json</code> in the same directory, so a draft
                    survives a restart. No credential or token fragment is written to that file.
                </p>
                <p>
                    Credentials entered in Settings live in the operating system&rsquo;s credential
                    store. They are sent only to the provider&rsquo;s own API, never through a proxy
                    taken from the environment and never along a redirect.
                </p>
            </DocsSection>
        </DocsLayout>
    );
}
