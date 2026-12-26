import { DocsLayout, DocsSection, Note } from '../../../src/components/DocsLayout';

export default function CommitGraph() {
    return (
        <DocsLayout
            title="Reading the commit graph"
            intro="Turn on Commit history in Settings ▸ Layout. The right-hand rail shows the repository graph beside a local change and the branch’s commits beside a pull request."
            currentPath="/docs/commit-graph"
        >
            <DocsSection id="lanes" heading="Lanes and topology">
                <p>
                    Each commit sits in a lane, and lanes track branches as they diverge and rejoin.
                    Branch points and merge commits are drawn as they actually happened, so a merge
                    reads as two lanes converging rather than as a flat list with a label.
                </p>
                <p>
                    Because the graph is built from <code>git log --all</code>, it shows every ref
                    in the repository — not only the branch you happen to have checked out.
                </p>
            </DocsSection>

            <DocsSection id="decorations" heading="Ref decorations">
                <p>
                    Commits carrying refs — branch heads, tags — are decorated with them, so you can
                    locate a branch tip in the graph without reading hashes.
                </p>
            </DocsSection>

            <DocsSection id="day-bands" heading="Day bands">
                <p>
                    Commits are grouped into day bands, labelled <em>Today</em>, <em>Yesterday</em>,
                    then weekday names for the rest of the week, then absolute dates further back.
                </p>
                <p>
                    Read cadence down the page rather than across. A day with many commits is a
                    taller run of rows — one row per commit, beneath a label of fixed height. Width
                    belongs to branch topology, not volume: it tracks how many lanes are alive at
                    that point in the history.
                </p>
                <p>
                    A day with no commits produces no band at all. Separators are drawn only above
                    the first commit of a day, so quiet stretches are skipped rather than left as a
                    gap — six silent months and six consecutive daily commits look the same here.
                    The Dashboard&rsquo;s <a href="/docs/dashboard">contribution heatmap</a> is
                    where absence is meant to show.
                </p>
            </DocsSection>

            <DocsSection id="commits" heading="Opening a commit">
                <p>
                    Click a commit in the graph to see its files and diffs. Switch between
                    Unified and Side by side, wrap long lines or reveal more context above and
                    below a hunk. Highlights within a line show exactly which words changed.
                </p>
                <p>
                    Open a <a href="/docs/pull-requests#view">pull request</a> and the rail
                    switches to its commits, newest first. Look for the new commits since
                    your last viewed mark.
                </p>
            </DocsSection>

            <DocsSection id="live" heading="It updates itself">
                <p>
                    The graph is driven by the same filesystem watcher as the rest of the app.
                    Commit something in your editor and the graph updates. To rescan the{' '}
                    <a href="/docs/workspaces#file-browser">repository file browser</a>, use
                    its Refresh button.
                </p>
                <Note>
                    Reading the graph is all it does. SpecForge never checks out, commits, rebases
                    or otherwise changes your local repository — see{' '}
                    <a href="/#boundaries">its boundaries</a> on the home page. Merging a pull
                    request happens at the provider, and only when you ask: see{' '}
                    <a href="/docs/pull-requests#immediate">Pull requests</a>.
                </Note>
            </DocsSection>
        </DocsLayout>
    );
}
