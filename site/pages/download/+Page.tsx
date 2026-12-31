import { PrimaryDownload } from '../../src/components/PrimaryDownload';
import {
    DOWNLOAD_GROUPS,
    LATEST_RELEASE_URL,
    MACOS_BUILDS_SIGNED,
    NPM_PACKAGE,
    NPM_PACKAGE_URL,
    RELEASE_URL,
    RELEASE_VERSION,
    assetUrl,
} from '../../src/site-config';

/**
 * Every way to get SpecForge, on one page.
 *
 * This is the block that used to close the landing page. It became a route
 * because it was a third of that page's length and the header's Download link
 * had to be an in-page anchor on one route and a cross-page link on every other.
 *
 * The order is the order of effort: the one-click download for the visitor's own
 * platform, the one-command npm route, then the full list for everyone who wants
 * a different binary. `#downloads` wraps the whole block, so "the download block"
 * means the same element here that it meant on the landing page.
 */
export default function Download() {
    return (
        <div id="downloads" className="download-page">
            <section className="site-shell download-lead">
                <div>
                    <p className="step-label">Release {RELEASE_VERSION}</p>
                    <h1>Download SpecForge</h1>
                    <p className="download-intro">
                        Free and MIT licensed, for macOS, Windows and Linux. SpecForge is in early,
                        active development (v0.x): expect it to change between releases.
                    </p>
                    <div className="download-lead-actions">
                        <PrimaryDownload />
                        <p className="download-lead-links">
                            <a className="text-link" href={RELEASE_URL}>
                                Release notes
                            </a>
                            <a className="text-link" href={LATEST_RELEASE_URL}>
                                All releases
                            </a>
                        </p>
                    </div>
                </div>

                <article className="npm-quickstart">
                    <h2>No download: run it from npm</h2>
                    <pre>
                        <code>npx {NPM_PACKAGE}</code>
                    </pre>
                    <p>
                        Starts the browser interface on <code>http://127.0.0.1:4317</code>. Open
                        it, then add the workspace&rsquo;s host path in Settings. The package
                        fetches only the binary for your platform, with no archive to extract, no
                        install script and no quarantine flag. Requires Node 18 or later.
                    </p>
                    <a className="text-link" href={NPM_PACKAGE_URL}>
                        View the package on npm
                    </a>
                </article>
            </section>

            <section className="site-shell download-list" aria-label="Every binary in this release">
                {DOWNLOAD_GROUPS.map(group => (
                    <section className="download-group" key={group.id}>
                        <div className="download-group-head">
                            <h2>{group.title}</h2>
                            <p>{group.blurb}</p>
                        </div>
                        <ul>
                            {group.items.map(item => (
                                <li key={item.file}>
                                    <a className="btn-download-row" href={assetUrl(item.file)}>
                                        <span className="download-row-os">{item.label}</span>
                                        <span className="download-row-detail">{item.detail}</span>
                                        <code className="download-row-file">{item.file}</code>
                                    </a>
                                </li>
                            ))}
                        </ul>
                    </section>
                ))}
            </section>

            <section className="site-shell download-notes">
                <div>
                    <h2>
                        {MACOS_BUILDS_SIGNED
                            ? 'Windows downloads are unsigned'
                            : 'Downloaded releases are unsigned'}
                    </h2>
                    <p>
                        {MACOS_BUILDS_SIGNED
                            ? 'macOS downloads are signed and notarised. Windows SmartScreen may warn on first launch.'
                            : 'macOS Gatekeeper and Windows SmartScreen may warn on first launch.'}{' '}
                        <a href="/docs/troubleshooting">Troubleshooting</a> gives the exact steps
                        for each platform. The npm route above avoids the prompt altogether.
                    </p>
                </div>
                <div>
                    <h2>Keep the web server private</h2>
                    <p>
                        Leave <code>specforge-serve</code> on loopback, or reach it through an SSH
                        tunnel or Tailscale Serve. A direct <code>--bind 0.0.0.0</code> is
                        unauthenticated and belongs only on a network you trust.{' '}
                        <a href="/docs/web-ui">Read the remote-access guide</a>.
                    </p>
                </div>
            </section>
        </div>
    );
}
