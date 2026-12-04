## MODIFIED Requirements

### Requirement: Line and Byte Budgets With On-Request Loading

Which files arrive with their hunks SHALL be decided by line and byte **budgets**, so no one file's lines swamp the initial page, and a commit's initial page stays bounded however large its diff, in either layout. The budgets SHALL decide only among **patched** files, those with a patch to show, taken in the model's file order. A binary file, and a file too large because it lies past a read ceiling that leaves it unreadable, SHALL keep its own state, SHALL add nothing to the line total, and SHALL never be withheld. A file whose provider omitted its patch for size, while reporting changed lines, SHALL instead arrive **withheld** whatever the budgets decide: its host reads it through the per-file loader (see the *GitHub Detail Reads* requirement in the `pull-request-viewer` capability). It SHALL add nothing to the line total either.

The budgets SHALL come in two rules, chosen by what the host has in hand. A **commit's** diff is read from git as a stream that can stop early, so it is decided by the per-file limits and by cumulative ones. A **pull request's** diff has been received whole before any file is decided, so withholding a small file would save no read: it SHALL be decided by the per-file limits alone.

**A commit.** With $$c(f)$$ the added plus removed lines of file $$f$$, context lines not counted, and $$g \prec f$$ when $$g$$ precedes $$f$$ in the model's file order, a commit's file SHALL arrive with its hunks exactly when:

$$\text{eager}(f) \iff \text{patched}(f) \;\wedge\; c(f) \le 500 \;\wedge\; c(f) + \sum_{g \prec f,\ \text{eager}(g)} c(g) \le 3000$$

Every other patched file SHALL be withheld. Lines are not bytes, so two byte limits SHALL also apply as the patch text is read:

- a file SHALL be withheld once its own patch text passes 64 KiB;
- once the eager files' patch text reaches 1 MiB in total, every remaining file SHALL be withheld and reading SHALL stop. The file whose text reaches it keeps its hunks, so the eager text stays under 1 MiB plus one file's 64 KiB, and no patch text is read only to be discarded.

A file a byte limit withholds SHALL keep its lines in the line total, so the byte limits only ever shrink the eager set the line rule decided.

**A pull request.** With $$b(f)$$ the length of file $$f$$'s patch text in bytes, a pull request's file SHALL arrive with its hunks exactly when:

$$\text{eager}(f) \iff \text{patched}(f) \;\wedge\; c(f) \le 500 \;\wedge\; b(f) \le 64\ \text{KiB}$$

No line total and no text total SHALL apply to a pull request: a file within both per-file limits SHALL arrive with its hunks wherever it stands in the file order and however many lines the files before it changed. Its provider's own ceilings still apply before the budgets do.

A commit's streamed read SHALL give up once it has read 8 MiB of patch text in all, withholding every remaining patched file, each of which can still be read on its own (see the *Commit Detail View* requirement in the `commit-graph` capability). A host whose read ceiling leaves the files past it unreadable SHALL instead make those files too large to preview before the budgets apply. None of these limits SHALL be a setting, and none SHALL depend on the layout: the budgets are decided before any layout, and both layouts withhold the same files.

A withheld file SHALL reach the frontend with its counts and without its patch. It SHALL render collapsed, with its counts, and with a "Load diff" control in place of its lines. Activating the control SHALL read that file alone, through the host's loader, under a per-file ceiling of 8 MiB of diff text: the file SHALL then show its hunks or, past the ceiling, become too large to preview. A load that cannot complete SHALL leave the file withheld, show the loader's reason beside the control, and leave the control to try again. A too-large file SHALL read "too large to preview", and neither it nor a binary file SHALL offer a control to load its diff. An image file instead offers its two versions, read apart from its diff and counted by no budget (see the *Image Comparison* requirement). A host MAY give a too-large file, or an image file whose versions cannot all be shown, a way to view it elsewhere, in its per-file slots.

A host SHALL additionally be permitted to request automatic withheld-file loading as content nears the view, as the *Diff View Hosts* requirement specifies. That SHALL invoke the same per-file loader, not raise any eager budget or hard ceiling, and SHALL leave the manual control and failure/retry behaviour available. With no host opt-in, loading SHALL remain on request. Automatic insertion SHALL preserve reading position and focus, without expanding a reader-collapsed section or remounting other files/editors.

The budgets withhold lines, not files: every file, whatever its content state, SHALL keep its navigator row with its counts and its section header. The view SHALL state how many files are not shown in full, updating as loads settle.

