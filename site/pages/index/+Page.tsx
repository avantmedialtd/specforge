import type { ReactNode } from 'react';
import { JsonLd } from '../../src/components/JsonLd';
import { PrimaryDownload } from '../../src/components/PrimaryDownload';
import { Shot } from '../../src/components/Shot';
import { ThemeGallery } from '../../src/components/ThemeGallery';
import {
    NPM_PACKAGE,
    OPENSPEC_URL,
    RELEASE_URL,
    RELEASE_VERSION,
    REPO_URL,
    SHOTS,
    SITE_URL,
    STUDIO_URL,
    type ShotSource,
} from '../../src/site-config';

/**
 * The product itself, as structured data. Every field is checkable against the
 * public repository. There is deliberately no rating or user count for the site
 * to invent; the version is the one the download block advertises, so the two
 * cannot disagree.
 */
const softwareJsonLd = {
    '@context': 'https://schema.org',
    '@type': 'SoftwareApplication',
    name: 'SpecForge',
    applicationCategory: 'DeveloperApplication',
    operatingSystem: 'macOS 11.0+, Windows, Linux',
    softwareVersion: RELEASE_VERSION,
    url: SITE_URL,
    downloadUrl: RELEASE_URL,
    softwareHelp: `${SITE_URL}/docs`,
    codeRepository: REPO_URL,
    license: 'https://opensource.org/licenses/MIT',
    isAccessibleForFree: true,
    offers: {
        '@type': 'Offer',
        price: '0',
        priceCurrency: 'GBP',
    },
    author: {
        '@type': 'Organization',
        name: 'Avant Media',
        url: STUDIO_URL,
    },
};

/**
 * One step of the change's journey: a numbered label, a claim, two sentences and
 * a capture that shows the claim rather than restating it.
 *
 * The capture is the section. The copy is held to a heading and one paragraph so
 * that it reads as a caption to the picture, which is the reverse of the page
 * this replaced, where one small capture illustrated five sections of prose.
 */
function Feature({
    id,
    label,
    heading,
    shot,
    tinted = false,
    children,
}: {
    id: string;
    label: string;
    heading: string;
    shot: ShotSource;
    tinted?: boolean;
    children: ReactNode;
}) {
    return (
        <section id={id} className={tinted ? 'feature feature-tinted' : 'feature'}>
            <div className="site-shell">
                <div className="feature-head">
                    <div>
                        <p className="step-label">{label}</p>
                        <h2>{heading}</h2>
                    </div>
                    <p className="feature-copy">{children}</p>
                </div>
                <Shot source={shot} />
            </div>
        </section>
    );
}

