import { Fragment, memo, useMemo, useState, type ReactNode } from "react"
import { languageFor, tokenise } from "../diffHighlight"
import { decodeSide, imageDetails } from "../diffImage"
import type { ImageSide, WorkspacePreview } from "../types"
import { EmptyState } from "./EmptyState"
import { ObjectImage } from "./ObjectImage"
import { SvgBlock } from "./SvgBlock"

function Source({ path, body }: { path: string; body: string }) {
    // Keep a large or minified file to one text node. Tokenising it can cost
    // many more DOM nodes than there are lines.
    const language = languageFor(path.toLowerCase())
    const lines = language && body.length <= 100_000
        ? tokenise(body.split("\n"), language)
        : null
    return (
        <pre className="file-source" tabIndex={0} aria-label={path}>
            <code className="hljs">{lines ? lines.map((line, index) => (
                <Fragment key={index}>
                    {index > 0 && "\n"}
                    {line.map(({ text, scopes }, i) => (
                        <Fragment key={i}>
                            {scopes.reduceRight<ReactNode>(
                                (child, scope) => <span className={scope}>{child}</span>,
                                text,
                            )}
                        </Fragment>
                    ))}
                </Fragment>
            )) : body}</code>
        </pre>
    )
}

function Raster({ path, side }: { path: string; side: ImageSide }) {
    const decoded = useMemo(() => decodeSide(side), [side])
    const [failed, setFailed] = useState<ImageSide | null>(null)
    if (decoded.kind !== "image" || failed === side) {
        return <EmptyState title="Preview unavailable" body="This image couldn't be decoded." />
    }
    return (
        <figure className="file-image">
            <ObjectImage image={decoded.image} alt={path} onError={() => setFailed(side)} />
            <figcaption>{imageDetails(decoded.image)}</figcaption>
        </figure>
    )
}

export const FilePreview = memo(function FilePreview({ path, preview }: {
    path: string
    preview: Exclude<WorkspacePreview, { kind: "markdown" }>
}) {
    switch (preview.kind) {
        case "image":
            return <Raster path={path} side={preview.image} />
        case "unsupported":
            return <EmptyState title="Preview unavailable" body={preview.reason} />
        case "text": {
            if (!preview.body) { return <div className="detail-pane-status">Empty file</div> }
            const source = <Source path={path} body={preview.body} />
            return /\.svg$/i.test(path) ? (
                <div className="markdown-view">
                    <SvgBlock source={preview.body} fallback={source} />
                </div>
            ) : source
        }
    }
})
