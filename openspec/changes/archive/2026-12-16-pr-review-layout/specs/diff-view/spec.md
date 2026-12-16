## MODIFIED Requirements

### Requirement: The Layout Choice Is Per Surface

The diff view SHALL offer the choice between its layouts as a two-option radio group, labelled "Unified" and "Side by side", in the view's toolbar. The view SHALL own the control, so every host offers the same choice. The control SHALL have text labels and SHALL be visible at rest, never revealed on hover, except where *Narrow Views Fall Back to Unified* hides it on a touch device (see the *Essential Controls Are Discoverable Without Hover* requirement in the `touch-input` capability). No keyboard shortcut, menu item or Settings row SHALL choose the layout.

The choice SHALL be per-surface view state and never an application setting. It SHALL be stored under `specforge.diffLayout` in the surface's own `localStorage`: every desktop window shares one origin and so one choice, each browser that opens a served instance keeps its own, and a choice made on one surface never changes another's. Side by side SHALL be stored as exactly `split`; any other stored value, and no value, SHALL read as unified, the default.

A switch SHALL apply at once to the view where it is made, and SHALL be stored. Every diff the surface opens afterwards (another commit, or a pull request opened or reloaded, in the center pane or in a window of its own) SHALL start in the stored layout. A view already open SHALL keep its layout until the reader switches it there or it opens another commit or pull request, and a re-read of the same pull request SHALL keep it; a switch in one window therefore SHALL NOT re-lay out a view open in another.

Reads and writes of the stored choice SHALL be best-effort: a read that fails SHALL read as unified, and a write that fails SHALL keep the choice for the view where it was made only.

The layout SHALL NOT be part of the Address or of any window's URL (see the *Addressable Viewing State* requirement in the `view-routing` capability).

#### Scenario: Unified is the default

- **WHEN** a surface that has never stored a layout opens a commit's diff
- **THEN** the diff renders unified, with "Unified" checked

#### Scenario: A switch applies at once and is remembered

- **WHEN** the reader chooses "Side by side" in commit detail, in a view whose sections column is 120 ch wide, and then opens another commit
- **THEN** the first commit's diff re-lays out side by side at once
- **AND** the second commit's diff opens side by side
- **AND** `specforge.diffLayout` holds `split` in that surface's `localStorage`

#### Scenario: The choice survives a restart

- **WHEN** the reader chooses side by side in the desktop app, quits, relaunches it and opens a commit
- **THEN** the commit's diff opens side by side

#### Scenario: Surfaces keep their own choice

- **WHEN** side by side is stored in the desktop app and the reader chooses unified in a phone's browser tab of a served instance
- **THEN** the desktop app's next diff still opens side by side
- **AND** no application setting changes

#### Scenario: An open view keeps its layout

- **WHEN** two tabs of one served instance show commit detail in unified, and the reader chooses side by side in the first
- **THEN** the second tab's diff stays unified
- **AND** the next commit the second tab opens starts side by side

#### Scenario: A re-read keeps the open view's layout

- **WHEN** a pull request's diff is open side by side in one window, unified is then chosen in another window of the same surface, and the pull request is re-read in the first window
- **THEN** the first window's diff stays side by side

#### Scenario: Only exactly split reads as side by side

- **WHEN** the stored value is `Split`, `split ` or `side-by-side`
- **THEN** a diff opens unified

#### Scenario: A failed write keeps the choice for the view only

- **WHEN** the reader chooses side by side and the store refuses the write
- **THEN** the view re-lays out side by side
- **AND** the next diff the surface opens starts in the layout stored before

#### Scenario: The layout is in no address

- **WHEN** the reader switches the layout
- **THEN** the Address and the window's URL are unchanged

#### Scenario: The layout is chosen only in the diff view

- **WHEN** the reader opens Settings or the application menu
- **THEN** neither offers a choice of diff layout

### Requirement: Narrow Views Fall Back to Unified

Side by side SHALL be in effect only while it is chosen and the file sections are wide enough for two columns. The width SHALL be that of the column the file sections occupy, never the window's, measured in `ch` of the code font, so the thresholds follow the code font's size and the zoom. Side by side SHALL come into effect at 104 ch and leave below 96 ch. Each time the width or the choice changes, with $$w$$ the width, chosen meaning side by side is the chosen layout, $$s$$ whether side by side was in effect until then and $$s'$$ whether it is from then on:

$$s' \iff \text{chosen} \wedge \big(w \ge 104 \;\vee\; (s \wedge w \ge 96)\big)$$

The gap between the two thresholds keeps a scrollbar that appears after a switch from flipping the layout straight back.

The width SHALL be known before the rows first paint, so a diff never paints in one layout and then flips to the other as it opens, and SHALL be kept current as the column or the code font's size changes.

While the fallback holds, the control SHALL keep "Side by side" checked and SHALL say "Too narrow — showing unified", as visible text that is also the control's accessible description; on a device whose primary pointer is coarse, where the view cannot be widened by the reader, the control SHALL instead be hidden while side by side could not apply, judged by the width side by side would get (with any navigator folded away), whichever layout is chosen, and SHALL show again, with the stored choice, once the view is wide enough. The stored choice SHALL NOT be rewritten, so widening the view brings side by side back.

While side by side is chosen, the navigator SHALL also fold above the sections wherever keeping it beside them would leave the sections column under 104 ch, so widening the view never turns side by side off. That SHALL be decided from the view's width less the navigator's and the gap beside it, measured in the code font's `ch` like the thresholds, never in the view's own font.

#### Scenario: Side by side holds between the thresholds

- **WHEN** side by side is chosen and in effect at a sections width of 110 ch, and the column narrows to 100 ch
- **THEN** side by side stays in effect
- **WHEN** the column narrows to 95 ch
- **THEN** the view shows unified
- **WHEN** the column widens back to 100 ch
- **THEN** the view still shows unified
- **WHEN** the column widens to 104 ch
- **THEN** side by side is in effect again

#### Scenario: The fallback says why and keeps the choice

- **WHEN** side by side is chosen and the sections column is 80 ch wide
- **THEN** the view shows unified
- **AND** the control keeps "Side by side" checked and shows "Too narrow — showing unified", which is also its accessible description
- **AND** the stored choice is still `split`

#### Scenario: The window's width does not decide the layout

- **WHEN** the window is 1,600 CSS pixels wide but the side panes leave the sections column under 96 ch of the code font
- **THEN** the view shows unified

#### Scenario: Zoom moves the threshold

- **WHEN** side by side is in effect with the sections column 120 ch wide, and the reader zooms in until the same column measures 90 ch of the code font
- **THEN** the view shows unified

#### Scenario: No flash of the wrong layout

- **WHEN** a diff opens with side by side chosen in a view whose sections column is 80 ch wide
- **THEN** its first painted rows are unified rows
- **AND** no side-by-side row is painted before them

#### Scenario: Widening never turns side by side off

- **WHEN** side by side is chosen and in effect with the navigator folded above the sections, and the reader widens the view until the navigator would fit beside the sections but leave them under 104 ch
- **THEN** the navigator stays folded above the sections
- **AND** side by side stays in effect

#### Scenario: Unified chosen keeps the navigator beside the sections

- **WHEN** unified is chosen and the view is wide enough for the navigator beside the sections, though the sections beside it are under 104 ch
- **THEN** the navigator sits beside the sections

#### Scenario: A phone shows no layout choice
- **WHEN** a diff is shown on a phone, where the sections column is under 96 ch
- **THEN** no layout control is shown, the diff is unified, and the stored choice is unchanged
