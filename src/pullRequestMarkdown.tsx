// Pull-request content in the shared markdown renderer.
//
// Descriptions, conversation entries and review-thread comments are written by
// others, so they render in the renderer's pull-request mode, and that mode is
// the guard wherever they show: in the main window too, where no
// content-security policy stands behind it (`pull-request-viewer`:
// *Pull-Request Content Is Untrusted*, *Desktop Link Opener*; design D10). This
// module holds the mode's pieces: a remark plugin that drops template comments,
// and component overrides that make no `<img>`, draw no diagram and open links
// only by the rule below. Raw HTML needs nothing of its own: without
// `rehype-raw`, react-markdown renders it as text, so no element is ever made
// from it.
//
// It also holds what both modes share: the KaTeX and remark-math options, the
// fence helpers, and the renderer's memo comparison. It imports no stylesheet,
// so `bun test` can render these pieces through react-markdown, which is the
// only coverage they get: a frontend-only diff skips the mutation gate.

import { Fragment, createContext, useCallback, useContext, useMemo, useState } from "react"
import type { ComponentProps, ComponentType, ReactElement, ReactNode } from "react"
import type { Element, ElementContent } from "hast"
import type { Root, RootContent } from "mdast"
import type { Components, ExtraProps } from "react-markdown"
import { escapeText } from "./hiddenChars"
import { hrefScheme } from "./links"
import type { PullRequestReference } from "./types"
import { PullRequestContentImage } from "./components/PullRequestContentImage"
import { PrImageLinkRetries } from "./components/PullRequestLoadingContext"

/** KaTeX's non-trusting posture: an invalid expression renders its source
 * in place instead of throwing (`throwOnError`), a command that would emit
 * a live link or fetch an external resource — `\href` and friends — renders
 * inert instead (`trust`), and `strict: "ignore"` quiets KaTeX's console
 * warnings for benign non-strict LaTeX. `as const` narrows `strict` to the
 * literal type KaTeX's own options expect. rehype-katex's own `Options`
 * type omits `throwOnError` — it forces its own throwOnError:true-then-
 * false catch/retry internally regardless of what's passed here — so that
 * field is an inert passenger on this object as far as rehype-katex is
 * concerned, kept anyway so the options read as one posture.
 *
 * `errorColor` is a live token reference, not a colour: KaTeX interpolates
 * it verbatim into an inline `style` attribute, where the CSS variable
 * resolves against the active scheme. Every error path carries it — the
 * whole-expression `.katex-error` span, rehype-katex's own fence fallback
 * (`settings.errorColor || '#cc0000'`), and the red in-place text KaTeX
 * emits for an undefined or untrusted command *inside* otherwise-valid
 * math, which no class-based CSS override could reach. */
export const KATEX_OPTIONS = {
    throwOnError: false,
    trust: false,
    strict: "ignore",
    errorColor: "var(--warn)",
} as const

/** Math is delimited by `$$…$$` and ```math fences ONLY. A single-dollar
 * span is not mathematics: it stays literal text, dollar signs included.
 *
 * The reason is prose safety, not parser taste. With single-dollar math on
 * (remark-math's default, and GitHub's behaviour), an ordinary sentence
 * that mentions two prices — "costs $50 per seat and $60 with add-ons" —
 * has everything between the dollars eaten and re-typeset as an italic
 * formula. A spec-reading tool silently corrupting prose is a worse
 * failure than diverging from GitHub on inline math, and the divergence
 * costs the author one extra character per side.
 *
 * Inline math is unaffected as a capability: `$$…$$` embedded in a
 * sentence still renders inline. */
export const REMARK_MATH_OPTIONS = { singleDollarTextMath: false } as const

// ---- Template comments ---------------------------------------------------

/// One HTML comment, as CommonMark reads one: `<!-->`, `<!--->`, or `<!--`,
/// then text not containing `-->`, then `-->`.
const HTML_COMMENT = /^<!--(?:-?>|(?:(?!-->)[\s\S])*-->)$/

/// Whether an `html` node's value is one comment and nothing else. Whitespace
/// around it passes, because a block keeps its indentation and trailing spaces
/// in its value; a comment with anything else beside it, a second comment
/// included, does not, and stays on screen as text.
export function isHtmlComment(value: string): boolean {
    return HTML_COMMENT.test(value.trim())
}