#### Scenario: Files are eager in order while the total allows

- **WHEN** a commit's patched files, in order, change 500, 480, 2,000, 490, 490, 490, 490, 100 and 60 lines
- **THEN** the third file is withheld, being over 500 lines
- **AND** the eighth is withheld, since it would take the eager total to 3,040
- **AND** every other file arrives with its hunks, the ninth taking the eager total to exactly 3,000

#### Scenario: A pull request's small file arrives whatever precedes it

- **WHEN** a pull request's patched files, in order, change 500, 500, 500, 500, 500, 500, 500 and 7 lines, each within 64 KiB of patch text
- **THEN** every one of them arrives with its hunks, the eighth included
- **AND** none offers "Load diff"

#### Scenario: A pull request's text total withholds nothing

- **WHEN** a pull request's patched files hold 20 files of 64 KiB of patch text each, followed by one of 1 KiB
- **THEN** every one of them arrives with its hunks

#### Scenario: A pull request still withholds a file past a per-file limit

- **WHEN** a pull request's patched files, in order, change 501 lines, 3 lines in 65 KiB of patch text, and 3 lines in 1 KiB
- **THEN** the first two are withheld, each with its counts and a "Load diff" control
- **AND** the third arrives with its hunks

#### Scenario: Context lines are not counted

- **WHEN** a diff's first patched file changes 500 lines and its hunks also hold 60 context lines
- **THEN** it arrives with its hunks

#### Scenario: Binary and too-large files keep their own state

- **WHEN** a commit's diff whose patched files exhaust the line total also lists a binary file and a file past its host's read ceiling
- **THEN** the binary file stays binary and the other stays too large to preview
- **AND** neither adds to the line total, and neither offers "Load diff"

#### Scenario: A file whose provider omitted its patch is withheld

- **WHEN** a pull request's files list one with 1,635 changed lines whose provider omitted its patch for size
- **THEN** that file arrives withheld, with its counts and a "Load diff" control
- **AND** it adds nothing to the line total

#### Scenario: A byte limit only shrinks the eager set

- **WHEN** a commit's patched files, in order, change 300, 500, 500, 500, 500, 500, 500 and 200 lines, and the first file's patch text is 70 KiB
- **THEN** the first file is withheld by the per-file byte limit
- **AND** the seventh file is still withheld and the eighth still arrives with its hunks, as the line rule decided

#### Scenario: The eager files' text stops at 1 MiB

- **WHEN** a commit's eager files whose patch text totals 1 MiB have been read, and later files are eager by the line rule
- **THEN** those later files are withheld
- **AND** no further patch text is read

#### Scenario: A read gives up at 8 MiB

- **WHEN** a streamed read of a commit's patch text has read 8 MiB in all before reaching its remaining eager files
- **THEN** the read gives up, and every remaining patched file is withheld, each still loadable on request

#### Scenario: A withheld file loads on request

- **WHEN** the reader activates "Load diff" on a withheld file
- **THEN** that file alone is read, and its section shows its hunks
- **AND** no other file's content changes

#### Scenario: A load that cannot complete can be tried again

- **WHEN** the host's loader rejects a withheld file's load with a reason
- **THEN** the file stays withheld, the reason is shown beside "Load diff", and "Load diff" still works

#### Scenario: A file past the per-file ceiling is too large to preview

- **WHEN** the reader loads a withheld file whose diff text exceeds 8 MiB
- **THEN** its section reads "too large to preview" and offers no control to load it

#### Scenario: Every file keeps its row and its header

- **WHEN** a diff of 900 files has most of them withheld
- **THEN** each of the 900 files has a navigator row with its counts and a section header

#### Scenario: The view counts the files it does not show in full

- **WHEN** three of a diff's files are withheld and every other file arrives with its hunks
- **THEN** the view states that three files are not shown in full

#### Scenario: Both layouts withhold the same files

- **WHEN** the same diff is opened once with unified in effect and once with side by side in effect
- **THEN** the same files are withheld in both

#### Scenario: Automatic loads do not change the initial model

- **WHEN** a PR host enables automatic withheld-file loading
- **THEN** the initial model is still budgeted identically to the model with automation off
- **AND** only later eligible per-file loads add hunks to the view

#### Scenario: A background load preserves the reader's place

- **WHEN** a host-enabled automatic load inserts hunks above the reader's current line
- **THEN** the current content anchor and focus remain in place
- **AND** no unrelated file or active editor is remounted
