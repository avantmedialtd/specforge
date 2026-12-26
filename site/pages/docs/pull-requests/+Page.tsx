import { DocsLayout, DocsSection, Note } from '../../../src/components/DocsLayout';
import { SHOW_SOURCE_BUILD_NOTES } from '../../../src/site-config';

export default function PullRequests() {
    return (
        <DocsLayout
            title="Pull requests"
            intro="Find a review, check the code against the proposal and come back after a push. Comments and replies go straight to GitHub or BitBucket when you submit them. You decide separately whether to approve or request changes."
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
                    first 50 of each, leaving out archived repositories. BitBucket lists your own
                    pull requests and looks for ones where you are a reviewer. It checks registered
                    repositories first, then other recently active repositories. A request can stay
                    on the list after you approve it.
                </Note>
            </DocsSection>

            <DocsSection id="where" heading="Where pull requests appear">
                <p>
                    Start on the <a href="/docs/dashboard#queue">Dashboard</a> for requests waiting
                    on you. In the sidebar, filter by title or look under the repository. A linked
                    change and pull request can share one row. Hover for the branch name.
                    Unmatched requests appear under <strong>Other repositories</strong>.
                </p>
                <p>
                    <strong>Review</strong> means you were asked to review. Hover over{' '}
                    <strong>Updated</strong> to see what changed. Passing checks tint a row green,
                    pending checks use the accent colour and failures show a cross. The repository
                    row counts pull requests with failing checks.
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
                <p>The sidebar collapses to give the review more room. Use the pinned tabs:</p>
                <ul>
                    <li>
                        <strong>Overview</strong> shows the description, reviewers, decisions and
                        checks, with failing and pending checks first.
                    </li>
                    <li>
                        <strong>Change</strong> appears when the pull request touches an OpenSpec
                        change, including one moved into the archive. Read its proposal, design,
                        tasks and spec deltas at the head commit without checking out the branch.
                        Follow a document to its diff in Files.
                    </li>
                    <li>
                        <strong>Discussion</strong> puts the newest activity first. Reply to a
                        thread, jump to its lines or resolve it here. You can also add a general
                        comment, edit or delete your own, and resolve general comments on BitBucket.
                    </li>
                    <li>
                        <strong>Files</strong> shows one diff at a time with a file tree beside it.
                    </li>
                    <li>
                        {SHOW_SOURCE_BUILD_NOTES && <strong>Source builds only: </strong>}
                        The <strong>Tasks</strong> tab follows Files when the pull request includes
                        an OpenSpec change&rsquo;s <code>tasks.md</code> without deleting it. Check
                        completion by group or open the full document in Change.
                    </li>
                </ul>
                <p>
                    The header summarises reviews, checks and unresolved discussions. Use it to
                    refresh, open the provider page or copy the branch name. With{' '}
                    <a href="/docs/commit-graph#commits">Commit history</a> on, the right rail
                    lists this pull request&rsquo;s commits. Reopening restores your tab and file.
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
                    Turn on <strong>Wrap lines</strong> for long lines. Changed words are
                    highlighted. Expand a gap to read up to 20 more lines above or below a hunk.
                </p>
                <p>
                    The file tree has a path search and one filter — All, Unreviewed, Changed since
                    review, Has discussion or Skipped. Which filter a pull request starts on is a
                    setting; a filter you pick in a view holds for that view. Each row shows the
                    file&rsquo;s change status and a review-state icon, and the tree can be resized
                    by dragging its edge.
                </p>
                <p>
                    Files marked <code>linguist-generated</code> in <code>.gitattributes</code>
                    start collapsed and still count towards progress. Two settings shape the tree:
                </p>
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
                        under its name, below the ungrouped files. Reorder groups in Settings;
                        the first matching group wins. Filters preserve the groups.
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
                    the push left alone stays viewed. Choose <strong>Changed since review</strong>
                    to see just those files. Previous and Next step through unreviewed files.
                    On narrow screens these controls and Viewed move to the bottom.
                </p>
                <p>
                    With Files shown, <code>j</code> and <code>k</code> step to the next and
                    previous unreviewed file, <code>v</code> marks the selected file viewed and
                    moves on. Use <code>n</code> and <code>p</code> for the next and previous
                    unresolved threads, or <code>?</code> for the full list of shortcuts.
                </p>
                <Note>
                    Already marked files Viewed on GitHub? Files offers to import those marks.
                    Progress stays on this machine. SpecForge never writes it back to GitHub or
                    BitBucket.
                </Note>
            </DocsSection>

            <DocsSection id="reviewing" heading="Commenting and reviewing">
                <p>
                    <strong>Each comment or reply posts immediately when you submit it.</strong>{' '}
                    The author can read it before you decide whether to approve. If the provider
                    refuses a comment, the editor keeps your text.
                </p>
                <p>
                    In Files, use the comment control beside a line. Drag across line controls
                    or Shift-click a second line in the same hunk to select a range. On touch
                    screens use <strong>From line</strong>. With a keyboard, Tab into the diff,
                    move with the arrow keys and press Enter to comment.
                </p>
                <p>
                    Write in Markdown. A fenced <code>suggestion</code> block in a review thread
                    displays as a small diff. When the original lines are unavailable, you see
                    just the proposed lines.
                </p>
                <p>
                    On a pull request awaiting your review, choose <strong>Review</strong> in the
                    tab bar to send a separate decision: <strong>Approve</strong> or{' '}
                    <strong>Request changes</strong>. GitHub accepts an optional note for approval
                    and requires one for requested changes. BitBucket sends the decision alone.
                    To leave feedback without a decision, comment in Discussion.
                </p>
            </DocsSection>

            <DocsSection id="immediate" heading="Threads, merging and closing">
                <p>
                    Approving a pull request leaves it open. Use separate controls to:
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
                        through Tailscale Serve — can act as the configured account. See{' '}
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
                    Credentials entered in Settings live in the operating system&rsquo;s credential
                    store. Provider requests go directly to the API by default. You can opt into
                    the environment&rsquo;s proxy in <a href="/docs/settings#integrations">Settings</a>.
                </p>
            </DocsSection>
        </DocsLayout>
    );
}
