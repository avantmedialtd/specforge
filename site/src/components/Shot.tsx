import type { ShotSource } from '../site-config';

/**
 * One capture of the application.
 *
 * The scheme is chosen by a media query on the `<source>`, not by script, so the
 * right file is in the first paint and the page is still correct with scripting
 * unavailable. `width` and `height` are the capture's viewport: the browser
 * reserves that aspect ratio before the file arrives, so nothing below a capture
 * moves as it loads.
 *
 * Only the hero passes `eager`. Every other capture is below the fold on any
 * viewport, and fetching five 2x captures ahead of the first paint would spend
 * the visitor's connection on pixels they have not scrolled to.
 */
export function Shot({
    source,
    eager = false,
    className,
}: {
    source: ShotSource;
    eager?: boolean;
    className?: string;
}) {
    return (
        <picture className={className ? `shot ${className}` : 'shot'}>
            {source.dark && <source srcSet={source.dark} media="(prefers-color-scheme: dark)" />}
            <img
                src={source.light}
                width={source.width}
                height={source.height}
                alt={source.alt}
                loading={eager ? 'eager' : 'lazy'}
                fetchPriority={eager ? 'high' : undefined}
                decoding="async"
            />
        </picture>
    );
}
