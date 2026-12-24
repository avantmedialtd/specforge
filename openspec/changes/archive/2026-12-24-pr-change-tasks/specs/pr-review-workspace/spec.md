## ADDED Requirements

### Requirement: The Tasks Tab

When a pull request touches an OpenSpec change (see *The Change Tab*) whose `tasks.md` it lists and does not delete, the workspace SHALL offer a Tasks tab after Files, showing each such file's tasks as of the head commit. A task is a line the completion count counts; its group is the nearest heading above it. The tab is offered by the listed files alone, so it neither appears nor goes as a read lands; a saved Tasks choice SHALL fall back to Overview once a detail without the tab lands.

- The tab SHALL carry the count of the tasks known ("12/20"), or the completion mark once all are done, as Files carries its own.
- The header's status line SHALL carry a Tasks item with a progress meter and the count ("12 of 20 done"), summed over the changes whose tasks are known, which leads to the tab. It SHALL be absent while no change's tasks are known or none holds a task.
- For each change the tab SHALL show the completion count, every task under its group's heading in the file's order, the finished ones ticked and dimmed, and a control that shows that change's `tasks.md` in the Change tab. With several changes each SHALL be named. A tasks file holding no task is left out, and the tab says so when none is left.
- A task's text SHALL render as plain text with hidden characters escaped and backtick spans as code. It is pull-request content: nothing in it SHALL become a link, an image or markup.

A `tasks.md` that arrived whole in the diff SHALL be shown from it, sending nothing. Any other SHALL be read when the pull request's detail first shows, once per commits, for the first four such changes by name; each further change SHALL offer Read tasks, which the reader alone starts. The reads are the Change tab's: one read serves both, and a failed one SHALL say why and, when it may pass, offer Try again. Nothing in the tab SHALL write.

#### Scenario: A pull request with unfinished tasks
- **WHEN** a pull request modifies `openspec/changes/add-rate-limits/tasks.md`, whose head version has 12 of 20 tasks done
- **THEN** a Tasks tab follows Files with "12/20", and the status line shows Tasks, "12 of 20 done"
- **AND** the tab lists the twenty tasks under their groups, the twelve finished ticked and dimmed

#### Scenario: One read serves Tasks and the Change tab
- **WHEN** the reviewer opens that pull request and then the Change tab
- **THEN** one file text read is sent for `tasks.md`

#### Scenario: Every task done
- **WHEN** the head version has every task done
- **THEN** the tab carries the completion mark, says all are done and shows no meter

#### Scenario: No tasks file
- **WHEN** a pull request touches a change without listing its `tasks.md`, or deletes it
- **THEN** no Tasks tab and no Tasks item show, and nothing is read for it

#### Scenario: Many changes
- **WHEN** a pull request moves the `tasks.md` of six changes into the archive
- **THEN** four are read on open and the other two offer Read tasks

## MODIFIED Requirements

### Requirement: The Change Tab

A pull request **touches** an OpenSpec change when one of its listed files has a path under `openspec/changes/<id>/` with `<id>` not `archive`, or under `openspec/changes/archive/<date>-<id>/`; the change is named `<id>`. When it touches one or more, the Change tab SHALL show one at a time, chosen by a selector when there are several, ordered by name.

For the shown change, the tab SHALL list the change's artifacts the pull request adds or modifies (`proposal.md`, `design.md`, `tasks.md` and each `specs/<capability>/spec.md`, in that order) and render each as of the head commit:

- through the pull-request Markdown mode, under every rule of the *Pull-Request Content Is Untrusted* requirement in the `pull-request-viewer` capability;
- `tasks.md` with its checkboxes read-only and its completion count ("12 of 20 tasks done");
- each with a Diff control that selects that file in Files.

An added artifact whose every line arrived in the diff SHALL be rendered from those lines, sending nothing. Any other SHALL be read through the file text read (see the *Pull-Request File Text Reads* requirement in the `pull-request-viewer` capability) when the tab first shows it, or earlier for a `tasks.md` that the Tasks tab reads (see *The Tasks Tab*), once per commits either way, and a failed read SHALL say why beside a link to the file's diff. An added artifact arrived whole only when every hunk adds lines alone and carries as many lines as its header counts; an empty or binary-reported one is read. A failed read that may pass (no answer, a deferral, a transport failure) SHALL offer Try again, which the reader alone starts. A deleted artifact SHALL be listed as deleted, unrendered; an artifact renamed within its change lists its old path as deleted, and one renamed without a changed line is listed as moved. A saved Change choice SHALL fall back to Overview once a detail without the tab lands, so a later push never switches tabs by itself. Nothing in the tab SHALL write, and no artifact outside the pull request's listed files SHALL be read.

#### Scenario: A pull request that adds a change
- **WHEN** a pull request adds `openspec/changes/add-rate-limits/proposal.md`, `tasks.md` and `specs/api/spec.md`
- **THEN** a Change tab sits between Overview and Discussion and renders the three artifacts from the diff, sending nothing
- **AND** tasks.md shows its completion count

#### Scenario: A modified artifact is read once
- **WHEN** a pull request modifies `openspec/changes/add-rate-limits/tasks.md` and the reviewer opens the Change tab twice
- **THEN** one file text read is sent for it

#### Scenario: A failed read is retried only on request
- **WHEN** the file text read for a modified artifact fails because the provider did not answer
- **THEN** the artifact says why beside a link to its diff and offers Try again
- **AND** nothing is sent again until the reader activates it

#### Scenario: No change, no tab
- **WHEN** a pull request touches no path under `openspec/changes/`
- **THEN** the workspace shows Overview, Discussion and Files only

#### Scenario: Untrusted content stays inert
- **WHEN** an artifact in the Change tab holds raw HTML and a `mermaid` fence
- **THEN** the HTML stays unrendered and the fence shows its source
