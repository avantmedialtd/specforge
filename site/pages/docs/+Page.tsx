import { DocsLayout, DocsSection, Note } from '../../src/components/DocsLayout';
import { DOCS_NAV, MACOS_BUILDS_SIGNED, NPM_PACKAGE, OPENSPEC_URL } from '../../src/site-config';

export default function DocsIndex() {
    return (
        <DocsLayout
            title="Getting started"
            intro="SpecForge follows every change in flight across the workspaces you register, from proposal to pull request, in a desktop app, a terminal or a browser. Setup is four steps."
            currentPath="/docs"
        >
            {/* The map of the documentation: every other page, with what it
                covers. Read from `DOCS_NAV`, so it cannot fall behind the sidebar. */}
            <ul className="docs-map" aria-label="Documentation pages">
                {DOCS_NAV.filter(item => item.href !== '/docs').map(item => (
                    <li key={item.href}>
                        <a href={item.href}>
                            <strong>{item.label}</strong>
                            <span>{item.description}</span>
                        </a>
                    </li>
                ))}
            </ul>

            <DocsSection id="install" heading="1. Install">
                <p>
                    Get the build for your platform from the{' '}
                    <a href="/download">download page</a>.{' '}
                    {MACOS_BUILDS_SIGNED
                        ? 'macOS builds are signed and notarised. Windows builds are unsigned, so the first launch there needs one extra click'
                        : 'Releases are unsigned, so the first launch takes an extra step or two'}{' '}
                    — see{' '}
                    <a href="/docs/troubleshooting">Troubleshooting</a> for the exact path on each
                    operating system.
                </p>
                <p>
                    Working in a browser instead, or setting up a machine with no display? The web
                    UI runs straight from npm — <code>npx {NPM_PACKAGE}</code> — with no download
                    and no unsigned-binary prompt to clear. See{' '}
                    <a href="/docs/web-ui#install">Getting specforge-serve</a>.
                </p>
            </DocsSection>

            <DocsSection id="launch" heading="2. Launch it">
                <p>
                    On macOS, Windows and Linux, the active-change count appears in your menu
                    bar, system tray or status area. There is no Dock-only window to hunt for.
                    Click that icon to open the main window.
                </p>
                <Note>
                    Closing the window only hides it — the app keeps running so the count stays
                    current. Quit for real from the <strong>Quit SpecForge</strong> menu item, or
                    with ⌘-Q.
                </Note>
            </DocsSection>

            <DocsSection id="add-workspace" heading="3. Add a workspace">
                <p>
                    Open <strong>Settings</strong> — the gear in the sidebar footer — and choose{' '}
                    <strong>+ Add workspace</strong>. Pick any folder containing an{' '}
                    <code>openspec/</code> directory, or any git repository. A folder that is
                    neither is rejected as{' '}
                    <em>&ldquo;neither an OpenSpec workspace nor a git repository&rdquo;</em>.
                </p>
                <p>
                    If the folder is a git repository, SpecForge discovers the repository&rsquo;s
                    other worktrees automatically — you register the repository once, not each
                    worktree. See <a href="/docs/workspaces">Workspaces</a>.
                </p>
            </DocsSection>

            <DocsSection id="read-the-badge" heading="4. Read the badge">
                <p>
                    The badge counts open changes across every enabled workspace. A change being
                    worked on in several git worktrees counts once, not once per worktree. At zero,
                    the badge is hidden entirely, so a number always means something is open.
                </p>
                <p>
                    Where that count appears depends on the platform. On macOS it is drawn as a
                    digit beside the menu-bar icon, and mirrored on the Dock tile. On Windows and
                    Linux the tray icon switches between its idle and active marks, and the count
                    itself lives in the icon&rsquo;s tooltip — hover to read it.
                </p>
            </DocsSection>

            <DocsSection id="dashboard" heading="First look: the Dashboard">
                <p>
                    Clicking that icon opens onto the <a href="/docs/dashboard">Dashboard</a> —
                    what shipped today, what is in flight, and a live graph of today&rsquo;s commits
                    — with the change browser one click away in the tree on the left. Connect{' '}
                    <a href="/docs/pull-requests#setup">GitHub or BitBucket</a> to see review
                    requests and updates here too.
                </p>
            </DocsSection>

            <DocsSection id="format" heading="The format it reads">
                <p>
                    SpecForge reads <a href={OPENSPEC_URL}>OpenSpec</a> workspaces. It renders what
                    is on disk and never writes to your projects. Settings, activity and review
                    progress live outside your workspaces. When you submit a{' '}
                    <a href="/docs/pull-requests#reviewing">comment or reply</a> in the desktop
                    app or local browser, it goes straight to the provider.
                </p>
            </DocsSection>
        </DocsLayout>
    );
}
