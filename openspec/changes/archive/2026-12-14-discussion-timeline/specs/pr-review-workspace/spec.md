## ADDED Requirements

### Requirement: A Folded Comment Keeps Its First Line

A conversation comment folded to its heading SHALL show, in that heading, the first line of prose of its body as plain text: Markdown's marks removed, a link or image read as its text, cut at a word when long, and rendered as untrusted text, never as markup. A deleted or minimized comment SHALL show no such line, and a shown comment SHALL NOT repeat it.

#### Scenario: A resolved comment says how it begins
- **WHEN** a resolved comment whose body starts "**Settled** in `4b357ef`." is folded
- **THEN** its heading reads the author, Resolved, "Settled in 4b357ef.", its time and Show comment
- **AND** nothing else of its body is on the page

#### Scenario: Showing the comment drops the line
- **WHEN** the reader activates Show comment on it
- **THEN** its body shows and its heading no longer carries the first line

### Requirement: Discussion Offers a Way to Its Threads

While the pull request has at least one review thread, Discussion SHALL open, before the conversation, with one control that scrolls to the thread index and moves focus there. It SHALL name the number of unresolved threads while any is unresolved, and otherwise the number of threads. With no review thread it SHALL be absent. Activating it SHALL change no filter and no tab.

#### Scenario: Unresolved threads below a long conversation
- **WHEN** Discussion shows thirty conversation entries and three threads, one unresolved
- **THEN** a control before the conversation reads "1 unresolved review thread"
- **AND** activating it brings the thread index into view with focus on it

#### Scenario: Every thread resolved
- **WHEN** both of a pull request's threads are resolved
- **THEN** the control reads "Review threads (2)"

#### Scenario: No threads
- **WHEN** the pull request has no review thread
- **THEN** Discussion shows no such control
