## MODIFIED Requirements

### Requirement: Mermaid Diagram Rendering

In **workspace markdown** — change artifacts, archived artifacts and workspace file-browser previews — the detail pane SHALL render a fenced code block whose info string is `mermaid` as a graphical diagram rather than as syntax-highlighted source. Every fenced code block whose info string is not special-cased by this capability (`mermaid` here, `svg` in the *SVG Fence Rendering* requirement, `math` in the *Mathematical Notation Rendering* requirement) SHALL continue to render as syntax-highlighted source, unchanged. Diagram rendering is a client-side concern of the rich (WebView / browser) frontend bundle; the raw artifact markdown returned by the backend SHALL be unchanged.

**Pull-request content** — a pull request's description, conversation and review-thread comments shown in the detail pane — SHALL draw no diagram: each `mermaid` fence in it SHALL render as its source, as plain unhighlighted text, because the diagram engine, while laying a diagram out, fetches any remote image its source declares, whatever the security level (see the *Pull-Request Content Is Untrusted* requirement in the `pull-request-viewer` capability). The rest of this requirement governs the diagrams drawn from workspace markdown.

A rendered diagram SHALL derive its colours and fonts from the application's design tokens (see the *Design Token Layer* and *Typography System* requirements in the `visual-identity` capability) so that it reads as part of the same surface as the surrounding prose in both the light and dark schemes. This obligation extends to colours the diagram engine derives on its own for values the application does not map explicitly: the application SHALL inform the engine of the active scheme so that every derived colour is derived in the direction of that scheme, rather than under an assumed light palette. Diagram text SHALL remain legible against every filled surface the engine draws — including alternating table-row fills such as entity-relationship attribute rows, whose fills SHALL come from the design tokens' surface colours. When the operating system colour scheme changes while a diagram is visible, the diagram SHALL re-render so its colours follow the active scheme.

A diagram whose natural width exceeds the detail pane's content width SHALL scale down to fit — but only to a **legibility floor**. With an authored diagram label size $$f_{\text{label}}$$ and a fit-to-pane scale $$s_{\text{fit}}$$, the diagram SHALL render at

$$s_{\text{render}} = \max\left(s_{\text{fit}},\ \frac{f_{\min}}{f_{\text{label}}}\right), \qquad f_{\min} = 10\,\text{px}$$

so rendered label text never falls below $$f_{\min}$$. A diagram held at the floor is wider than the pane and SHALL scroll horizontally within its own block per the *Wide Block Containment* requirement. Every successfully rendered diagram — scaled, floor-held, or natural size — SHALL remain openable in the maximized view described by the *Maximized Figure View* requirement.

A `mermaid` fence whose content is not valid diagram source SHALL degrade gracefully: the detail pane SHALL present the fence's raw source together with a quiet indication that the diagram could not be rendered, SHALL NOT blank or crash the pane, and SHALL NOT surface the diagram engine's own error graphic. The rest of the artifact SHALL render normally. Diagram rendering SHALL run under a strict security posture so that diagram source cannot inject active content (scripts or click-through handlers) into the application.

#### Scenario: A valid mermaid fence renders as a diagram

- **WHEN** an artifact contains a fenced code block with the `mermaid` info string and valid diagram source
- **THEN** the detail pane renders it as a graphical diagram
- **AND** the raw mermaid source text is not shown

#### Scenario: Other fenced code blocks are unaffected

- **WHEN** an artifact contains a fenced code block in another language (for example `rust` or `ts`)
- **THEN** it renders as syntax-highlighted source as before
- **AND** it is not treated as a diagram

#### Scenario: An invalid mermaid fence degrades to source

- **WHEN** an artifact contains a `mermaid` fence whose content is not valid diagram source
- **THEN** the detail pane shows the fence's raw source
- **AND** shows a quiet indication that the diagram could not be rendered
- **AND** the rest of the artifact still renders
- **AND** the diagram engine's default error graphic is not shown

#### Scenario: Diagrams follow the design tokens and colour scheme

- **WHEN** a diagram is rendered
- **THEN** its colours and font derive from the application's design tokens rather than the diagram engine's stock palette
- **AND** the diagram engine is informed of the active colour scheme, so colours it derives on its own follow that scheme
- **AND** when the operating system switches between light and dark while the diagram is visible, the diagram re-renders with the active scheme's tokens

#### Scenario: Entity-relationship attribute rows stay legible in the dark scheme

- **WHEN** an artifact contains an `erDiagram` fence whose entities carry attributes and the dark colour scheme is active
- **THEN** every attribute row's fill comes from the design tokens' surface colours
- **AND** the row text remains legible against its row fill
- **AND** no row renders as a near-white fill beneath near-white text

