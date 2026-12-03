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
                        <p className="hero-kicker">Free, MIT licensed, runs on your machine</p>
                        <h1>See the whole change, from proposal to pull request.</h1>
                        <p className="hero-summary">
                            SpecForge supports <a href={OPENSPEC_URL}>OpenSpec</a> today. It opens
                            each change beside the commits that built it and the pull request it
                            became, across every repository and worktree you register. Nothing to
                            import, nothing to sync.
                        </p>

                        <div className="hero-actions">
                            <PrimaryDownload />
                            <div className="hero-npm" aria-label="Run SpecForge in a local browser">
                                <span>or run it now</span>
                                <code>npx {NPM_PACKAGE}</code>
                            </div>
                        </div>
                        <p className="hero-meta">
                            Version {RELEASE_VERSION} ·{' '}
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
                label="01 Read"
                heading="Specs that read like documents, not files."
                shot={SHOTS.read}
                tinted
            >
                The proposal, design, tasks and capability specs sit one tab apart, with
                highlighted code, Mermaid diagrams and maths rendered in place. Where a change
                lives in several worktrees, each copy is one click away.
            </Feature>

            <Feature
                id="trace"
                label="02 Trace"
                heading="Check the work against Git."
                shot={SHOTS.trace}
            >
                The repository-wide commit graph sits beside every change. Open any commit for its
                files and its diff, unified or side by side, without leaving the change you are
                reading.
            </Feature>

            <Feature
                id="review"
                label="03 Review"
                heading="Review the pull request next to its spec."
                shot={SHOTS.review}
                tinted
            >
                GitHub and BitBucket pull requests open in the same window, linked to the worktree
                they came from. SpecForge keeps track of the files and hunks you have viewed, and
                posts your review once you confirm it.
            </Feature>

            <Feature
                id="track"
                label="04 Track"
                heading="Know where every repository stands."
                shot={SHOTS.track}
            >
                The Dashboard gathers what shipped, what is in flight and today&rsquo;s commits
                across every workspace you register. A change being worked on in several worktrees
                counts once.
            </Feature>

            <section id="themes" className="feature feature-tinted">
                <div className="site-shell">
                    <div className="feature-head">
                        <div>
                            <p className="step-label">Make it yours</p>
                            <h2>Six themes, each in light and dark.</h2>
                        </div>
                        <p className="feature-copy">
                            A theme sets the typeface, the shapes and the density as well as the
                            colours. Choose one to see the same task list in it.
                        </p>
                    </div>
                    <ThemeGallery />
                </div>
            </section>

            <section id="surfaces" className="band">
                <div className="site-shell">
                    <h2 className="band-heading">One core, three ways to run it.</h2>
                    <div className="surface-grid">
                        <article>
                            <h3>Desktop</h3>
                            <p>
                                The full interface in a native window. The active-change count
                                stays in your menu bar, system tray or status area while the window
                                is out of the way.
                            </p>
                            <p className="surface-meta">macOS 11.0+ · Windows x64 · Linux x64</p>
                            <a className="text-link" href="/download">
                                Download the desktop app
                            </a>
                        </article>
                        <article>
                            <h3>Browser</h3>
                            <p>
                                The same interface from one npm command: on localhost, on a
                                headless machine, or through an SSH tunnel or Tailscale Serve.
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
                                A full terminal interface for SSH and tmux, a one-shot status for
                                scripts, and a compact line for your prompt.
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
                            It reads your work. It acts only when you say so.
                        </h2>
                        <p>
                            SpecForge reads the specs and Git state on the machine where it runs.
                            There is no hosted workspace to sync and no second place to edit the
                            work. Its boundaries are design choices.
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
                                The desktop app and the browser skin can post a pull-request
                                review, and only after you explicitly confirm the exact draft. They
                                merge or close a pull request only when you ask, after one more
                                confirmation. Nothing is merged, closed or posted by itself, and
                                the terminal never sends anything to a provider.
                            </dd>
                        </div>
                        <div>
                            <dt>Keeps access narrow</dt>
                            <dd>
                                GitHub and BitBucket access stays off until you configure it, and a
                                web server published on a network address offers no review actions.
                                SpecForge writes only its own settings and history, outside your
                                projects.
                            </dd>
                        </div>
                    </dl>
                </div>
            </section>

            <section id="get-started" className="band closing">
                <div className="site-shell">
                    <h2>Open your first workspace.</h2>
                    <p className="closing-copy">
                        SpecForge is free, MIT licensed and in early, active development (v0.x).
                        Download the desktop app, or run the browser interface with one command.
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
