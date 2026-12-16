/// Hand-rolled inline SVG icons. Kept here to stay dependency-free —
/// the surface we need is small enough that vendoring Lucide would be
/// overkill. All icons use a 24×24 viewBox, currentColor, and 1.5 stroke.

interface IconProps {
    width?: number
    height?: number
    className?: string
    title?: string
}

function Svg({
    width = 14,
    height = 14,
    className,
    title,
    children,
}: IconProps & { children: React.ReactNode }) {
    return (
        <svg
            xmlns="http://www.w3.org/2000/svg"
            width={width}
            height={height}
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            strokeWidth="1.5"
            strokeLinecap="round"
            strokeLinejoin="round"
            className={className}
            aria-hidden={title ? undefined : true}
            role={title ? "img" : undefined}
        >
            {title && <title>{title}</title>}
            {children}
        </svg>
    )
}

export function ExpandSidebar(props: IconProps) {
    return (
        <Svg {...props}>
            <rect x="3" y="4" width="18" height="16" rx="2" />
            <path d="M9 4v16m5-11 3 3-3 3" />
        </Svg>
    )
}

export function ChevronRight(props: IconProps) {
    return (
        <Svg {...props}>
            <polyline points="9 6 15 12 9 18" />
        </Svg>
    )
}

/// Five-point star (Lucide `star`). `filled` swaps outline ink for a solid
/// currentColor fill — the favorited state of the change-row star toggle.
export function Star({
    filled,
    ...props
}: IconProps & { filled?: boolean }) {
    return (
        <Svg {...props}>
            <polygon
                points="12 2 15.09 8.26 22 9.27 17 14.14 18.18 21.02 12 17.77 5.82 21.02 7 14.14 2 9.27 8.91 8.26 12 2"
                fill={filled ? "currentColor" : "none"}
            />
        </Svg>
    )
}

export function ChevronLeft(props: IconProps) {
    return (
        <Svg {...props}>
            <polyline points="15 6 9 12 15 18" />
        </Svg>
    )
}

export function ChevronDown(props: IconProps) {
    return (
        <Svg {...props}>
            <polyline points="6 9 12 15 18 9" />
        </Svg>
    )
}

/// Arrow up from a line (Lucide `arrow-up-from-line`): show the hidden lines
/// above a hunk.
export function ExpandUp(props: IconProps) {
    return (
        <Svg {...props}>
            <path d="m18 9-6-6-6 6" />
            <path d="M12 3v14" />
            <path d="M5 21h14" />
        </Svg>
    )
}

/// Arrow down from a line (Lucide `arrow-down-from-line`): show the hidden
/// lines below a hunk.
export function ExpandDown(props: IconProps) {
    return (
        <Svg {...props}>
            <path d="M19 3H5" />
            <path d="M12 21V7" />
            <path d="m6 15 6 6 6-6" />
        </Svg>
    )
}

/// Two arrows parting at a dashed line (Lucide `unfold-vertical`): show every
/// hidden line of a gap.
export function ExpandAll(props: IconProps) {
    return (
        <Svg {...props}>
            <path d="M12 22v-6" />
            <path d="M12 8V2" />
            <path d="M4 12H2" />
            <path d="M10 12H8" />
            <path d="M16 12h-2" />
            <path d="M22 12h-2" />
            <path d="m15 19-3 3-3-3" />
            <path d="m15 5-3-3-3 3" />
        </Svg>
    )
}

/// Gear (Lucide `settings`). Paired with a text label in the sidebar
/// footer so the 8-tooth silhouette has room to read at 18px+.
export function Settings(props: IconProps) {
    return (
        <Svg {...props}>
            <path d="M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z" />
            <circle cx="12" cy="12" r="3" />
        </Svg>
    )
}

/// Four-panel grid (Lucide `layout-dashboard`). Paired with a text label in
/// the sidebar header, mirroring the Settings footer entry.
export function Dashboard(props: IconProps) {
    return (
        <Svg {...props}>
            <rect x="3" y="3" width="7" height="9" rx="1" />
            <rect x="14" y="3" width="7" height="5" rx="1" />
            <rect x="14" y="12" width="7" height="9" rx="1" />
            <rect x="3" y="16" width="7" height="5" rx="1" />
        </Svg>
    )
}

/// Archive box (Lucide `archive`). Paired with a text label in the sidebar
/// footer, above the Settings entry.
export function Archive(props: IconProps) {
    return (
        <Svg {...props}>
            <rect width="20" height="5" x="2" y="3" rx="1" />
            <path d="M4 8v11a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8" />
            <path d="M10 12h4" />
        </Svg>
    )
}

