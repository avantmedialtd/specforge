import { expect, test } from '@playwright/test';

// The twelve public routes, in nav order. The 404 document is deliberately not
// here: it is not a route, and its own expectations live at the bottom.
const ROUTES = [
    { path: '/', heading: 'See what your agents are building. Review it before it merges.' },
    { path: '/download', heading: 'Download SpecForge' },
    { path: '/changelog', heading: 'Changelog' },
    { path: '/docs', heading: 'Getting started' },
    { path: '/docs/workspaces', heading: 'Workspaces' },
    { path: '/docs/dashboard', heading: 'Dashboard' },
    { path: '/docs/commit-graph', heading: 'Reading the commit graph' },
    { path: '/docs/pull-requests', heading: 'Pull requests' },
    { path: '/docs/terminal-ui', heading: 'Terminal UI' },
    { path: '/docs/web-ui', heading: 'Web UI & remote access' },
    { path: '/docs/settings', heading: 'Settings' },
    { path: '/docs/troubleshooting', heading: 'Troubleshooting' },
];

test.describe('SpecForge routes', () => {
    for (const route of ROUTES) {
        test(`${route.path} serves 200 and renders its H1`, async ({ page }) => {
            const response = await page.goto(route.path);
            expect(response?.status(), `${route.path} should be 200`).toBe(200);
            await expect(page.locator('h1')).toHaveText(route.heading);
        });
    }

    test('every docs page is reachable from the docs sidebar', async ({ page }) => {
        await page.goto('/docs');
        const nav = page.locator('nav[aria-label="Documentation"]');
        for (const route of ROUTES.filter(r => r.path.startsWith('/docs'))) {
            await expect(nav.locator(`a[href="${route.path}"]`)).toHaveCount(1);
        }
    });

    test('the docs index introduces SpecForge by its scope', async ({ page }) => {
        await page.goto('/docs');
        const intro = page.locator('article h1 + p');
        await expect(intro).toContainText('from proposal to pull request');
        await expect(intro).toContainText('desktop app');
        await expect(intro).toContainText('terminal');
        await expect(intro).toContainText('browser');
        await expect(intro).not.toContainText('menu bar');
        await expect(intro).not.toContainText('viewer', { ignoreCase: true });
    });

    test('the web UI docs say who can post a review, and on which bind', async ({ page }) => {
        await page.goto('/docs/web-ui');
        const section = page.locator('h2#review-actions').locator('..');
        await expect(section).toContainText(
            'The browser skin reads GitHub and BitBucket data',
        );
        await expect(section).toContainText('like the desktop app, it can post a review');
        await expect(section).toContainText('Nothing is posted until you confirm it');
        await expect(section).toContainText('to confirm that exact draft');
        await expect(section).toContainText('The terminal does not post reviews');
        await expect(section).toContainText('Review actions are offered only on a loopback bind');
        await expect(section).toContainText('on a network address offers no review actions');
        // The section used to end "SpecForge never merges a pull request, from any
        // surface". That stopped being true when immediate actions landed, and
        // the sentence outlived the fact by two days. Asserting its absence is
        // what stops it coming back from an old paragraph.
        await expect(section).not.toContainText('never merges');
        await expect(section.locator('a[href="/docs/pull-requests#immediate"]')).toHaveCount(1);
    });

    test('every docs page sits under a group heading in the sidebar', async ({ page }) => {
        await page.goto('/docs/dashboard');
        const groups = page.locator('nav[aria-label="Documentation"] .docs-nav-group');
        await expect(groups.locator('p')).toHaveText([
            'Start',
            'Follow a change',
            'Run it',
            'Reference',
        ]);
        // No group may be empty: a heading over nothing means a page lost its group.
        for (let i = 0; i < (await groups.count()); i++) {
            expect(await groups.nth(i).locator('a').count()).toBeGreaterThan(0);
        }
    });

    test('a docs page lists its own sections, in order', async ({ page }) => {
        for (const path of ['/docs', '/docs/web-ui', '/docs/pull-requests']) {
            await page.goto(path);
            // Read from the DOM rather than compared against a fixed list, so the
            // test holds the invariant (one link per heading) and not this week's
            // headings. A section wrapped in a fragment would drop out of the list
            // and fail here.
            const headings = await page
                .locator('article h2[id]')
                .evaluateAll(nodes => nodes.map(n => `#${n.id}`));
            expect(headings.length, `${path} has sections`).toBeGreaterThan(0);
            const links = await page
                .locator('nav[aria-label="On this page"] a')
                .evaluateAll(nodes => nodes.map(n => n.getAttribute('href')));
            expect(links, `${path} section list`).toEqual(headings);
        }
    });

    test('reading order is walkable from the first page to the last', async ({ page }) => {
        const docs = ROUTES.filter(r => r.path.startsWith('/docs')).map(r => r.path);
        await page.goto(docs[0]);
        await expect(page.locator('nav[aria-label="Reading order"] a[rel="prev"]')).toHaveCount(0);

        const walked = [docs[0]];
        for (let i = 1; i < docs.length; i++) {
            await page.locator('nav[aria-label="Reading order"] a[rel="next"]').click();
            await expect(page).toHaveURL(new RegExp(`${docs[i]}$`));
            walked.push(docs[i]);
        }
        expect(walked).toEqual(docs);

        const pager = page.locator('nav[aria-label="Reading order"]');
        await expect(pager.locator('a[rel="next"]')).toHaveCount(0);
        await expect(pager.locator('a[rel="prev"]')).toHaveAttribute(
            'href',
            docs[docs.length - 2],
        );
    });

    test('the docs index maps every other page with a description', async ({ page }) => {
        await page.goto('/docs');
        const map = page.locator('.docs-map');
        for (const route of ROUTES.filter(r => r.path.startsWith('/docs/'))) {
            const entry = map.locator(`a[href="${route.path}"]`);
            await expect(entry).toHaveCount(1);
            expect((await entry.locator('span').innerText()).trim().length).toBeGreaterThan(20);
        }
    });

    test('the pull-request docs cover the review from access to action', async ({ page }) => {
        await page.goto('/docs/pull-requests');
        const article = page.locator('article');
        await expect(article.locator('h2#setup').locator('..')).toContainText('off by default');
        await expect(article.locator('h2#progress').locator('..')).toContainText('hunk');
        await expect(article.locator('h2#reviewing').locator('..')).toContainText('confirm');
        const surfaces = article.locator('h2#surfaces').locator('..');
        await expect(surfaces).toContainText('desktop app');
        await expect(surfaces).toContainText('terminal UI');
        await expect(surfaces).toContainText('writes nothing to a provider');
    });

    test('the current docs page is marked aria-current in the sidebar', async ({ page }) => {
        await page.goto('/docs/settings');
        const current = page.locator('nav[aria-label="Documentation"] a[aria-current="page"]');
        await expect(current).toHaveCount(1);
        await expect(current).toHaveAttribute('href', '/docs/settings');
    });

    test('the header links to docs, GitHub, and the download page from every route', async ({
        page,
    }) => {
        // Two routes, because the Download link used to differ between them: an
        // in-page anchor on the landing page, a cross-page link everywhere else.
        for (const path of ['/', '/docs/settings']) {
            await page.goto(path);
            const nav = page.locator('nav[aria-label="Primary"]');
            await expect(nav.locator('a[href="/docs"]')).toHaveCount(1);
            await expect(
                nav.locator('a[href="https://github.com/avantmedialtd/specforge"]'),
            ).toHaveCount(1);
            await expect(nav.locator('a[href="/download"]')).toHaveCount(1);
        }
    });

    // The repository link renders as GitHub's mark rather than the word, so its
    // accessible name is now the only thing naming it. Asserting the href alone —
    // which is all this file did — passes just as happily on a nameless link.
    test('the header GitHub link is announced by name', async ({ page }) => {
        await page.goto('/');
        const nav = page.locator('nav[aria-label="Primary"]');
        await expect(nav.getByRole('link', { name: 'GitHub', exact: true })).toHaveAttribute(
            'href',
            'https://github.com/avantmedialtd/specforge',
        );
    });

    test('the footer links every docs page and the studio', async ({ page }) => {
        await page.goto('/');
        const footer = page.locator('nav[aria-label="Footer"]');
        for (const route of ROUTES.filter(r => r.path.startsWith('/docs'))) {
            await expect(footer.locator(`a[href="${route.path}"]`)).toHaveCount(1);
        }
        await expect(
            page.locator('footer a[href="https://www.avantmedia.uk"]').first(),
        ).toBeVisible();
    });

    test('an unknown path renders the 404 document', async ({ page }) => {
        const response = await page.goto('/does-not-exist');
        expect(response?.status()).toBe(404);
        await expect(page.locator('h1')).toHaveText('Page not found');
    });

    test('every page exposes a skip link as the first tab stop', async ({ page }) => {
        await page.goto('/');
        const skip = page.locator('a.skip-link');
        await expect(skip).toHaveAttribute('href', '#main');
        await page.keyboard.press('Tab');
        await expect(skip).toBeFocused();
    });
});
