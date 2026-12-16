## ADDED Requirements

### Requirement: GitHub Viewed Marks Can Be Imported

A GitHub detail read's query SHALL also read, for the first 100 changed files, each file's path and `viewerViewedState`, in the same constant query (see *GitHub Detail Reads*), and the detail SHALL carry the paths reported `VIEWED`. A BitBucket detail SHALL carry none. Reading them SHALL send no request beyond the detail read's own.

When some of those paths name listed files whose state here is unviewed or partly viewed, Files SHALL show a notice naming how many ("12 files you marked viewed on GitHub aren't viewed here") with a "Mark them viewed" control. Activating it SHALL mark each such file viewed through the same local write a reader's mark uses, at its current patch, one write per file, in turn, leaving the selection and the file shown as they are, and the notice SHALL then leave. A file whose write fails SHALL be offered again; a file it took SHALL NOT be offered again at the displayed commits, even if the reader unmarks it here, while a file marked on GitHub later SHALL be. When the pull request lists more than the 100 files the detail read reports viewed state for, the notice SHALL say it counted the first 100. Skipped files, files already viewed and files changed since viewed SHALL NOT be marked. Nothing SHALL be written to GitHub, no local mark SHALL change without that activation, and the notice SHALL be dismissible for the displayed commits.

#### Scenario: Continuing a review started on GitHub
- **WHEN** GitHub reports five of a pull request's files viewed and none is viewed here
- **THEN** Files says 5 files you marked viewed on GitHub aren't viewed here
- **AND** Mark them viewed marks those five viewed locally and sends nothing to GitHub

#### Scenario: Local marks win
- **WHEN** a file GitHub reports viewed is changed since viewed here
- **THEN** it is neither counted in the notice nor marked by it

#### Scenario: A failed import is offered again
- **WHEN** the reader activates Mark them viewed for two files and the write of one is refused
- **THEN** the notice comes back offering that one file

#### Scenario: Nothing is imported by itself
- **WHEN** a detail read reports files viewed on GitHub
- **THEN** no local mark changes until the reader activates Mark them viewed