export function Close(props: IconProps) {
    return (
        <Svg {...props}>
            <line x1="6" y1="6" x2="18" y2="18" />
            <line x1="18" y1="6" x2="6" y2="18" />
        </Svg>
    )
}

export function Check(props: IconProps) {
    return (
        <Svg {...props}>
            <polyline points="5 13 10 18 19 7" />
        </Svg>
    )
}

export function Circle(props: IconProps) {
    return (
        <Svg {...props}>
            <circle cx="12" cy="12" r="8" />
        </Svg>
    )
}

/// A divided outline, distinct from both an empty circle and a done check.
export function PartialCircle(props: IconProps) {
    return (
        <Svg {...props}>
            <circle cx="12" cy="12" r="8" />
            <path d="M12 4v16" />
        </Svg>
    )
}

export function RotateCcw(props: IconProps) {
    return (
        <Svg {...props}>
            <path d="M3 10a9 9 0 1 1 2 8M3 4v6h6" />
        </Svg>
    )
}

export function Minus(props: IconProps) {
    return (
        <Svg {...props}>
            <path d="M5 12h14" />
        </Svg>
    )
}

export function HelpCircle(props: IconProps) {
    return (
        <Svg {...props}>
            <circle cx="12" cy="12" r="9" />
            <path d="M9.1 9a3 3 0 0 1 5.8 1c0 2-3 2-3 4M12 17h.01" />
        </Svg>
    )
}

/// Opens a rendered figure in the maximized view (spec-browser → Maximized
/// Figure View). Arrows breaking out of two opposite corners — the
/// conventional "expand", distinct from the `FitToView` frame below, which
/// pulls a figure back inside its bounds.
export function Maximize(props: IconProps) {
    return (
        <Svg {...props}>
            <polyline points="15 3 21 3 21 9" />
            <polyline points="9 21 3 21 3 15" />
            <line x1="21" y1="3" x2="14" y2="10" />
            <line x1="3" y1="21" x2="10" y2="14" />
        </Svg>
    )
}

/// Opens the current document in its own reader window (`reader-window` →
/// Launching a Reader Window). A pane with an arrow leaving it — the
/// conventional "open in a new window", deliberately distinct from
/// `Maximize`, which expands a figure in place rather than detaching it.
export function OpenInWindow(props: IconProps) {
    return (
        <Svg {...props}>
            <path d="M13 3h8v8" />
            <line x1="21" y1="3" x2="11" y2="13" />
            <path d="M19 14v5a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7a2 2 0 0 1 2-2h5" />
        </Svg>
    )
}

export function ZoomIn(props: IconProps) {
    return (
        <Svg {...props}>
            <circle cx="11" cy="11" r="7" />
            <line x1="16" y1="16" x2="21" y2="21" />
            <line x1="11" y1="8" x2="11" y2="14" />
            <line x1="8" y1="11" x2="14" y2="11" />
        </Svg>
    )
}

export function ZoomOut(props: IconProps) {
    return (
        <Svg {...props}>
            <circle cx="11" cy="11" r="7" />
            <line x1="16" y1="16" x2="21" y2="21" />
            <line x1="8" y1="11" x2="14" y2="11" />
        </Svg>
    )
}

/// Returns a maximized figure to the scale at which it is wholly visible.
/// Four corner brackets reading as a frame the figure is fitted back into.
export function FitToView(props: IconProps) {
    return (
        <Svg {...props}>
            <polyline points="3 9 3 3 9 3" />
            <polyline points="15 3 21 3 21 9" />
            <polyline points="21 15 21 21 15 21" />
            <polyline points="9 21 3 21 3 15" />
        </Svg>
    )
}

/// Completion mark — the row grammar's "done" fill, the symmetric partner to
/// the in-progress task-progress meter. A solid disc with a knocked-out check;
/// colours resolve from `.completion-mark` in src/styles/base.css (disc `--ok-strong`, check
/// punched through in `--surface`). Larger than a 4px status dot and carrying
/// an interior check, so it never reads as a status dot. Does NOT use the `Svg`
/// wrapper: the disc is filled (not a `currentColor` stroke) and its two parts
/// take different tokens.
export function CompletionMark({
    width = 15,
    height = 15,
    className,
    title,
}: IconProps) {
    return (
        <svg
            xmlns="http://www.w3.org/2000/svg"
            width={width}
            height={height}
            viewBox="0 0 24 24"
            className={`completion-mark${className ? ` ${className}` : ""}`}
            aria-hidden={title ? undefined : true}
            role={title ? "img" : undefined}
        >
            {title && <title>{title}</title>}
            <circle className="completion-mark-disc" cx="12" cy="12" r="10" />
            <polyline
                className="completion-mark-check"
                points="7.5 12.5 10.5 15 16.5 8.5"
            />
        </svg>
    )
}

