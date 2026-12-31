/**
 * The origin this site is served from. Structured data needs absolute URLs, and
 * `render-config.ts` reads it so the canonical host is declared in one place.
 */
export const SITE_URL = 'https://specforge.avantmedia.uk';

/** The product repository. Every download and source link derives from this. */
export const REPO_URL = 'https://github.com/avantmedialtd/specforge';

/**
 * The release this site advertises.
 *
 * `/release` step 8 writes this into the same commit as `releases/<tag>.md`, so
 * the push that tags a release also matches `site.yml`'s `site/` path filter and
 * redeploys the site. It cannot be written by `scripts/bump-version.ts`: that
 * script tags a commit that already exists, so it runs *after* the commit this
 * constant has to be part of.
 *
 * `release.yml`'s `check-site-version` job asserts this equals the tag being
 * released, and runs before the platform builds — a forgotten bump fails in
 * seconds rather than after twenty minutes of building.
 *
 * Do not edit by hand outside a release.
 */
export const RELEASE_VERSION = '0.30.1';

/**
 * The first release whose macOS downloads are signed and notarised, as `x.y.z`,
 * or `null` while none is. `release.yml` and `/release` read it too, so keep it
 * on one line in this shape.
 */
export const FIRST_SIGNED_RELEASE: string | null = '1.0.0';

/** Splits `x.y.z` into numbers, rejecting anything else. */
function versionParts(version: string): number[] {
    if (!/^\d+\.\d+\.\d+$/.test(version)) {
        throw new Error(`"${version}" is not an x.y.z version.`);
    }
    return version.split('.').map(Number);
}

/**
 * Whether `version` is a signed release, given the first one that is. It takes
 * plain strings on purpose: comparing the constants directly stops compiling
 * when `/release` changes `RELEASE_VERSION`, whose type is its literal value.
 */
export function isSignedRelease(version: string, first: string | null): boolean {
    if (first === null) return false;
    const a = versionParts(version);
    const b = versionParts(first);
    const i = a.findIndex((part, index) => part !== b[index]);
    return i === -1 || a[i] > b[i];
}

/** Whether the advertised release's macOS downloads are signed and notarised. */
export const MACOS_BUILDS_SIGNED = isSignedRelease(RELEASE_VERSION, FIRST_SIGNED_RELEASE);

// Repository previews and the PR Tasks tab landed after the 0.30 release series.
export const SHOW_SOURCE_BUILD_NOTES = RELEASE_VERSION.startsWith('0.30.');

/** The git tag for {@link RELEASE_VERSION}. */
export const RELEASE_TAG = `v${RELEASE_VERSION}`;

/** The release page for any tag. The changelog links each earlier release here. */
export function releaseTagUrl(tag: string): string {
    return `${REPO_URL}/releases/tag/${tag}`;
}

/** The release page for the version this site advertises. */
export const RELEASE_URL = releaseTagUrl(RELEASE_TAG);

/**
 * The releases landing page. Still the right target for "every release" links
 * and for the no-JavaScript download fallback, which must resolve without
 * knowing the visitor's platform.
 */
export const LATEST_RELEASE_URL = `${REPO_URL}/releases/latest`;

/** A direct download URL for one asset of the advertised release. */
export function assetUrl(file: string): string {
    return `${REPO_URL}/releases/download/${RELEASE_TAG}/${file}`;
}

/** The three operating systems the desktop app ships bundles for. */
export type Platform = 'macos' | 'windows' | 'linux';

export interface DownloadItem {
    /** Asset filename within the release, version already substituted. */
    file: string;
    /** Which operating system this artefact is for. */
    label: string;
    /** Format and architecture, as the visitor needs to read it. */
    detail: string;
    /**
     * Set when this is the artefact to lead with for a detected platform. Only
     * the desktop bundles carry it — the terminal and server archives are
     * secondary routes, never the hero's primary control.
     */
    lead?: Platform;
}

export interface DownloadGroup {
    id: string;
    title: string;
    blurb: string;
    items: DownloadItem[];
}

/**
 * Every asset the release publishes, grouped as the download block renders them.
 * The filename patterns mirror `release.yml`'s bundle naming and the Downloads
 * footer in `.claude/commands/release.md`; the two are expected to move together.
 */