#### Scenario: Diagram source cannot inject active content

- **WHEN** a `mermaid` fence contains content that attempts to embed a script or a click-through handler
- **THEN** the rendered diagram contains no active content
- **AND** no script from the diagram source executes

#### Scenario: A moderately wide diagram scales down to fit

- **WHEN** an artifact contains a diagram whose natural width exceeds the pane's content width by less than the legibility floor allows
- **THEN** it is displayed scaled down to fit the pane, with no horizontal scrolling
- **AND** its rendered label text is no smaller than the legibility floor

#### Scenario: A very wide diagram stops shrinking at the legibility floor

- **WHEN** an artifact contains a diagram so wide that fitting the pane would render its label text below the legibility floor
- **THEN** the diagram renders at the floor scale instead of fitting the pane
- **AND** it scrolls horizontally within its own block while the pane and document column do not
- **AND** a control to open it in the maximized view is available on it

#### Scenario: A mermaid fence in pull-request content shows its source

- **WHEN** the detail pane shows a pull request whose description contains a `mermaid` fence of valid diagram source, one of whose nodes declares a remote image
- **THEN** the fence renders as its source, as plain unhighlighted text
- **AND** no diagram is drawn and no request is made for the image
- **AND** the same fence in a change artifact renders as a diagram

### Requirement: SVG Fence Rendering

The detail pane SHALL render a fenced code block whose info string is `svg` as an image rather than as syntax-highlighted source. Every fenced code block whose info string is not special-cased by this capability — including `xml` — SHALL continue to render as syntax-highlighted source, unchanged; the `mermaid` and `math` info strings remain governed by the *Mermaid Diagram Rendering* and *Mathematical Notation Rendering* requirements respectively. Image rendering is a client-side concern of the rich (WebView / browser) frontend bundle; the raw artifact markdown returned by the backend SHALL be unchanged.

The fence body SHALL be presented through an image context (an `<img>` element whose source is derived from the fence body) so that active content is structurally impossible: scripts, event handlers, and references to external resources appearing in the fence body SHALL NOT execute or load. The renderer SHALL NOT inject the fence body into the host document's live DOM. This obligation holds at every displayed size, including within the maximized view.

The fence body SHALL be validated as an SVG document before display. A fence whose body is not well-formed SVG SHALL degrade gracefully: the detail pane SHALL present the fence's raw source together with a quiet indication that the image could not be rendered, SHALL NOT blank or crash the pane, and the rest of the artifact SHALL render normally. The same source fallback SHALL apply if the image context itself fails to load the derived source.

A valid fence body SHALL be normalized before display, and only in the following ways:

- A missing `xmlns` declaration on the root `svg` element SHALL be injected (it is mandatory for a standalone SVG document but routinely omitted by authors), and its absence alone SHALL NOT be treated as invalid SVG.
- When the root element lacks usable absolute `width` AND lacks usable absolute `height` — both must be missing or unusable, not merely one — but declares a `viewBox`, the width and height SHALL be derived from the viewBox extents at one user unit per CSS pixel; the displayed image SHALL be capped at the pane's content width while preserving its aspect ratio. When exactly one of `width` or `height` is authored and usable, both SHALL be left as authored: the image context SHALL derive the missing dimension from the viewBox ratio natively.
- When the root `svg` element does not already declare a `color`, the application's text design token (see the *Design Token Layer* requirement in the `visual-identity` capability) SHALL be set as the root's `color`, so that `currentColor` occurrences resolve to it through ordinary CSS inheritance within the image document; when the operating system colour scheme changes while such an image is visible, it SHALL re-render with the newly active token. A `color` the author declared — on the root or any descendant — SHALL take precedence, and the fence body SHALL NOT otherwise be rewritten.

Colours the author wrote explicitly SHALL NOT be altered: the renderer SHALL NOT invert, matte, or otherwise repaint fence content for the active scheme beyond the root `color` injection above. When the SVG document contains a root-level `<title>` element, its text SHALL be used as the image's alternative text; otherwise a generic alternative text SHALL identify the image as an embedded SVG.

A rendered image SHALL be openable in the maximized view described by the *Maximized Figure View* requirement, so that an image capped at the pane's content width remains legible.

#### Scenario: A valid svg fence renders as an image

- **WHEN** an artifact contains a fenced code block with the `svg` info string and a well-formed SVG body
- **THEN** the detail pane renders it as an image
- **AND** the raw SVG source text is not shown

#### Scenario: Other fenced code blocks are unaffected

- **WHEN** an artifact contains a fenced code block in another language (for example `xml` or `rust`)
- **THEN** it renders as syntax-highlighted source as before
- **AND** it is not treated as an image