/// Filled circle — for emphatic state indicators (e.g. activity badges).
/// Renders solid in currentColor with no stroke.
export function DotFilled({ width = 14, height = 14, className, title }: IconProps) {
    return (
        <svg
            xmlns="http://www.w3.org/2000/svg"
            width={width}
            height={height}
            viewBox="0 0 24 24"
            fill="currentColor"
            stroke="none"
            className={className}
            aria-hidden={title ? undefined : true}
            role={title ? "img" : undefined}
        >
            {title && <title>{title}</title>}
            <circle cx="12" cy="12" r="4" />
        </svg>
    )
}

/// Outlined circle — neutral / absent indicator.
export function DotOutline(props: IconProps) {
    return (
        <Svg {...props}>
            <circle cx="12" cy="12" r="4" />
        </Svg>
    )
}

/// Task checkbox "done" glyph — the markdown view's squared sibling of the
/// completion mark: a solid rounded square with a knocked-out check, using
/// the same check geometry, stroke-width, and cap/join style as
/// `.completion-mark-check` so the two "done" marks read as one family.
/// Colours resolve from `.task-check-mark-box` / `.task-check-mark-check`
/// in src/styles/base.css (box fill `--ok-strong`, check punched through in `--bg` —
/// the plane every `.markdown-view` surface sits on, unlike the sidebar
/// tree's `--surface` plane). Does NOT use the `Svg` wrapper: the box is
/// filled (not a `currentColor` stroke) and its two parts take different
/// tokens.
export function TaskCheckMark({
    width = 16,
    height = 16,
    className,
    title,
}: IconProps) {
    return (
        <svg
            xmlns="http://www.w3.org/2000/svg"
            width={width}
            height={height}
            viewBox="0 0 24 24"
            className={className}
            aria-hidden={title ? undefined : true}
            role={title ? "img" : undefined}
        >
            {title && <title>{title}</title>}
            <rect
                className="task-check-mark-box"
                x="3"
                y="3"
                width="18"
                height="18"
                rx="4.5"
            />
            <polyline
                className="task-check-mark-check"
                points="7.5 12.5 10.5 15 16.5 8.5"
            />
        </svg>
    )
}

export function CheckSquare(props: IconProps) {
    return (
        <Svg {...props}>
            <rect x="4" y="4" width="16" height="16" rx="2" />
            <polyline points="8 12 11 15 16 9" />
        </Svg>
    )
}

export function Square(props: IconProps) {
    return (
        <Svg {...props}>
            <rect x="4" y="4" width="16" height="16" rx="2" />
        </Svg>
    )
}

/// A pull request (Lucide `git-pull-request`): a branch arriving at another.
/// Leads a pull-request row in the workspace tree, and a top-level row's
/// pull-request count.
export function PullRequest(props: IconProps) {
    return (
        <Svg {...props}>
            <circle cx="18" cy="18" r="3" />
            <circle cx="6" cy="6" r="3" />
            <path d="M13 6h3a2 2 0 0 1 2 2v7" />
            <line x1="6" x2="6" y1="9" y2="21" />
        </Svg>
    )
}

/// A speech bubble: an unresolved review conversation on a GitHub pull-request
/// row. Sits where the BitBucket row's task count does, so it is drawn at the
/// same weight.
export function CommentIcon(props: IconProps) {
    return (
        <Svg {...props}>
            <path d="M20 14a2 2 0 0 1-2 2H9l-5 4V6a2 2 0 0 1 2-2h12a2 2 0 0 1 2 2z" />
        </Svg>
    )
}

/// Read again: two arrows chasing round a circle. Distinct from `RotateCcw`,
/// which marks a file changed since it was viewed.
export function Refresh(props: IconProps) {
    return (
        <Svg {...props}>
            <path d="M20 11a8 8 0 0 0-14.3-4.5L4 8M4 4v4h4M4 13a8 8 0 0 0 14.3 4.5L20 16M20 20v-4h-4" />
        </Svg>
    )
}

/// Leaves SpecForge for a page elsewhere: an arrow out of a box.
export function ExternalLink(props: IconProps) {
    return (
        <Svg {...props}>
            <path d="M14 4h6v6M20 4l-9 9M18 14v5a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1h5" />
        </Svg>
    )
}
