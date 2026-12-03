import { useState } from 'react';
import { THEME_SHOTS, THEME_SHOT_SIZE } from '../site-config';

/**
 * The application's themes, one capture at a time.
 *
 * This chooses a picture and nothing else. It sets no token and no attribute on
 * the document, which is what keeps it clear of the rule that the site offers no
 * theme or scheme control of its own: the site stays in Forge whichever button is
 * pressed.
 *
 * The server renders the default selection as an ordinary `<img>`, so the gallery
 * shows a capture with scripting unavailable; the buttons are then inert, which
 * is the honest state for a control that needs script.
 *
 * Blueprint leads rather than Forge because the hero directly above is already
 * Forge. Opening on a second theme is what makes the section's claim visible
 * before anything is pressed.
 */
const DEFAULT_THEME = 'blueprint';

export function ThemeGallery() {
    const [selected, setSelected] = useState(DEFAULT_THEME);
    const current = THEME_SHOTS.find(theme => theme.id === selected) ?? THEME_SHOTS[0];

    return (
        <div className="theme-gallery">
            <div className="theme-gallery-controls" role="group" aria-label="Theme shown">
                {THEME_SHOTS.map(theme => (
                    <button
                        key={theme.id}
                        type="button"
                        className="theme-chip"
                        aria-pressed={theme.id === current.id}
                        onClick={() => setSelected(theme.id)}
                    >
                        {theme.name}
                    </button>
                ))}
            </div>
            <picture className="shot">
                <img
                    src={current.src}
                    width={THEME_SHOT_SIZE.width}
                    height={THEME_SHOT_SIZE.height}
                    alt={`A change’s task list in SpecForge with the ${current.name} theme`}
                    loading="lazy"
                    decoding="async"
                />
            </picture>
        </div>
    );
}