#### Scenario: An invalid svg fence degrades to source

- **WHEN** an artifact contains an `svg` fence whose body is not well-formed SVG
- **THEN** the detail pane shows the fence's raw source
- **AND** shows a quiet indication that the image could not be rendered
- **AND** the rest of the artifact still renders

#### Scenario: Fence content cannot inject active content

- **WHEN** an `svg` fence body contains a script element, an event-handler attribute, or a reference to an external resource
- **THEN** no script executes and no external resource is fetched
- **AND** the fence body is not inserted into the host document's live DOM

#### Scenario: A naïve fence still renders correctly

- **WHEN** an `svg` fence body omits the `xmlns` declaration and declares only a `viewBox` with no `width` or `height`
- **THEN** it renders as an image sized from the viewBox extents
- **AND** it is not treated as invalid SVG

#### Scenario: currentColor follows the active colour scheme

- **WHEN** an `svg` fence body uses `currentColor` for fills or strokes without declaring its own `color`
- **THEN** those fills and strokes render with the application's text design token
- **AND** when the operating system switches between light and dark while the image is visible, it re-renders with the newly active token
- **AND** colours the author wrote explicitly — including `currentColor` resolved under an author-declared `color` — are unchanged in both schemes

#### Scenario: A rendered image offers the maximized view

- **WHEN** an artifact contains an `svg` fence that renders as an image
- **THEN** a control to open it in the maximized view is available on it
- **AND** the image's inline size and aspect ratio are unchanged by the presence of that control

### Requirement: Mathematical Notation Rendering

The detail pane SHALL render mathematical notation as typeset formulas using double-dollar and fence delimiters only: a double-dollar-delimited expression (`$$…$$`) standing alone as its own paragraph — in either its single-line or multi-line block form — SHALL render as display (block) mathematics, a double-dollar expression embedded within surrounding prose SHALL render as inline mathematics, and a fenced code block whose info string is `math` SHALL render as display mathematics rather than as syntax-highlighted source. A single-dollar-delimited span (`$…$`) SHALL NOT be treated as mathematics: it SHALL render as literal text, dollar signs included, so prose that mentions dollar amounts can never be silently consumed and re-typeset as a formula. Mathematics rendering is a client-side concern of the rich (WebView / browser) frontend bundle; the raw artifact markdown returned by the backend SHALL be unchanged.

Dollar delimiters SHALL NOT be recognised inside code spans or fenced code blocks (other than the `math` fence itself), so a literal dollar sign in backticked text — for example a `\\wsl$\<distro>` path — is never parsed as mathematics. A dollar sign with no valid closing delimiter SHALL render as a literal dollar sign.

Inline mathematics SHALL render at a size visually harmonized with the surrounding prose: the rendering engine's default enlargement relative to the surrounding font SHALL be overridden so a formula sits on the same optical line as the words around it without inflating the line's height. Display mathematics SHALL NOT be vertically clipped by its own block: limits, subscripts, and descenders SHALL remain fully visible, and the block SHALL NOT display a vertical scrollbar. Display mathematics wider than the pane's content width SHALL scroll horizontally within its own block rather than widening the artifact (see the *Wide Block Containment* requirement).

Rendered mathematics SHALL inherit the surrounding text colour, so it follows the active colour scheme in both light and dark without any repainting or re-rendering machinery. Rendered mathematics SHALL carry a machine-readable representation (MathML) alongside the visual output so assistive technology can consume it. Rendering SHALL work without network access: the mathematics engine and its assets are part of the application bundle.

Invalid input SHALL degrade gracefully and locally: a double-dollar-delimited expression that is not valid mathematical source SHALL present its raw source in place with a quiet visual indication of the error, while the rest of the artifact renders normally; a `math` fence whose body cannot be rendered SHALL likewise present the fence's raw source with a quiet visual indication that the formula could not be rendered. Neither case SHALL blank or crash the pane.

Mathematics rendering SHALL run under a non-trusting posture so mathematical source cannot inject active content: commands that would emit hyperlinks, external references, or scripts (for example `\href`) SHALL NOT produce live links, fetch external resources, or execute.

#### Scenario: Inline math renders within prose via double dollars

- **WHEN** an artifact contains a double-dollar expression such as `$$O(n \log n)$$` embedded mid-sentence
- **THEN** the detail pane renders it as typeset inline mathematics flowing with the surrounding text
- **AND** the raw LaTeX source is not shown
- **AND** its rendered size sits with the surrounding prose rather than enlarged above it

#### Scenario: Display math renders as a block