export const DOWNLOAD_GROUPS: DownloadGroup[] = [
    {
        id: 'desktop',
        title: 'Desktop app',
        blurb: 'Follow local changes, inspect commits and review pull requests in a native window.',
        items: [
            {
                file: `SpecForge_${RELEASE_VERSION}_universal.dmg`,
                label: 'macOS',
                detail: 'universal .dmg · macOS 11.0+',
                lead: 'macos',
            },
            {
                file: `SpecForge_${RELEASE_VERSION}_x64-setup.exe`,
                label: 'Windows',
                detail: 'NSIS installer · x64',
                lead: 'windows',
            },
            {
                file: `SpecForge_${RELEASE_VERSION}_x64-portable.exe`,
                label: 'Windows',
                detail: 'portable .exe · x64',
            },
            {
                file: `SpecForge_${RELEASE_VERSION}_amd64.deb`,
                label: 'Linux',
                detail: '.deb · x64',
                lead: 'linux',
            },
            {
                file: `SpecForge_${RELEASE_VERSION}_amd64.AppImage`,
                label: 'Linux',
                detail: '.AppImage · x64',
            },
        ],
    },
    {
        id: 'tui',
        title: 'Terminal UI',
        blurb: 'Interactive browser, one-shot --status and a compact --line for your prompt.',
        items: [
            {
                file: `specforge-tui_${RELEASE_VERSION}_macos-universal.tar.gz`,
                label: 'macOS',
                detail: 'universal · .tar.gz',
            },
            {
                file: `specforge-tui_${RELEASE_VERSION}_linux-x64.tar.gz`,
                label: 'Linux',
                detail: 'x64 · .tar.gz',
            },
            {
                file: `specforge-tui_${RELEASE_VERSION}_windows-x64.zip`,
                label: 'Windows',
                detail: 'x64 · .zip',
            },
        ],
    },
    {
        id: 'serve',
        title: 'Local web server',
        blurb: 'The browser UI on localhost, a headless machine, or through a tunnel.',
        items: [
            {
                file: `specforge-serve_${RELEASE_VERSION}_macos-universal.tar.gz`,
                label: 'macOS',
                detail: 'universal · .tar.gz',
            },
            {
                file: `specforge-serve_${RELEASE_VERSION}_linux-x64.tar.gz`,
                label: 'Linux',
                detail: 'x64 · .tar.gz',
            },
            {
                file: `specforge-serve_${RELEASE_VERSION}_linux-arm64.tar.gz`,
                label: 'Linux',
                detail: 'arm64 · .tar.gz',
            },
            {
                file: `specforge-serve_${RELEASE_VERSION}_windows-x64.zip`,
                label: 'Windows',
                detail: 'x64 · .zip',
            },
        ],
    },
];

/** The desktop bundle to lead with once a platform has been detected. */
export const LEAD_DOWNLOADS: Record<Platform, DownloadItem> = Object.fromEntries(
    DOWNLOAD_GROUPS[0].items.filter(i => i.lead).map(i => [i.lead as Platform, i]),
) as Record<Platform, DownloadItem>;

/** How each platform is named in the primary control's label. */
export const PLATFORM_NAMES: Record<Platform, string> = {
    macos: 'macOS',
    windows: 'Windows',
    linux: 'Linux',
};

/** The studio that builds SpecForge, and its booking page. */
export const STUDIO_URL = 'https://www.avantmedia.uk';
export const BOOKING_URL = 'https://cal.eu/istvan';

/** The OpenSpec format SpecForge reads. */
export const OPENSPEC_URL = 'https://github.com/Fission-AI/OpenSpec';

/**
 * The npm package that publishes the web UI (`specforge-serve`). Named
 * without a version on purpose: `npx` resolves the newest release itself, and
 * an `e2e` test fails the build if any install command pins one.
 * The scope is load-bearing — the unscoped `specforge` on the public registry
 * belongs to an unrelated project.
 */
export const NPM_PACKAGE = '@avantmedia/specforge';
export const NPM_PACKAGE_URL = `https://www.npmjs.com/package/${NPM_PACKAGE}`;

export interface DocsNavItem {
    href: string;
    label: string;
    /** The sidebar heading this page sits under. */
    group: DocsGroup;
    /** One line on what the page covers, for the docs index's map. */
    description: string;
}

/** The sidebar's headings, in the order they appear. */
export const DOCS_GROUPS = ['Start', 'Follow a change', 'Run it', 'Reference'] as const;
export type DocsGroup = (typeof DOCS_GROUPS)[number];

/**
 * The documentation table of contents, in reading order. Drives the footer, the
 * docs sidebar, the index page's map and the previous and next links at the foot
 * of every page, so none of them can drift from the others: a new page appears
 * in all four by adding one entry here.
 */