/// Drops each `html` node whose whole value is a comment: the boilerplate of
/// pull-request templates. It edits the parsed tree and never the source text,
/// so a removal cannot join what stood around a comment into a fence, a link or
/// an image (`[docs]<!-- -->(guide.md)` stays text), and a comment inside code,
/// which is a code node rather than an `html` one, stays visible.
export function remarkDropHtmlComments() {
    return (tree: Root) => {
        const drop = (parent: { children: RootContent[] }) => {
            for (let index = parent.children.length - 1; index >= 0; index -= 1) {
                const child = parent.children[index]
                if (child.type === "html" && isHtmlComment(child.value)) {
                    parent.children.splice(index, 1)
                } else if ("children" in child) {
                    drop(child)
                }
            }
        }
        drop(tree)
    }
}

// ---- Links ---------------------------------------------------------------

/// What a link in pull-request content does (`pull-request-viewer`: *Desktop
/// Link Opener*):
///
/// - `open` — an absolute `http` or `https` URL with a host. It opens outside
///   the app: through the desktop's opener, or as an opener-isolated new tab in
///   the browser skin. `url` is the URL as parsed, and `host` is what an
///   image's label shows;
/// - `relative` — a reference with no scheme (a path, a fragment, a
///   network-path `//host/…`). It shows its target and opens nothing;
/// - `inert` — every other scheme (`mailto`, `javascript`, `file`, `data`, an
///   application's own), an `http` or `https` reference that does not parse,
///   and an empty href. It opens nothing.
export type PullRequestHref =
    | { kind: "open"; url: string; host: string }
    | { kind: "relative"; target: string }
    | { kind: "inert" }

const INERT: PullRequestHref = { kind: "inert" }

export function pullRequestHref(href: string): PullRequestHref {
    const scheme = hrefScheme(href)
    if (scheme === null) { return href === "" ? INERT : { kind: "relative", target: href } }
    if (scheme !== "http" && scheme !== "https") { return INERT }
    // For these two schemes a URL parses only with a host.
    try {
        const url = new URL(href)
        return { kind: "open", url: url.href, host: url.host }
    } catch {
        return INERT
    }
}

// ---- Fences ----------------------------------------------------------------

/// The text a hast node holds, its descendants' included.
export function textOf(node: ElementContent): string {
    if (node.type === "text") { return node.value }
    if (node.type === "element") { return node.children.map(textOf).join("") }
    return ""
}

/** The raw source of a fence whose info string is `language` (e.g.
 * "mermaid", "svg"), or null if this <pre> isn't one. Walks the <code>
 * child's own children rather than reading `node`'s text directly, so it
 * reconstructs the original source intact even when rehype-highlight has
 * shredded it into `hljs-*` token spans (every language `MarkdownView` does
 * not exempt from highlighting) — the span wrapping never alters the text
 * itself, only decorates ranges of it. */
export function fenceSource(node: Element | undefined, language: string): string | null {
    const code = node?.children.find(
        (child): child is Element => child.type === "element",
    )
    if (code?.tagName !== "code") { return null }

    const className = code.properties?.className
    if (!Array.isArray(className) || !className.includes(`language-${language}`)) {
        return null
    }

    return code.children.map(textOf).join("").trimEnd()
}

// ---- Suggested changes -----------------------------------------------------

/// A line ending as CommonMark reads one: CRLF, a lone CR or a lone LF. A
/// fence's text keeps the body's own, so a body written with lone CRs still
/// has lines.
const LINE_ENDING = /\r\n|\r|\n/
const LAST_LINE_ENDING = /(?:\r\n|\r|\n)$/

/// The lines of a `suggestion` fence, or null if this <pre> isn't one. The
/// fence's one closing newline is not a line; an empty fence, which suggests
/// removing the lines, has none.
export function suggestionFenceLines(node: Element | undefined): string[] | null {
    const code = node?.children.find(
        (child): child is Element => child.type === "element",
    )
    if (code?.tagName !== "code") { return null }
    const className = code.properties?.className
    if (!Array.isArray(className) || !className.includes("language-suggestion")) { return null }
    const text = code.children.map(textOf).join("").replace(LAST_LINE_ENDING, "")
    return text === "" ? [] : text.split(LINE_ENDING)
}

