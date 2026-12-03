import { useEffect, useState } from 'react';
import {
    LATEST_RELEASE_URL,
    LEAD_DOWNLOADS,
    PLATFORM_NAMES,
    assetUrl,
    type Platform,
} from '../site-config';
import { detectPlatform } from './detectPlatform';

/**
 * The primary action on the landing page and on `/download`: a real download,
 * not an anchor.
 *
 * The server renders a platform-neutral control pointing at the releases page,
 * so the button works with scripting unavailable and React hydrates without a
 * mismatch. Detection runs in an effect — after hydration — and upgrades the
 * label and target to the visitor's own bundle.
 *
 * The line naming the release and linking every other platform is the caller's,
 * because the two pages say it differently: the landing page links `/download`,
 * and `/download` is already there.
 */
export function PrimaryDownload() {
    const [platform, setPlatform] = useState<Platform | null>(null);

    useEffect(() => {
        setPlatform(detectPlatform());
    }, []);

    const lead = platform ? LEAD_DOWNLOADS[platform] : null;

    return (
        <a
            className="btn-download"
            href={lead ? assetUrl(lead.file) : LATEST_RELEASE_URL}
            data-platform={platform ?? 'unknown'}
        >
            <span className="btn-download-label">
                {platform ? `Download for ${PLATFORM_NAMES[platform]}` : 'Download SpecForge'}
            </span>
            <span className="btn-download-detail">
                {lead ? lead.detail : 'macOS · Windows · Linux'}
            </span>
        </a>
    );
}