export const DOCS_NAV: DocsNavItem[] = [
    {
        href: '/docs',
        label: 'Getting started',
        group: 'Start',
        description: 'Install, launch, add a workspace and read the badge.',
    },
    {
        href: '/docs/workspaces',
        label: 'Workspaces',
        group: 'Start',
        description:
            'Add repositories, filter the sidebar, switch worktrees and browse files and archives.',
    },
    {
        href: '/docs/dashboard',
        label: 'Dashboard',
        group: 'Follow a change',
        description: 'Find reviews waiting on you, recent updates and today’s commits and ships.',
    },
    {
        href: '/docs/commit-graph',
        label: 'Commit graph',
        group: 'Follow a change',
        description: 'Lanes, ref decorations, day bands and opening a commit’s diff.',
    },
    {
        href: '/docs/pull-requests',
        label: 'Pull requests',
        group: 'Follow a change',
        description: 'Check the spec, follow the diff and respond to GitHub and BitBucket reviews.',
    },
    {
        href: '/docs/terminal-ui',
        label: 'Terminal UI',
        group: 'Run it',
        description: 'The interactive browser, the one-shot status and the prompt line.',
    },
    {
        href: '/docs/web-ui',
        label: 'Web UI',
        group: 'Run it',
        description: 'The local web server, the npm route and remote access.',
    },
    {
        href: '/docs/settings',
        label: 'Settings',
        group: 'Reference',
        description: 'Appearance, identity, notifications, integrations and what settings write.',
    },
    {
        href: '/docs/troubleshooting',
        label: 'Troubleshooting',
        group: 'Reference',
        description: 'First-launch warnings on each platform, WSL2 and the unauthenticated server.',
    },
];

/** The pages before and after `href` in reading order, where they exist. */
export function docsNeighbours(href: string): { previous?: DocsNavItem; next?: DocsNavItem } {
    const i = DOCS_NAV.findIndex(item => item.href === href);
    if (i === -1) return {};
    return { previous: DOCS_NAV[i - 1], next: DOCS_NAV[i + 1] };
}

/** One capture of the application, as the `Shot` component renders it. */
export interface ShotSource {
    /** The light file, and the fallback for a browser that reads no `<source>`. */
    light: string;
    /** The dark file, where the capture follows the visitor’s scheme. */
    dark?: string;
    width: number;
    height: number;
    alt: string;
}

const shot = (name: string, width: number, height: number, alt: string): ShotSource => ({
    light: `/shots/${name}-light.webp`,
    dark: `/shots/${name}-dark.webp`,
    width,
    height,
    alt,
});

/**
 * The landing page's captures. Every one is the running application showing the
 * SpecForge repository itself; `site/CAPTURES.md` records how they
 * were taken. Dimensions are the capture viewport, which is what fixes the
 * aspect ratio the page reserves before the file arrives.
 */
export const SHOTS = {
    hero: shot(
        'hero',
        1320,
        830,
        'SpecForge showing the Dashboard updates proposal and its flow diagram, with linked pull requests on the left and the commit graph on the right',
    ),
    read: shot(
        'read',
        1320,
        760,
        'The Tasks tab of the Dashboard change, with two frontend tasks complete and two verification tasks still open',
    ),
    trace: shot(
        'trace',
        1320,
        760,
        'The Dashboard commit selected in the graph beside its highlighted changes to App.tsx',
    ),
    review: shot(
        'review',
        1320,
        760,
        'Pull request #55 in Files with eight of fifteen files viewed, a wrapped diff, the Review control and a list of commits',
    ),
    track: shot(
        'track',
        1320,
        760,
        'The SpecForge Dashboard showing today’s progress, a build update and two pull requests waiting for review',
    ),
} satisfies Record<string, ShotSource>;

export interface ThemeShot {
    id: string;
    name: string;
    src: string;
}

/**
 * The application’s six themes, each shown in one scheme. The gallery’s subject
 * is the difference between themes, so it does not follow the visitor’s scheme
 * the way the captures above do.
 */
export const THEME_SHOTS: ThemeShot[] = [
    { id: 'forge', name: 'Forge', src: '/shots/theme-forge.webp' },
    { id: 'blueprint', name: 'Blueprint', src: '/shots/theme-blueprint.webp' },
    { id: 'folio', name: 'Folio', src: '/shots/theme-folio.webp' },
    { id: 'mycelium', name: 'Mycelium', src: '/shots/theme-mycelium.webp' },
    { id: 'avant', name: 'Avant', src: '/shots/theme-avant.webp' },
    { id: 'caribbean', name: 'Caribbean', src: '/shots/theme-caribbean.webp' },
];

/** The viewport every theme capture was taken at. */
export const THEME_SHOT_SIZE = { width: 1320, height: 760 };