- **WHEN** an artifact contains a double-dollar-delimited expression standing alone as its own paragraph (single-line or multi-line block form) or a fenced code block with the `math` info string
- **THEN** the detail pane renders it as display mathematics in its own block
- **AND** a formula wider than the pane's content width scrolls horizontally within that block without widening the artifact

#### Scenario: Prose dollar amounts are never mathematics

- **WHEN** an artifact contains prose with multiple single-dollar amounts, such as "the plan costs $50 per seat and $60 with add-ons"
- **THEN** the sentence renders exactly as written, dollar signs and spacing intact
- **AND** no part of it is typeset as mathematics

#### Scenario: Display math is never vertically clipped

- **WHEN** an artifact contains display mathematics with under-limits or deep subscripts, such as a summation with a bound beneath it
- **THEN** every limit, subscript, and descender is fully visible
- **AND** the block shows no vertical scrollbar

#### Scenario: Dollar signs in code are never math

- **WHEN** an artifact contains dollar signs inside a code span or a fenced code block in another language — for example `` `\\wsl$\Ubuntu\home` `` or `` `releases/${tag}.md` ``
- **THEN** they render as literal dollar signs, unchanged
- **AND** a dollar sign in prose with no valid closing delimiter renders as a literal dollar sign

#### Scenario: Invalid inline math degrades in place

- **WHEN** an artifact contains a double-dollar-delimited expression whose content is not valid mathematical source
- **THEN** the detail pane presents that expression's raw source in place with a quiet indication of the error
- **AND** the rest of the artifact still renders normally

#### Scenario: An invalid math fence degrades to source

- **WHEN** an artifact contains a `math` fence whose body cannot be rendered
- **THEN** the detail pane shows the fence's raw source
- **AND** shows a quiet indication that the formula could not be rendered
- **AND** the rest of the artifact still renders

#### Scenario: Math source cannot inject active content

- **WHEN** a mathematical expression attempts to emit a hyperlink, an external reference, or a script (for example via `\href`)
- **THEN** the rendered output contains no live link and no active content
- **AND** no external resource is fetched and no script executes

#### Scenario: Math follows the colour scheme

- **WHEN** rendered mathematics is visible and the operating system switches between light and dark
- **THEN** the mathematics renders with the active scheme's surrounding text colour in both schemes

### Requirement: Favorite-First Change Ordering

The tree SHALL order favorites first, then other changes, preserving name order within each partition. A flat workspace SHALL display that order directly. Under a repository, the first change in that order sets its group's position, and changes within each group follow the same order. This keeps a group's rows together even when a later group contains a favorite. The filled star SHALL be the only favorite indicator; the partition adds no divider, header or count row.

This ordering governs the favoritable rows of the tree pane only. It SHALL NOT reorder top-level rows, pull-request rows (whose order *Workspace Row Ordering by Branch* states), instance child rows (which keep their existing order), artifact nodes (fixed order per the *Workspace Tree Hierarchy* requirement), the Archive view (date-ordered), or the Dashboard's feeds.

#### Scenario: Favorite changes float to the front of their group

- **WHEN** a Repo group contains changes `alpha`, `mid`, and `zulu` in one branch group, and `zulu` is a favorite
- **THEN** the group renders its change rows in the order `zulu`, `alpha`, `mid`
- **AND** no divider or header row separates `zulu` from `alpha`

#### Scenario: Name order is preserved within each partition

- **WHEN** a flat workspace, or one branch group of a Repo group, contains favorites `delta` and `bravo` and non-favorites `charlie` and `alpha`
- **THEN** the rows render in the order `bravo`, `delta`, `alpha`, `charlie`

#### Scenario: Unfavoriting returns a row to its name-order slot

- **WHEN** the user removes the favorite state from a floated change row
- **THEN** the row re-renders in its name-order position among the non-favorite rows of its branch group, or of its flat workspace

#### Scenario: Ordering applies per group, not across groups

- **WHEN** changes are favorites in two different top-level groups
- **THEN** each group floats only its own favorites to its own front
- **AND** the order of the top-level rows themselves is unchanged

#### Scenario: A favorite floats its branch group

- **WHEN** a Repo group holds the changes `alpha` and `mid` in the branch group `one` and the change `zulu` in the branch group `two`, and `zulu` is a favorite
- **THEN** the branch group `two` renders before the branch group `one`
- **AND** within `one` the rows render in the order `alpha`, `mid`

#### Scenario: A branch group keeps its changes together

- **WHEN** a Repo group holds the favorite `bravo` and the non-favorite `alpha` in the branch group `one`, and the favorite `delta` in the branch group `two`
- **THEN** the change rows render in the order `bravo`, `alpha`, `delta`
- **AND** `alpha` precedes the favorite `delta` because it shares `bravo`'s branch group