/// What a comment's host knows about the lines a suggested change in it would
/// replace (`pull-request-viewer`: *Suggested Changes Render as Changes*;
/// design D4). Outside any host, a `suggestion` fence is a fence like any
/// other.
interface SuggestionHostValue {
    /// The lines the comment is on, or null when they are not known: an
    /// outdated thread, a file not loaded, a comment on no line.
    replaced: readonly string[] | null
}

const SuggestionHostContext = createContext<SuggestionHostValue | null>(null)

/// Makes `children` a host of suggested changes against `lines`: a review
/// thread, a draft comment, or a Finish review entry. `lines` null still
/// makes it one, whose suggestions show their own lines alone.
export function SuggestionHost({
    lines,
    children,
}: {
    lines: readonly string[] | null
    children: ReactNode
}) {
    const value = useMemo(() => ({ replaced: lines }), [lines])
    return <SuggestionHostContext.Provider value={value}>{children}</SuggestionHostContext.Provider>
}

/// Whether `children` are already inside a suggestion host, so a reply in a
/// thread keeps its thread's lines rather than providing its own.
export function useInSuggestionHost(): boolean {
    return useContext(SuggestionHostContext) !== null
}

/// A suggested change as a small diff under "Suggested change": the lines it
/// replaces as removed, when its host knows them, then its own as added.
/// Every line is text: escaped by React, with any character that renders as
/// nothing shown as its code point, and nothing in it becomes markup.
export function SuggestionChange({
    added,
    replaced,
}: {
    added: readonly string[]
    replaced: readonly string[] | null
}) {
    return (
        <figure className="pr-suggestion">
            <figcaption className="pr-suggestion-heading">Suggested change</figcaption>
            {added.length === 0 && replaced === null ? (
                <p className="pr-suggestion-note">Removes the lines it comments on.</p>
            ) : (
                <pre className="pr-suggestion-lines">
                    <code>
                        {replaced?.map((text, index) => (
                            <SuggestionLine key={`old-${index}`} kind="removed" text={text} />
                        ))}
                        {added.map((text, index) => (
                            <SuggestionLine key={`new-${index}`} kind="added" text={text} />
                        ))}
                    </code>
                </pre>
            )}
        </figure>
    )
}

function SuggestionLine({ kind, text }: { kind: "removed" | "added"; text: string }) {
    return (
        <span className={`pr-suggestion-line pr-suggestion-line--${kind}`}>
            <span className="pr-suggestion-marker" aria-hidden="true">{kind === "removed" ? "-" : "+"}</span>
            <span className="sr-only pr-suggestion-said">{kind === "removed" ? "Removed: " : "Added: "}</span>
            {escapeText(text).segments.map((segment, index) =>
                segment.kind === "text" ? (
                    <Fragment key={index}>{segment.text}</Fragment>
                ) : (
                    <span key={index} className="diff-escape diff-escape--warns">{segment.label}</span>
                ),
            )}
        </span>
    )
}

/// A `suggestion` fence: inside a suggestion host, its change against the
/// host's lines; anywhere else, the fence the host would draw for any other.
function SuggestionFence({ lines, fallback }: { lines: readonly string[]; fallback: ReactNode }) {
    const host = useContext(SuggestionHostContext)
    if (host === null) { return fallback }
    return <SuggestionChange added={lines} replaced={host.replaced} />
}

/// One fenced block of a comment's Markdown, as `suggestionBlocks` reads it.
interface OpenFence {
    marker: string
    indent: number
    suggestion: boolean
    lines: string[]
}

