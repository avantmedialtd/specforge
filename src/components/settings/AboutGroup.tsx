import { useId, useState } from "react"
import { prettifyError } from "../errors"
import { SettingsRow } from "./SettingsRow"

/// Settings → About (`settings-view`: *The About Group Shows the Licences*):
/// the notices of the software SpecForge contains, and of its fonts. Offered on
/// both hosts, since each serves the same bundle.
export function AboutGroup() {
    return (
        <section className="settings-section">
            <LicenceRow
                title="Third-party licences"
                description="Copyright notices and licences of the open-source software SpecForge contains."
                load={() => import("../../assets/licences/THIRD-PARTY.txt?raw")}
            />
            <LicenceRow
                title="Font licences"
                description="Copyright notices and licences of the fonts SpecForge bundles."
                load={() => import("../../assets/fonts/LICENCES.txt?raw")}
            />
        </section>
    )
}

interface LicenceRowProps {
    title: string
    description: string
    load: () => Promise<{ default: string }>
}

/// One licence text behind a control (*The Licence Controls Are Accessible*).
/// The text is a chunk of the bundle, fetched when first asked for, so it is
/// there offline and costs nothing until opened.
export function LicenceRow({ title, description, load }: LicenceRowProps) {
    const [open, setOpen] = useState(false)
    const [text, setText] = useState<string | null>(null)
    const [error, setError] = useState<string | null>(null)
    const titleId = useId()
    const textId = useId()

    const toggle = () => {
        setOpen(!open)
        if (open || text !== null) { return }
        setError(null)
        load()
            .then((file) => setText(file.default))
            .catch((err) => {
                setOpen(false)
                setError(`Couldn't load the licences. Reload the page to try again — ${prettifyError(err)}`)
            })
    }

    return (
        <>
            <SettingsRow
                title={title}
                titleId={titleId}
                description={description}
                error={error}
                control={
                    <button
                        type="button"
                        className="btn-secondary"
                        aria-expanded={open}
                        aria-controls={textId}
                        aria-describedby={titleId}
                        onClick={toggle}
                    >
                        {open ? "Hide licences" : "Show licences"}
                    </button>
                }
            />
            <div id={textId} hidden={!open}>
                {open && text !== null && (
                    // Focusable, so the keyboard can scroll it.
                    <pre className="licence-text" role="region" aria-labelledby={titleId} tabIndex={0}>
                        {text}
                    </pre>
                )}
            </div>
        </>
    )
}
