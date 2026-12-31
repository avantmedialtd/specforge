import { DocsLayout, DocsSection, Note } from '../../../src/components/DocsLayout';
import { FIRST_SIGNED_RELEASE, MACOS_BUILDS_SIGNED } from '../../../src/site-config';

const FIRST_LAUNCH = MACOS_BUILDS_SIGNED
    ? 'macOS releases are signed and notarised. Windows releases are unsigned, so Windows asks a question the first time you run one. Here is the answer, and the steps for older macOS releases'
    : 'SpecForge releases are unsigned, so every operating system asks a question the first time you run one. Here is the answer on each';

export default function Troubleshooting() {
    return (
        <DocsLayout
            title="Troubleshooting"
            intro={`${FIRST_LAUNCH} — plus the other things that most often need explaining: WSL2 latency, specforge-serve exposure, and workspace validation.`}
            currentPath="/docs/troubleshooting"
        >
            <DocsSection id="macos" heading="macOS — Gatekeeper">
                {MACOS_BUILDS_SIGNED && (
                    <p>
                        Releases from v{FIRST_SIGNED_RELEASE} are signed and notarised, and need
                        none of this. The steps below are for earlier releases.
                    </p>
                )}
                <p>
                    Gatekeeper blocks the first launch. macOS remembers your decision, so this is a
                    one-time step:
                </p>
                <ul>
                    <li>
                        <strong>macOS 15 and later</strong> — try to open the app once and dismiss
                        the warning. Then open{' '}
                        <strong>System Settings ▸ Privacy &amp; Security</strong>, scroll to
                        Security and choose <strong>Open Anyway</strong>.
                    </li>
                    <li>
                        <strong>Before macOS 15</strong> — <strong>right-click</strong> the app,
                        choose <strong>Open</strong>, then confirm in the dialog.
                    </li>
                </ul>
                <p>
                    If you are not offered that choice — some managed Macs suppress it — clear the
                    quarantine flag from the installed app instead, which has the same effect:
                </p>
                <pre>
                    <code>xattr -dr com.apple.quarantine /Applications/SpecForge.app</code>
                </pre>
            </DocsSection>

            <DocsSection id="macos-binaries" heading="macOS — the standalone binaries">
                {MACOS_BUILDS_SIGNED && (
                    <p>
                        These are signed and notarised too, from v{FIRST_SIGNED_RELEASE}. Run them
                        from a terminal rather than the Finder. The first launch may need a network
                        connection. The step below is for earlier releases.
                    </p>
                )}
                <p>
                    The terminal UI and the headless server ship as command-line binaries, run from
                    a terminal. Clear the quarantine flag before the first run:
                </p>
                <pre>
                    <code>{`xattr -dr com.apple.quarantine specforge-tui
xattr -dr com.apple.quarantine specforge-serve`}</code>
                </pre>
                <Note>
                    Installing the server from npm skips this entirely — a package manager does not
                    set the quarantine attribute on what it unpacks, so there is nothing to clear.
                    See <a href="/docs/web-ui#install">Getting specforge-serve</a>.
                </Note>
            </DocsSection>

            <DocsSection id="windows" heading="Windows — SmartScreen">
                <p>
                    SmartScreen may warn that the publisher is unrecognised. Choose{' '}
                    <strong>More info</strong>, then <strong>Run anyway</strong>.
                </p>
            </DocsSection>

            <DocsSection id="webview2" heading="Windows — WebView2 on older machines">
                <p>
                    The single-file <strong>portable</strong> <code>.exe</code> relies on the system{' '}
                    <strong>WebView2 runtime</strong>. It is preinstalled on current Windows; on an
                    older machine you may need to install it manually.
                </p>
                <Note>
                    The <strong>NSIS installer</strong> handles WebView2 for you. If you would
                    rather not think about it, use the installer rather than the portable build.
                </Note>
            </DocsSection>

            <DocsSection id="linux" heading="Linux — .deb and .AppImage">
                <p>
                    Install the <code>.deb</code> with your package manager. For the{' '}
                    <code>.AppImage</code>, make it executable and run it:
                </p>
                <pre>
                    <code>{`chmod +x SpecForge_*.AppImage
./SpecForge_*.AppImage`}</code>
                </pre>
            </DocsSection>

            <DocsSection id="wsl" heading="Windows — workspaces inside WSL2">
                <p>
                    A workspace living in the WSL2 filesystem is supported, but the{' '}
                    <code>\\wsl.localhost</code> share reports no filesystem events, so updates
                    arrive on a periodic re-scan rather than instantly. If changes seem slow to
                    appear, that is the scan interval — tune it in{' '}
                    <a href="/docs/settings#wsl">Settings ▸ WSL workspaces</a>, and see{' '}
                    <a href="/docs/workspaces#wsl">Workspaces ▸ WSL2</a> for how git is handled.
                </p>
            </DocsSection>

            <DocsSection id="serve" heading="specforge-serve is unauthenticated">
                <p>
                    <code>specforge-serve</code> binds <code>127.0.0.1:4317</code> by default, which
                    is reachable only from that machine. Passing <code>--bind 0.0.0.0</code> (or
                    another interface address) publishes it on the network{' '}
                    <strong>without authentication</strong> — only do that on a network you trust.
                    Run <code>specforge-serve --help</code> for the full flag and
                    environment-variable reference, and see{' '}
                    <a href="/docs/web-ui">Web UI &amp; remote access</a> for the safe remote
                    routes.
                </p>
            </DocsSection>

            <DocsSection
                id="not-a-workspace"
                heading="“Neither an OpenSpec workspace nor a git repository”"
            >
                <p>
                    The full message reads{' '}
                    <em>
                        &ldquo;neither an OpenSpec workspace nor a git repository (no openspec/
                        subdirectory, and not inside a git working tree)&rdquo;
                    </em>
                    , and it means what it says: a folder is accepted if it contains an{' '}
                    <code>openspec/</code> directory or lies inside a git working tree. Point
                    SpecForge at the repository root rather than at <code>openspec/</code> itself,
                    and remember that a repository&rsquo;s worktrees are discovered automatically —
                    you do not add them separately. See <a href="/docs/workspaces">Workspaces</a>.
                </p>
                <p>
                    A git repository is rejected the same way when the <code>git</code> binary
                    cannot be run, because then SpecForge cannot tell it is one. Only a folder with
                    its own <code>openspec/</code> is accepted without git.
                </p>
            </DocsSection>
        </DocsLayout>
    );
}
