## MODIFIED Requirements

### Requirement: List-Row Vertical Rhythm Tuned for 4K @ 100%

The vertical padding of list-row-like surfaces SHALL be set so that rows read comfortably on a 4K display at 100% OS scale (one CSS px = one device px) without losing the dense-browser character of the sidebar. Specifically:

- The workspace tree row (`.tree-row`) SHALL use `--space-2` (8px) vertical padding (top and bottom), and the two lines of a two-line row SHALL sit `--space-1` (4px) apart.
- The settings workspaces row (`.workspace-row`) SHALL use `--space-4` (16px) vertical padding.
- The settings row (`.settings-row`) SHALL use `--space-3` (12px) vertical padding. It is the row every setting other than a registered workspace renders in (see the *Settings Rows* requirement in the `settings-view` capability).

The workspace tree row's inline padding SHALL be `--space-2` at its start, after the 2px selection reserve, and `--space-3` at its end, so that its trailing content ends on the edge the sidebar's header and footer buttons use.

The rows beneath an open top-level row SHALL end `--space-2` short of the next top-level row's hairline. That room SHALL follow the last group of rows only: the workspace-colour rail SHALL stay unbroken between the branch groups of one repository.

#### Scenario: Tree row breathes at the retuned padding

- **WHEN** a workspace tree row is rendered
- **THEN** the row's computed `padding-top` and `padding-bottom` both resolve from `--space-2`
- **AND** the row's computed `padding-right` resolves from `--space-3`

#### Scenario: Settings workspaces row tracks the tree row

- **WHEN** a registered-workspace row is rendered in settings
- **THEN** the row's computed vertical padding resolves from `--space-4`
- **AND** the row does not feel visually tighter than a sidebar tree row at the same display scale

#### Scenario: Settings row breathes at its padding

- **WHEN** a settings row is rendered
- **THEN** the row's computed `padding-top` and `padding-bottom` both resolve from `--space-3`

#### Scenario: The last row of a repository clears the next hairline

- **WHEN** an open repository with several branch groups is followed by another top-level row
- **THEN** `--space-2` of room separates its last row from the next top-level row's hairline
- **AND** no gap separates one of its branch groups from the next

## ADDED Requirements

### Requirement: Dashboard Section Rhythm

The Dashboard SHALL lay its sections (the hero, the haul, each card, the heatmap and the commit garden) out as one column with one gap between them, `--space-5` (24px), and no section SHALL set a block margin of its own. Cards and haul tiles SHALL take `--space-5` padding.

In a window 720px wide or narrower the section gap and the card and tile padding SHALL be `--space-4` (16px), and the Dashboard's inline padding SHALL be `--space-4`.

Inside a card, the title, a group heading and the text of a row SHALL share one leading edge. A row's hover wash SHALL extend past that edge into the card's padding rather than indenting the row's text. A row SHALL never extend past its card's padding, whether it renders as a button or as a link.

#### Scenario: Sections are evenly spaced

- **WHEN** the Dashboard renders its hero, haul and cards in a window wider than 720px
- **THEN** each section is `--space-5` from the next

#### Scenario: Card content shares one edge

- **WHEN** the Waiting on you card renders a group of pull requests
- **THEN** the card's title, the group's heading and each row's glyph start at the same inline position

#### Scenario: A link row stays inside its card

- **WHEN** a queue row renders as a link in the browser skin
- **THEN** the row's trailing content ends at the card's padding edge, where a ships row's does