/// A comment's `suggestion` fences, each as its lines, and its text with them
/// taken out, for a place that shows a comment as an excerpt rather than
/// rendered, as the Finish review sheet does. It reads fences as CommonMark
/// does at the top level of a body (up to three spaces of indent, three or
/// more backticks or tildes, closed by a run of the same character at least
/// as long, or by the end of the body), so a `suggestion` fence quoted inside
/// another fence is not one. Its info string is the renderer's: micromark
/// ends the language at the first space or tab, and the code element takes
/// the first word of that, split on any white space (U+2028 included).
export function suggestionBlocks(body: string): { prose: string; suggestions: string[][] } {
    const prose: string[] = []
    const suggestions: string[][] = []
    let open: OpenFence | null = null
    for (const line of body.split(LINE_ENDING)) {
        if (open === null) {
            const start = /^( {0,3})(`{3,}|~{3,})([^]*)$/.exec(line)
            if (start && !(start[2][0] === "`" && start[3].includes("`"))) {
                const language = /^[ \t]*([^ \t]*)/.exec(start[3])?.[1] ?? ""
                const info = language.split(/\s+/)[0] ?? ""
                open = { marker: start[2], indent: start[1].length, suggestion: info === "suggestion", lines: [] }
                if (!open.suggestion) { prose.push(line) }
                continue
            }
            prose.push(line)
            continue
        }
        const close = /^ {0,3}(`{3,}|~{3,})[ \t]*$/.exec(line)
        if (close && close[1][0] === open.marker[0] && close[1].length >= open.marker.length) {
            if (open.suggestion) { suggestions.push(open.lines) } else { prose.push(line) }
            open = null
            continue
        }
        if (open.suggestion) {
            open.lines.push(line.replace(new RegExp(`^ {0,${open.indent}}`), ""))
        } else {
            prose.push(line)
        }
    }
    if (open?.suggestion) { suggestions.push(open.lines) }
    return { prose: prose.join("\n").trim(), suggestions }
}

// ---- Component overrides -------------------------------------------------

/// Where an openable link goes, per host.
export interface PullRequestLinkHost {
    /// The browser skin, where an openable link is a new, opener-isolated tab
    /// and nothing reaches the serving host.
    web: boolean
    /// The desktop's one way out of pull-request content:
    /// `openPullRequestLink(reference, href)`, never `openArtifactLink`.
    open: (href: string) => void
}

/// True beneath a link of the content, so an image there becomes part of that
/// link rather than a link of its own.
const InsideLink = createContext(false)

/// One link of the content, by the rule above, around `children`.
function contentLink(
    link: PullRequestHref,
    host: PullRequestLinkHost,
    children: ReactNode,
): ReactElement {
    const onClick = link.kind === "open" && !host.web
        ? (event: { preventDefault(): void }) => { event.preventDefault(); host.open(link.url) }
        : undefined
    return <ContentLink link={link} host={host} onClick={onClick}>{children}</ContentLink>
}

function ContentLink({ link, host, children, onClick }: {
    link: PullRequestHref; host: PullRequestLinkHost; children: ReactNode
    onClick?: (event: { preventDefault(): void }) => void
}) {
    const [controls, setControls] = useState<ReadonlyMap<string, ReactNode>>(() => new Map())
    const register = useCallback((id: string, control: ReactNode | null) => {
        setControls(previous => {
            if ((previous.get(id) ?? null) === control) { return previous }
            const next = new Map(previous)
            if (control === null) { next.delete(id) } else { next.set(id, control) }
            return next
        })
    }, [])
    const inner = <InsideLink.Provider value={true}>{children}</InsideLink.Provider>
    let rendered: ReactElement
    if (link.kind === "open") {
        rendered = host.web ? (
            <a
                href={link.url}
                target="_blank"
                rel="noopener noreferrer"
                className="markdown-link markdown-link--external"
            >
                {inner}
            </a>
        ) : (
            <a
                href={link.url}
                className="markdown-link markdown-link--external"
                onClick={onClick}
            >
                {inner}
            </a>
        )
    } else {
    // No anchor and no href, so nothing opens it by any interaction: not a
    // middle-click and not a context menu. The same dimmed span the browser
    // skin gives a workspace-file link, with a relative target in its tooltip.
    rendered = (
        <span
            className="markdown-link markdown-link--unavailable"
            title={link.kind === "relative" ? link.target : undefined}
        >
            {inner}
        </span>
    )
    }
    return <PrImageLinkRetries.Provider value={register}>
        {rendered}
        {[...controls].map(([id, control]) => <Fragment key={id}>{control}</Fragment>)}
    </PrImageLinkRetries.Provider>
}

/// What an image shows instead of itself: its alt text, or "image" when it has
/// none, and the host its source names, when it names one.
function imageLabel(alt: string, host: string | null): ReactElement {
    return (
        <span className="markdown-image">
            {alt === "" ? "image" : alt}
            {host !== null && " "}
            {host !== null && <span className="markdown-image-host">({host})</span>}
        </span>
    )
}

/// An image, which never becomes an `<img>`: a remote image is a tracking pixel
/// that tells its author when, and from where, the pull request was read. On
/// its own it becomes a link to its source, by the rule any link follows;
/// inside a link it becomes part of that link's label, with no link or handler
/// of its own, so one activation opens one destination.
function ContentImage({
    src,
    alt,
    host,
}: {
    src: string
    alt: string
    host: PullRequestLinkHost
}) {
    const insideLink = useContext(InsideLink)
    const link = pullRequestHref(src)
    const label = imageLabel(alt, link.kind === "open" ? link.host : null)
    const fallback = insideLink ? label : contentLink(link, host, label)
    return <PullRequestContentImage source={src} alt={alt} insideLink={insideLink} fallback={fallback} />
}

/// How the host draws a fence this mode leaves alone: the workspace renderer's
/// own `pre`, so an `svg` fence keeps its inert image rendering (`spec-browser`:
/// *SVG Fence Rendering*).
export type FenceRenderer = ComponentType<ComponentProps<"pre"> & ExtraProps>

function PlainFence({ node: _node, children, ...props }: ComponentProps<"pre"> & ExtraProps) {
    return <pre {...props}>{children}</pre>
}

/// The pull-request mode's overrides for react-markdown's `components`: links
/// by the rule above, images that never become `<img>`, every `mermaid`
/// fence shown as its plain, unhighlighted source, and a `suggestion` fence
/// shown as a change inside a suggestion host. A diagram is never drawn,
/// because the diagram engine fetches any remote image a diagram declares
/// while laying it out, whatever its security level. Every other fence goes to
/// `Fence`, a plain `<pre>` unless the host gives its own.
export function pullRequestComponents(
    host: PullRequestLinkHost,
    Fence: FenceRenderer = PlainFence,
) {
    return {
        a: ({ href, children }: ComponentProps<"a"> & ExtraProps) =>
            contentLink(pullRequestHref(href ?? ""), host, children),
        img: ({ src, alt }: ComponentProps<"img"> & ExtraProps) => (
            <ContentImage src={typeof src === "string" ? src : ""} alt={alt ?? ""} host={host} />
        ),
        pre: (props: ComponentProps<"pre"> & ExtraProps) => {
            const suggestion = suggestionFenceLines(props.node)
            if (suggestion !== null) {
                return <SuggestionFence lines={suggestion} fallback={<Fence {...props} />} />
            }
            const mermaid = fenceSource(props.node, "mermaid")
            if (mermaid === null) { return <Fence {...props} /> }
            return (
                <pre>
                    <code className="language-mermaid">{mermaid}</code>
                </pre>
            )
        },
    } satisfies Components
}

// ---- The renderer's memo ---------------------------------------------------

/// Whether `MarkdownView` may skip a render: every prop unchanged by identity,
/// as React's own comparison has it, except the pull-request mode's
/// `pullRequest` reference, compared by its fields. Every other prop is a
/// primitive, a ref or a stable callback; the reference is a value, and a view
/// that builds an equal one on each of its renders would otherwise re-run
/// remark, rehype and KaTeX over every comment it shows, each time.
///
/// Nothing else the renderer holds varies per render any more: its overrides
/// are module-level components merged once per reference, and its link-failure
/// indication renders on its own. So a render this comparison lets through
/// reparses the content but keeps every unchanged block's element
/// (`spec-browser`: *Rendered Blocks Survive Document Re-renders*).
export function sameMarkdownViewProps(prev: object, next: object): boolean {
    const before = prev as Record<string, unknown>
    const after = next as Record<string, unknown>
    const keys = new Set([...Object.keys(before), ...Object.keys(after)])
    keys.delete("pullRequest")
    for (const key of keys) {
        if (!Object.is(before[key], after[key])) { return false }
    }
    return sameReferenceFields(
        before.pullRequest as PullRequestReference | undefined,
        after.pullRequest as PullRequestReference | undefined,
    )
}

/// Field by field and exactly, so a reference respelt in another case renders
/// again and its links open under the spelling now shown.
function sameReferenceFields(
    a: PullRequestReference | undefined,
    b: PullRequestReference | undefined,
): boolean {
    if (a === undefined || b === undefined) { return a === b }
    return (
        a.provider === b.provider &&
        a.owner === b.owner &&
        a.repo === b.repo &&
        a.number === b.number
    )
}
