import { expect, test } from '@playwright/test';

test.describe('SpecForge landing page', () => {
    test.beforeEach(async ({ page }) => {
        await page.goto('/');
    });

    test('uses SpecForge’s own app icon at the size its detail survives', async ({ page }) => {
        const mark = page.locator('header a[href="/"] img');
        await expect(mark).toHaveAttribute('src', '/specforge-icon-64.png');
        // Below ~32px the illustration's frame, hammer and task list stop
        // resolving, so shrinking this is the regression to catch.
        await expect(mark).toHaveJSProperty('width', 32);
        await expect(mark).toHaveJSProperty('height', 32);
        // 3x displays need 96px, which only the 180px asset supplies.
        await expect(mark).toHaveAttribute('srcset', /specforge-icon-180\.png 3x/);
    });

    test('shares one vertical centre across every item in the header row', async ({ page }) => {
        // The row is `flex items-center`, but centring only reaches the lockup if
        // every box between the row and the mark is itself a flex container. The
        // brand <a> was an inline element: blockified as a flex item, yet its
        // contents still formed a line box, so the 32px inline-flex lockup
        // baseline-aligned inside it and picked up the strut's descender. That
        // made the anchor 39.6px tall around a 32px mark and left the brand 3.8px
        // above the centre the nav and button shared. Comparing all three centres
        // catches any future break in that chain.
        for (const width of [1440, 1100, 900, 768, 520, 390]) {
            await page.setViewportSize({ width, height: 900 });
            const c = await page.evaluate(() => {
                const mid = (sel: string) => {
                    const r = document.querySelector(sel)!.getBoundingClientRect();
                    return (r.top + r.bottom) / 2;
                };
                return {
                    brand: mid('header a[href="/"] img'),
                    nav: mid('header nav'),
                    button: mid('header .btn-primary'),
                };
            });
            const spread = Math.max(c.brand, c.nav, c.button) - Math.min(c.brand, c.nav, c.button);
            expect(spread, `header centres disagree at ${width}px`).toBeLessThan(0.5);
        }
    });

    test('centres the product mark on the wordmark rather than on its leading', async ({
        page,
    }) => {
        // Regression guard for the lockup geometry, on two counts that both once
        // failed. The mark used to be centred on a 25.6px line box that was
        // mostly leading, leaving it below the wordmark; and its viewBox used to
        // be the source file's full 32x32 square, whose padding reopened the same
        // gap. Comparing box centres catches both without depending on font
        // rasterisation.
        const m = await page
            .locator('header a[href="/"] > span')
            .first()
            .evaluate(el => {
                const icon = el.querySelector('img') as HTMLImageElement;
                // The icon is seated inside a well, so the wordmark's gap is
                // measured from the well's edge, not the icon's.
                const well = el.firstElementChild as HTMLElement;
                const textNode = [...el.childNodes].find(
                    n => n.nodeType === Node.TEXT_NODE && n.textContent?.trim(),
                )!;
                const range = document.createRange();
                range.selectNodeContents(textNode);
                const ib = icon.getBoundingClientRect();
                const wb = well.getBoundingClientRect();
                const tb = range.getBoundingClientRect();
                return {
                    mark: (ib.top + ib.bottom) / 2,
                    text: (tb.top + tb.bottom) / 2,
                    height: ib.height,
                    wellRight: wb.right,
                    // The well must actually surround the icon on every side.
                    inset: {
                        left: +(ib.left - wb.left).toFixed(2),
                        right: +(wb.right - ib.right).toFixed(2),
                        top: +(ib.top - wb.top).toFixed(2),
                        bottom: +(wb.bottom - ib.bottom).toFixed(2),
                    },
                    textLeft: tb.left,
                };
            });

        expect(Math.abs(m.mark - m.text)).toBeLessThan(0.5);
        expect(m.height).toBeCloseTo(32, 1);
        // The well is an even recess around the icon, not a one-sided offset.
        expect(m.inset.left).toBeGreaterThan(0);
        expect(m.inset.left).toBeCloseTo(m.inset.right, 1);
        expect(m.inset.top).toBeCloseTo(m.inset.bottom, 1);
        expect(m.inset.left).toBeCloseTo(m.inset.top, 1);
        // And the gap to the wordmark is the flex gap, nothing more.
        expect(m.textLeft - m.wellRight).toBeLessThan(13);
    });

    test('hangs the header mark on the same left edge as the page content', async ({ page }) => {
        // The chrome and the page body used to run on two different containers —
        // `max-w-5xl` with 20px padding for the header and footer, 1180px with
        // 24px for the landing sections — which put the mark 74px inboard of the
        // hero copy at 1440px. Both now derive from --shell-max/--shell-pad, so
        // this checks the edges agree at the widths where they diverged, and
        // across the 767px gutter step.
        for (const width of [1440, 1280, 1100, 900, 768, 520, 390]) {
            await page.setViewportSize({ width, height: 900 });
            const edges = await page.evaluate(() => {
                // The mark's box is the well, not the icon inside it — the icon is
                // deliberately inset by the well's padding, so measuring the <img>
                // would report the page's left edge as 3px further right than it is.
                const mark = document.querySelector('header a[href="/"] > span > span')!;
                // The hero's headline is centred now, so its left edge is wherever
                // its text happens to wrap. The capture below it spans the whole
                // content column, which makes its frame the page's left edge.
                const body = document.querySelector('.hero picture.shot')!;
                return {
                    mark: mark.getBoundingClientRect().left,
                    body: body.getBoundingClientRect().left,
                };
            });
            expect(edges.mark, `header mark vs page edge at ${width}px`).toBeCloseTo(
                edges.body,
                0,
            );
        }
    });

    test('leads with the two problems of agentic work and names OpenSpec as current support', async ({ page }) => {
        const headline = page.locator('h1');
        await expect(headline).toHaveText('See what your agents are building. Review it before it merges.');
        // The format is named in the summary, never in the headline: SpecForge is
        // the product and OpenSpec is what it reads today, and a headline that
        // named the format would collapse the two.
        await expect(headline).not.toContainText('OpenSpec');
        await expect(page.locator('.hero-summary')).toContainText('supports OpenSpec today');
    });

    test('carries the proposal-to-pull-request positioning in the title, meta and kicker', async ({
        page,
    }) => {
        await expect(page).toHaveTitle(
            'SpecForge — See what your agents are building, review it before it merges',
        );
        const description = page.locator('meta[name="description"]');
        await expect(description).toHaveAttribute('content', /proposal/);
        await expect(description).toHaveAttribute('content', /pull request/);
        await expect(page.locator('.hero-kicker')).toHaveText(
            'Built for agentic development',
        );
        await expect(page.locator('.hero-meta')).toContainText('Free and MIT licensed');
        // Comments, replies and review decisions are provider writes.
        await expect(page.locator('.hero-summary')).not.toContainText('read-only', {
            ignoreCase: true,
        });
    });

    test('keeps the landing page to its nine parts, in order', async ({ page }) => {
        // The order is the argument: the two problems, two sections on seeing
        // what is being built, two on reviewing it, how it can look, where it
        // runs, what it touches, how to get it. A section added between them
        // should be a decision, not a drift.
        const ids = await page
            .locator('main > section')
            .evaluateAll(nodes => nodes.map(n => n.id || n.className.split(' ')[0]));
        expect(ids).toEqual([
            'hero',
            'read',
            'track',
            'trace',
            'review',
            'themes',
            'surfaces',
            'boundaries',
            'get-started',
        ]);
    });

    test('groups four sections under seeing what is built and reviewing the work', async ({ page }) => {
        const labels = page.locator('main > section.feature:not(#themes) .step-label');
        await expect(labels).toHaveText([
            'See what is being built · 1',
            'See what is being built · 2',
            'Review the work · 1',
            'Review the work · 2',
        ]);

        const trace = page.locator('#trace');
        await expect(trace).toContainText('commit');
        await expect(trace).toContainText('diff');

        const review = page.locator('#review');
        await expect(review).toContainText('pull request');
        await expect(review).toContainText('files and hunks as viewed');

        await expect(page.locator('#track')).toContainText('Dashboard');
        await expect(page.locator('#track a[href="/docs/dashboard#queue"]')).toHaveText('Waiting on you');
        await expect(review).toContainText('Change tab');
        await expect(review).toContainText('after a push', { ignoreCase: true });
    });

    test('shows the application in the hero and in every feature section', async ({ page }) => {
        for (const id of ['read', 'trace', 'review', 'track']) {
            const img = page.locator(`#${id} picture.shot img`);
            await expect(img, `#${id} has one capture`).toHaveCount(1);
            // Dimensions reserve the aspect ratio before the file arrives; without
            // them every section below a capture jumps as it loads.
            await expect(img).toHaveAttribute('width', /^\d+$/);
            await expect(img).toHaveAttribute('height', /^\d+$/);
            expect((await img.getAttribute('alt'))!.length, `#${id} alt text`).toBeGreaterThan(30);
            await expect(img).toHaveAttribute('loading', 'lazy');
        }

        const hero = page.locator('.hero picture.shot img');
        await expect(hero).toHaveCount(1);
        await expect(hero).toHaveAttribute('loading', 'eager');
        expect((await hero.getAttribute('alt'))!.length).toBeGreaterThan(30);
    });

    test('every capture exists in both schemes and each file is served', async ({
        page,
        request,
    }) => {
        const pictures = page.locator('.hero picture.shot, main > section.feature:not(#themes) picture.shot');
        await expect(pictures).toHaveCount(5);
        const files = await pictures.evaluateAll(nodes =>
            nodes.flatMap(n => [
                n.querySelector('source[media="(prefers-color-scheme: dark)"]')?.getAttribute('srcset'),
                n.querySelector('img')?.getAttribute('src'),
            ]),
        );
        // Ten files: a dark and a light one for each of the five captures. A
        // missing `<source>` shows up here as an undefined entry.
        expect(files).toHaveLength(10);
        for (const file of files) {
            expect(file, 'a capture is missing one scheme').toBeTruthy();
            const response = await request.get(file!);
            expect(response.status(), `${file} should be served`).toBe(200);
        }
    });

    test.describe('in the dark scheme', () => {
        test.use({ colorScheme: 'dark' });

        test('serves the dark capture', async ({ page }) => {
            const hero = page.locator('.hero picture.shot img');
            await expect(hero).toHaveJSProperty('complete', true);
            expect(await hero.evaluate((img: HTMLImageElement) => img.currentSrc)).toMatch(
                /hero-dark\.webp$/,
            );
        });
    });

    test.describe('in the light scheme', () => {
        test.use({ colorScheme: 'light' });

        test('serves the light capture', async ({ page }) => {
            const hero = page.locator('.hero picture.shot img');
            await expect(hero).toHaveJSProperty('complete', true);
            expect(await hero.evaluate((img: HTMLImageElement) => img.currentSrc)).toMatch(
                /hero-light\.webp$/,
            );
        });
    });

    test('the theme gallery names every theme and swaps the capture', async ({ page }) => {
        const gallery = page.locator('#themes .theme-gallery');
        const chips = gallery.locator('button.theme-chip');
        await expect(chips).toHaveText([
            'Forge',
            'Blueprint',
            'Folio',
            'Mycelium',
            'Avant',
            'Caribbean',
        ]);
        await expect(gallery.locator('button[aria-pressed="true"]')).toHaveCount(1);

        const img = gallery.locator('img');
        for (const name of ['Folio', 'Caribbean', 'Forge']) {
            await gallery.getByRole('button', { name, exact: true }).click();
            await expect(gallery.locator('button[aria-pressed="true"]')).toHaveText(name);
            await expect(img).toHaveAttribute('src', `/shots/theme-${name.toLowerCase()}.webp`);
            await expect(img).toHaveAttribute('alt', new RegExp(name));
        }
    });

    test('choosing a theme in the gallery leaves the site itself in Forge', async ({ page }) => {
        // The gallery chooses a picture. The site offers no theme control, and
        // this is the test that keeps the gallery from quietly becoming one.
        const read = () =>
            page.evaluate(() => {
                const body = getComputedStyle(document.body);
                const root = document.documentElement;
                return {
                    background: body.backgroundColor,
                    colour: body.color,
                    font: body.fontFamily,
                    accent: getComputedStyle(root).getPropertyValue('--accent'),
                    theme: root.dataset.theme ?? null,
                    scheme: root.style.colorScheme,
                };
            });
        const before = await read();
        await page.locator('#themes').getByRole('button', { name: 'Avant', exact: true }).click();
        expect(await read()).toEqual(before);
    });

    test('never introduces SpecForge as a viewer or a menu-bar app', async ({ page }) => {
        const main = page.locator('main');
        await expect(main).not.toContainText('viewer', { ignoreCase: true });
        await expect(main).not.toContainText('menu-bar app', { ignoreCase: true });
        await expect(main).not.toContainText('lives in the menu bar', { ignoreCase: true });
    });

    test('frames the boundary as a design choice, not a temporary limitation', async ({
        page,
    }) => {
        const section = page.locator('#boundaries');
        await expect(section).toContainText('Its boundaries are design choices');
        await expect(section).not.toContainText('read-only', { ignoreCase: true });
        await expect(section).not.toContainText(/\byet\b/i);
        await expect(section).not.toContainText(/for now/i);
        await expect(section).not.toContainText(/v1 only/i);
    });

    test('states the local-work boundary', async ({ page }) => {
        const term = page.locator('#boundaries .boundary-list > div', {
            hasText: 'Never changes your work',
        });
        await expect(term).toContainText('never edits a spec');
        await expect(term).toContainText('toggles a task checkbox');
        await expect(term).toContainText('never changes local work or git state');
    });

    test('says a pull request is acted on only on request, and never claims it cannot merge', async ({
        page,
    }) => {
        const term = page.locator('#boundaries .boundary-list > div', {
            hasText: 'Acts on a pull request only on request',
        });
        await expect(term).toContainText('desktop app and the browser on localhost');
        await expect(term).toContainText('send each comment or reply as soon as you submit it');
        await expect(term).toContainText('Approving or requesting changes is a separate action');
        await expect(page.locator('main')).not.toContainText(/confirm.*draft|nothing is posted until/i);
        await expect(term).toContainText('merge or close a pull request only when you ask');
        await expect(term).toContainText('after one more confirmation');
        await expect(term).toContainText('Nothing is merged, closed or posted by itself');

        // The page said "never merges a pull request" for two days after the
        // application learned to merge one. The claim must not return anywhere on
        // the page, not only in this term.
        await expect(page.locator('main')).not.toContainText('never merges');
    });

    test('says provider access is off until configured and absent on a network bind', async ({
        page,
    }) => {
        const term = page.locator('#boundaries .boundary-list > div', {
            hasText: 'Keeps access narrow',
        });
        await expect(term).toContainText(
            'GitHub and BitBucket access stays off until you configure it',
        );
        await expect(term).toContainText(
            'a web server published on a network address offers no review actions',
        );
    });

    test('names the two ways to run it and links each one onward', async ({ page }) => {
        const cells = page.locator('#surfaces .surface-grid article');
        await expect(cells.locator('h3')).toHaveText(['Desktop', 'Browser']);
        await expect(cells.nth(0).locator('a')).toHaveAttribute('href', '/download');
        await expect(cells.nth(1)).toContainText('npx @avantmedia/specforge');
        await expect(cells.nth(1).locator('a')).toHaveAttribute('href', '/docs/web-ui');
        // The menu bar is where the count appears, never what SpecForge is.
        await expect(cells.nth(0)).toContainText('count');
    });

    test('the ways to run it fill their row at every width', async ({ page }) => {
        for (const [width, columns] of [[390, 1], [899, 1], [900, 2], [1280, 2]]) {
            await page.setViewportSize({ width, height: 900 });
            const tracks = await page
                .locator('#surfaces .surface-grid')
                .evaluate(grid => getComputedStyle(grid).gridTemplateColumns.split(' ').length);
            expect(tracks, `columns at ${width}px`).toBe(columns);
        }
    });

    test('stays within the viewport at every landing-page breakpoint', async ({ page }) => {
        // One pixel either side of each breakpoint the stylesheet declares. A
        // capture below 640px is wider than the page by design and scrolls inside
        // its own frame; this asserts the page itself still does not.
        for (const width of [390, 639, 640, 767, 768, 899, 900, 1099, 1100]) {
            await page.setViewportSize({ width, height: 900 });
            const { scrollWidth, innerWidth } = await page.evaluate(() => ({
                scrollWidth: document.documentElement.scrollWidth,
                innerWidth: window.innerWidth,
            }));
            expect(scrollWidth, `horizontal overflow at ${width}px`).toBeLessThanOrEqual(
                innerWidth + 1,
            );
        }

        const columns = () =>
            page
                .locator('#read .feature-head')
                .evaluate(element => getComputedStyle(element).gridTemplateColumns.split(' ').length);
        await page.setViewportSize({ width: 899, height: 900 });
        expect(await columns()).toBe(1);
        await page.setViewportSize({ width: 900, height: 900 });
        expect(await columns()).toBe(2);
    });

    test('a capture stays legible on a phone by scrolling inside its own frame', async ({
        page,
    }) => {
        await page.setViewportSize({ width: 390, height: 844 });
        const m = await page.locator('.hero picture.shot').evaluate(frame => {
            const img = frame.querySelector('img')!;
            return {
                frame: frame.getBoundingClientRect().width,
                image: img.getBoundingClientRect().width,
                scrolls: frame.scrollWidth > frame.clientWidth,
            };
        });
        expect(m.frame).toBeLessThanOrEqual(390);
        expect(m.image).toBeGreaterThanOrEqual(700);
        expect(m.scrolls).toBe(true);
    });
});
