## ADDED Requirements

### Requirement: A Thread in Its File Names No Path

In Files, a thread placed in its own file's section, beside its line or in the file's preamble, SHALL NOT repeat the file's path in its visible heading, which the file's header already names; its accessible name SHALL still name the path. A thread rendered after the files, on a file the detail does not list, and every entry of the thread index SHALL show its path.

#### Scenario: A thread in its file's diff does not repeat the path

- **WHEN** a resolved thread on new line 1 of `packages/entities/util/fieldChanges.ts` renders beneath that line in Files
- **THEN** its heading reads its location, its resolved state, its comment count and Show conversation, without the path
- **AND** its accessible name still names `packages/entities/util/fieldChanges.ts`
- **AND** the same thread's entry in the thread index shows the path

### Requirement: Nothing Shows Beneath the Pinned Bar

Nothing of the scrolling content SHALL show between the pinned tab bar and a file heading or the navigator below it, including when a short file leaves the page too short for them to reach their pinned place. What covers it SHALL be the pane's own ground, SHALL take no space at rest and SHALL never cover a pinned heading or the pinned navigator.

#### Scenario: Reading a short file
- **WHEN** the reviewer scrolls Files to its end on a file too short for its heading to pin
- **THEN** none of the toolbar shows between the tab bar and the file heading or the navigator

### Requirement: Start Over Is Offered When It Changes Something

The review status SHALL offer Start over only when the draft holds something (at least one item, a summary that is not blank, or a decision other than Comment) or when the action state blocks the draft, where Start over is the way out of a fenced draft. The existing conditions under which Start over is unavailable SHALL still apply.

#### Scenario: An empty draft offers no Start over
- **WHEN** the reviewer opens Finish review over a draft with no item, a blank summary and the Comment decision, and nothing blocks it
- **THEN** the sheet shows no Start over

#### Scenario: A fenced empty draft still starts over
- **WHEN** the credential changed since an empty draft was created, so the action state blocks it
- **THEN** Start over is offered and runs without asking

### Requirement: Start Over Asks Before Discarding

Over a draft that holds something, activating Start over SHALL ask in place before anything is discarded: a note that the draft's summary, decision and pending comments are deleted and nothing is sent to the provider, a Discard draft action and a Keep draft action, with focus on Keep draft. Keep draft SHALL leave the draft as it was and return focus to Start over. Discard draft SHALL run Start over as the `pull-request-actions` capability defines it.

#### Scenario: Start over asks first
- **WHEN** the reviewer activates Start over on a draft holding two pending comments
- **THEN** the draft is unchanged and the status asks whether to discard it, with focus on Keep draft
- **AND** Keep draft leaves the two comments in place and returns focus to Start over
- **AND** Discard draft replaces the draft with an empty Comment draft

### Requirement: Review Marks Take the Theme's Colours

A file's Viewed box and each hunk's Viewed box SHALL take the colour of the tree's viewed mark as their checked colour and SHALL follow the resolved scheme. Every review state the tree marks SHALL take a colour from the theme, partly viewed included, never an engine default. A file row not yet viewed SHALL name its file in the text's full ink, and a viewed or skipped file's name SHALL recede below it.

#### Scenario: Marks in a dark theme
- **WHEN** a pull request with viewed, partly viewed and unviewed files is shown in a dark scheme
- **THEN** every tree mark is drawn in a theme colour and the partly-viewed mark is as legible as the viewed one
- **AND** a checked Viewed box is filled with the colour of the tree's viewed mark

#### Scenario: Unviewed files lead
- **WHEN** the tree lists an unviewed file above a viewed one
- **THEN** the unviewed file's name is drawn in the text's full ink and the viewed file's in a fainter one

## MODIFIED Requirements

### Requirement: Resolved Threads Start Collapsed

A resolved review thread SHALL render collapsed to its heading in Files and in the thread index, as GitHub and BitBucket show one, with Show conversation to reveal its comments and controls and Hide conversation to collapse it again. A resolved thread holding the reader's draft replies SHALL start shown, and a jump to one SHALL show it. An unresolved thread SHALL always show its conversation. A read that changes a thread's resolution SHALL give it its new resolution's starting state.

#### Scenario: Resolving collapses the thread
- **WHEN** the reader activates Resolve conversation on a thread and the view reads the pull request again
- **THEN** the thread shows its heading (its location, resolved state and how many comments it holds, and its path where *A Thread in Its File Names No Path* does not apply) with Show conversation, and none of its comments

#### Scenario: A draft reply keeps its thread shown
- **WHEN** a resolved thread holds one of the reader's draft replies
- **THEN** it starts shown, with the reply and Hide conversation

#### Scenario: Showing a resolved conversation
- **WHEN** the reader activates Show conversation on a resolved thread
- **THEN** every comment shows, followed by Unresolve conversation
- **AND** Hide conversation collapses the thread again

#### Scenario: Unresolving shows the thread
- **WHEN** a read answers that a collapsed thread is unresolved
- **THEN** the thread shows its whole conversation, with no control that hides it

#### Scenario: A jump shows a resolved thread
- **WHEN** the reader jumps from the thread index to a resolved thread
- **THEN** Files shows that thread's conversation
