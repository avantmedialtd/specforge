// Two marks the sidebar's change row and the detail pane's change header both
// render, kept in one module so the two surfaces cannot drift.
//
// They are visible at the same time and routinely describe the same change:
// the row's progress meter and the Tasks tab's are fed by the same counts
// (`spec-browser`: *Artifact Tab Strip in the Change Header* — "the same rule
// the change row applies, fed by the same counts, so the two never disagree on
// one screen"), and the divergence label moved from the instance row to the
// instance switcher while staying the same label (*Per-Instance Divergence
// Label*).

import type { DivergenceLabel } from "../types"

/// Task-progress meter — a fixed-width outlined track with an --ok fill whose
/// width is completed/total. Renders no inline digits; the exact count lives
/// in the `title` tooltip and the `progressbar` aria attributes. Renders
/// nothing when there are no parseable tasks.
///
/// A full meter is a state of its own (`task-progress--complete`, the done
/// green), and an unfinished one never fills past `IN_PROGRESS_CEILING`, so
/// "one task left" is not drawn as "done". A host that marks completion some
/// other way (a tab's ✓) still hides the meter at 100%; the tree's rows show
/// it, so a row's tasks are always the meter and a check on a row is always
/// its build (`visual-identity`: *Task Progress Meter*).
export function TaskProgress({
    completed,
    total,
    label = `${completed} of ${total} tasks`,
}: {
    completed: number
    total: number
    /// Hosts with a different work unit can reuse the same themed meter.
    label?: string
}) {
    if (total <= 0) { return null }
    const complete = completed >= total
    const fraction = complete
        ? 1
        : Math.max(0, Math.min(IN_PROGRESS_CEILING, completed / total))
    return (
        <span
            className={`task-progress${complete ? " task-progress--complete" : ""}`}
            role="progressbar"
            aria-valuemin={0}
            aria-valuemax={total}
            aria-valuenow={completed}
            aria-label={label}
            title={label}
        >
            <span
                className="task-progress-fill"
                style={{ width: `${fraction * 100}%` }}
            />
        </span>
    )
}

/// The widest an unfinished meter is drawn.
const IN_PROGRESS_CEILING = 0.88

/// The `[diverged]` / `[stale]` label for one instance — on the change row for
/// a singleton, in the change header's switcher for a change living in several
/// worktrees (`spec-browser`: *Per-Instance Divergence Label*).
export function DivergenceChip({ label }: { label: DivergenceLabel }) {
    const text = label === "diverged" ? "diverged" : "stale"
    const tone = label === "diverged" ? "chip--warn" : "chip--muted"
    const title =
        label === "diverged"
            ? "Differs from the default branch's copy of this change"
            : "This change is already archived on the default branch"
    return (
        <span className={`chip ${tone}`} title={title}>
            {text}
        </span>
    )
}
