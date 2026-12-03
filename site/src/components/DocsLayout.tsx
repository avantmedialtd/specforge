import { Children, isValidElement, type ReactElement, type ReactNode } from 'react';
import { DOCS_GROUPS, DOCS_NAV, SITE_URL, docsNeighbours } from '../site-config';
import { JsonLd } from './JsonLd';

/**
 * SpecForge ▸ Documentation ▸ this page, as structured data. Built here rather
 * than per page so a new docs page inherits it by using this layout, the same
 * way it inherits the sidebar.
 */
function breadcrumbFor(title: string, currentPath: string) {
    const trail = [
        { name: 'SpecForge', item: SITE_URL },
        { name: 'Documentation', item: `${SITE_URL}/docs` },
    ];
    // `/docs` is already the second crumb; only deeper pages add themselves.
    if (currentPath !== '/docs') {
        trail.push({ name: title, item: `${SITE_URL}${currentPath}` });
    }
    return {
        '@context': 'https://schema.org',
        '@type': 'BreadcrumbList',
        itemListElement: trail.map((crumb, i) => ({
            '@type': 'ListItem',
            position: i + 1,
            name: crumb.name,
            item: crumb.item,
        })),
    };
}

interface SectionProps {
    id: string;
    heading: string;
    children: ReactNode;
}

/**
 * The page's own sections, read off the `DocsSection` elements it passes as
 * children.
 *
 * Read from the elements rather than authored beside them so the list cannot
 * name a section the page no longer has, and rather than collected through a
 * context because that needs a second render to see what the first one
 * registered, which a prerendered page does not get. The cost is that a section
 * wrapped in a fragment or another component is not listed; every page passes
 * its sections directly, and a test counts the list against the headings.
 */
function sectionsOf(children: ReactNode): { id: string; heading: string }[] {
    return Children.toArray(children)
        .filter(
            (child): child is ReactElement<SectionProps> =>
                isValidElement(child) && child.type === DocsSection,
        )
        .map(child => ({ id: child.props.id, heading: child.props.heading }));
}

/**
 * The documentation shell: a grouped table of contents that marks the current
 * page, the prose column, a list of this page's sections, and links to the pages
 * either side of it in reading order.
 *
 * All four are driven by `DOCS_NAV`, the same array the footer uses, so a new
 * docs page appears in each by adding one entry.
 */
export function DocsLayout({
    title,
    intro,
    currentPath,
    children,
}: {
    title: string;
    intro: ReactNode;
    currentPath: string;
    children: ReactNode;
}) {
    const sections = sectionsOf(children);
    const { previous, next } = docsNeighbours(currentPath);

    return (
        <>
            <JsonLd data={breadcrumbFor(title, currentPath)} />
            <div className="site-shell docs-shell">
                <nav aria-label="Documentation" className="docs-nav">
                    {DOCS_GROUPS.map(group => (
                        <div key={group} className="docs-nav-group">
                            <p>{group}</p>
                            <ul>
                                {DOCS_NAV.filter(item => item.group === group).map(item => (
                                    <li key={item.href}>
                                        <a
                                            href={item.href}
                                            aria-current={
                                                item.href === currentPath ? 'page' : undefined
                                            }
                                        >
                                            {item.label}
                                        </a>
                                    </li>
                                ))}
                            </ul>
                        </div>
                    ))}
                </nav>

                <article className="prose-docs docs-article">
                    <h1>{title}</h1>
                    <p className="docs-intro">{intro}</p>
                    {children}

                    {(previous || next) && (
                        <nav aria-label="Reading order" className="docs-pager">
                            {previous ? (
                                <a href={previous.href} rel="prev">
                                    <span>Previous</span>
                                    {previous.label}
                                </a>
                            ) : (
                                <span />
                            )}
                            {next && (
                                <a href={next.href} rel="next" className="docs-pager-next">
                                    <span>Next</span>
                                    {next.label}
                                </a>
                            )}
                        </nav>
                    )}
                </article>

                {sections.length > 0 && (
                    <nav aria-label="On this page" className="docs-toc">
                        <p>On this page</p>
                        <ul>
                            {sections.map(section => (
                                <li key={section.id}>
                                    <a href={`#${section.id}`}>{section.heading}</a>
                                </li>
                            ))}
                        </ul>
                    </nav>
                )}
            </div>
        </>
    );
}

/** A documentation section heading, with a stable id for deep links. */
export function DocsSection({ id, heading, children }: SectionProps) {
    return (
        <section className="docs-section">
            <h2 id={id}>{heading}</h2>
            {children}
        </section>
    );
}

/** A callout for the caveats that would otherwise be missed in running prose. */
export function Note({ children }: { children: ReactNode }) {
    return <div className="docs-note">{children}</div>;
}