export default function Home() {
    return (
        <>
            <JsonLd data={softwareJsonLd} />

            <section className="hero">
                <div className="site-shell">
                    <div className="hero-copy">
                        <p className="hero-kicker">Built for agentic development</p>
                        <h1>
                            <span>See what your agents are building.</span>{' '}
                            <span>Review it before it merges.</span>
                        </h1>
                        <p className="hero-summary">
                            Follow a change from proposal to pull request across your repositories
                            and worktrees. Read the spec beside the diff, see which reviews need
                            you and pick up where you left off after a push. SpecForge supports{' '}
                            <a href={OPENSPEC_URL}>OpenSpec</a> today.
                        </p>

                        <div className="hero-actions">
                            <PrimaryDownload />
                            <div className="hero-npm" aria-label="Run SpecForge in a local browser">
                                <span>or run it now</span>
                                <code>npx {NPM_PACKAGE}</code>
                            </div>
                        </div>
                        <p className="hero-meta">
                            Free and MIT licensed · runs on your machine · version{' '}
                            {RELEASE_VERSION} ·{' '}
                            <a className="text-link" href="/download">
                                every platform and binary
                            </a>
                        </p>
                    </div>

                    <Shot source={SHOTS.hero} eager className="hero-shot" />
                </div>
            </section>

            <Feature
                id="read"
                label="See what is being built · 1"
                heading="Follow the plan, task by task."
                shot={SHOTS.read}
                tinted
            >
                Open a change to read its proposal, design, specs and tasks. Diagrams, maths and
                code render in place. As your agent ticks off tasks, the progress meter moves.
                Working on two approaches? Switch worktrees in the change header to compare them.
            </Feature>

            <Feature
                id="track"
                label="See what is being built · 2"
                heading="See what needs your attention."
                shot={SHOTS.track}
            >
                The Dashboard shows what shipped today and what&rsquo;s still in flight. Connect
                GitHub or BitBucket and{' '}
                <a className="text-link" href="/docs/dashboard#queue">Waiting on you</a>{' '}
                brings review requests, requested changes and failing checks together. Open any
                row to go straight to the pull request.
            </Feature>

            <Feature
                id="trace"
                label="Review the work · 1"
                heading="Trace a change through its commits."
                shot={SHOTS.trace}
                tinted
            >
                Choose a commit in the graph to see which files changed. Read the diff side by
                side or in one column. SpecForge highlights the words that changed, and you can
                expand the lines above and below an edit to see how it fits.
            </Feature>

            <Feature
                id="review"
                label="Review the work · 2"
                heading="Check the code against the spec."
                shot={SHOTS.review}
            >
                Open the Change tab on a pull request to read the OpenSpec documents at that
                commit, even without a local checkout. Jump to the diff and mark files and hunks
                as viewed. After a push,{' '}
                <a className="text-link" href="/docs/pull-requests#progress">show only what changed</a>{' '}
                since your last pass.
            </Feature>

            <section id="themes" className="feature feature-tinted">
                <div className="site-shell">
                    <div className="feature-head">
                        <div>
                            <p className="step-label">Themes</p>
                            <h2>Six themes, each with a light and a dark scheme.</h2>
                        </div>
                        <p className="feature-copy">
                            You will have this open all day, so it should look the way you like. A
                            theme changes the typeface, the corner shapes and the density as well
                            as the colours. Click one to see the same task list in it.
                        </p>
                    </div>
                    <ThemeGallery />
                </div>
            </section>

            <section id="surfaces" className="band">
                <div className="site-shell">
                    <h2 className="band-heading">
                        Run it as a desktop app, in a browser or in a terminal.
                    </h2>
                    <div className="surface-grid">
                        <article>
                            <h3>Desktop</h3>
                            <p>
                                A native window with everything on this page. Close it and the
                                open-change count stays in your menu bar, system tray or status
                                area.
                            </p>
                            <p className="surface-meta">macOS 11.0+ · Windows x64 · Linux x64</p>
                            <a className="text-link" href="/download">
                                Download the desktop app
                            </a>
                        </article>
                        <article>
                            <h3>Browser</h3>
                            <p>
                                The same interface served on localhost by one npm command, with
                                no installer to run. It also works on a headless machine, through an
                                SSH tunnel or Tailscale Serve.
                            </p>
                            <p className="surface-meta">
                                <code>npx {NPM_PACKAGE}</code>
                            </p>
                            <a className="text-link" href="/docs/web-ui">
                                Read the web UI guide
                            </a>
                        </article>
                        <article>
                            <h3>Terminal</h3>
                            <p>
                                A TUI for when you are in SSH or tmux anyway. It also prints a
                                one-shot status for scripts and a compact line you can put in your
                                shell prompt.
                            </p>
                            <p className="surface-meta">
                                <code>specforge-tui --status</code>
                            </p>
                            <a className="text-link" href="/docs/terminal-ui">
                                Read the terminal UI guide
                            </a>
                        </article>
                    </div>
                </div>
            </section>

            <section id="boundaries" className="band band-tinted">
                <div className="site-shell boundary-layout">
                    <div className="boundary-intro">
                        <h2 className="band-heading">
                            What it does with your repositories.
                        </h2>
                        <p>
                            SpecForge runs on your machine. You can follow local changes without
                            a SpecForge account or a connection to a hosting provider. Its
                            boundaries are design choices.
                        </p>
                    </div>
                    <dl className="boundary-list">
                        <div>
                            <dt>Reads locally</dt>
                            <dd>
                                OpenSpec&rsquo;s <code>openspec/</code> tree, Markdown artefacts,
                                task state, Git worktrees and repository history.
                            </dd>
                        </div>
                        <div>
                            <dt>Never changes your work</dt>
                            <dd>
                                It never edits a spec, toggles a task checkbox or archives a
                                change, and it never changes local work or git state: no checkout,
                                no commit, no rebase, no reset.
                            </dd>
                        </div>
                        <div>
                            <dt>Acts on a pull request only on request</dt>
                            <dd>
                                The desktop app and the browser on localhost send each comment
                                or reply as soon as you submit it. Approving or requesting changes
                                is a separate action. Both interfaces merge or close a pull
                                request only when you ask, after one more
                                confirmation. Nothing is merged, closed or posted by itself, and
                                the terminal never sends anything to a pull-request provider.
                            </dd>
                        </div>
                        <div>
                            <dt>Keeps access narrow</dt>
                            <dd>
                                GitHub and BitBucket access stays off until you configure it, and a
                                web server published on a network address offers no review actions.
                                SpecForge keeps your settings, history and review progress outside
                                your projects.
                            </dd>
                        </div>
                    </dl>
                </div>
            </section>

            <section id="get-started" className="band closing">
                <div className="site-shell">
                    <h2>Try it on a repository you already have.</h2>
                    <p className="closing-copy">
                        Download the app or run the npm command. In Settings, add any Git
                        repository or a folder containing <code>openspec/</code>. Connect GitHub
                        or BitBucket when you want to review pull requests.
                    </p>
                    <div className="closing-actions">
                        <PrimaryDownload />
                        <a className="btn-secondary" href="/download">
                            All downloads
                        </a>
                        <a className="btn-secondary" href="/docs">
                            Read the docs
                        </a>
                    </div>
                </div>
            </section>
        </>
    );
}
