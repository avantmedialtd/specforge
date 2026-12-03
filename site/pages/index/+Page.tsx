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
                            Agents write code faster than you can read it. That leaves two hard
                            problems: knowing what is being built, and reviewing the result.
                            SpecForge renders the specs your agents work from so you can follow the
                            plan, and puts the commits and the pull request beside them so you can
                            check the work. SpecForge supports{' '}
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
                heading="Read the plan the agent is working from."
                shot={SHOTS.read}
                tinted
            >
                The proposal, design, tasks and specs an agent writes are tabs on one change,
                rendered with highlighted code, Mermaid diagrams and maths instead of raw
                Markdown. The task list fills in as the agent ticks tasks off. If the same change
                is checked out in several worktrees, you can switch between the copies.
            </Feature>

            <Feature
                id="track"
                label="See what is being built · 2"
                heading="Know what every agent has in flight."
                shot={SHOTS.track}
            >
                The Dashboard lists open changes, what shipped today and today&rsquo;s commits for
                every repository and worktree you have registered. The open-change count sits in
                your menu bar or tray, and a change checked out in several worktrees counts once.
            </Feature>

            <Feature
                id="trace"
                label="Review the work · 1"
                heading="Check what was actually committed."
                shot={SHOTS.trace}
                tinted
            >
                The repository&rsquo;s commit graph sits next to the change. Click a commit to get
                its files and its diff, unified or side by side, while the spec stays open. Handy
                when the task list says done and you would rather see for yourself.
            </Feature>

            <Feature
                id="review"
                label="Review the work · 2"
                heading="Review the pull request with the spec still open."
                shot={SHOTS.review}
            >
                GitHub and BitBucket pull requests show up under the branch they came from. Mark
                files and hunks as viewed, comment on lines, and submit the review when you are
                ready. After a push, only the files that changed are flagged again. Nothing is
                posted until you confirm it.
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
                            You are pointing this at your code, so here is what it touches. It
                            reads the specs and Git state on the machine it runs on. There is no
                            hosted copy and no account. None of this is a missing feature. Its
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
                    <h2>Try it on a repository you already have.</h2>
                    <p className="closing-copy">
                        It takes a minute: download it or run the npm command, then add a folder
                        with an <code>openspec/</code> directory. SpecForge is free and MIT
                        licensed. It is also in early, active development (v0.x), so expect it to
                        change between releases.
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
