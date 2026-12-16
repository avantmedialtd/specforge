## MODIFIED Requirements

### Requirement: Review Progress

The view SHALL let the reader mark each file, and each hunk of a file, viewed and unmark it, and SHALL let the reader include in the review a file the skip patterns would skip (see *Review Skip Patterns*), and SHALL keep that progress on this machine only. Progress SHALL NOT be sent to either host, and SpecForge SHALL NOT write GitHub's own viewed state, which would be an action on the pull request.

**Storage.** Progress SHALL live in `review-progress.json` in the shared configuration directory, owned by the application service as the activity log is, created on the first mark and written atomically. It SHALL be keyed by the canonical reference: the provider, the owner and repository in lowercase, and the number. Each entry SHALL hold the head commit at the last mark (`lastMarkedHead`), the key of each marked file by its path, the keys of each file's viewed hunks by its path (`hunks`, left out while it is empty), the paths of the files the reader included in the review (`included`, left out while it is empty), and when the entry was last touched (`touchedAt`). An entry without `hunks`, as every entry written before hunk marks is, SHALL read as one with none, and an entry without `included`, as every entry written before skip patterns is, SHALL read as one that includes nothing.

**Marking.** `set_file_viewed(reference, path, viewed, head, base)` SHALL name the head and base commits the view rendered: GitHub's head and base commit ids, or BitBucket's source and destination commits. It SHALL refuse when the reference has no cached detail, when the path is not among that detail's files, or when either commit differs from the cached detail's, since a retarget changes patches without a push just as a push does. `set_hunk_viewed(reference, path, hunk, viewed, head, base)` SHALL name one hunk by its index among the file's hunks, counted from zero in the order the view renders them. It SHALL be refused in every case `set_file_viewed` is, when the file's hunks are not known (see *Keys*), and when the index is past the file's last hunk. An unmark of either kind SHALL never create an entry.

**Including.** `set_file_included(reference, path, included, head, base)` SHALL add the path to the entry's `included`, or remove it from them. It SHALL be refused in every case `set_file_viewed` is. Removing a path SHALL never create an entry. Including is kept by path, never by key, so no push or retarget undoes it. Including or excluding SHALL change no file or hunk key and SHALL NOT advance `lastMarkedHead`.

Every stored mark or unmark, of a file or of one of its hunks, SHALL also add the file's path to `included` when a skip pattern matches the file. A reader who has marked or unmarked a file has taken it into the review, so unmarking it leaves it unviewed rather than skipped again.

**Keys.** The service SHALL compute each file's key and each hunk's key itself, and no caller SHALL supply one:

$$\text{key}(f) = \begin{cases} \text{SHA-256}\bigl(\text{patch}(f)\bigr) & \text{when } f \text{ has patch text} \\ \bigl(\text{sha}(f),\ \text{status}(f),\ \text{previous}(f),\ \text{base branch}\bigr) & \text{else when GitHub gives } f \text{ a blob sha} \\ \bigl(\text{head commit},\ \text{base branch}\bigr) & \text{otherwise} \end{cases}$$

- A file with patch text, including one the budgets withheld, whose patch sits in the cached detail, SHALL be keyed by the hex-encoded SHA-256 of its patch bytes, never by a non-cryptographic or shortened hash, since the author controls the patch and keys persist across runs and toolchains.
- A file without patch text, whether binary, too large, or a GitHub entry with no `patch`, SHALL be keyed by GitHub's blob `sha` together with its status, its previous filename and the base branch's name, when GitHub gives a `sha`.
- Any other file, which includes every BitBucket file without patch text, SHALL be keyed by the head commit and the base branch's name. Any push or retarget then flags it changed since viewed, and the view SHALL say why.

A file's hunks are **known** when the cached detail holds their digests and the file has at least one hunk. That is a file with patch text, shown or withheld, from the detail read, and a file GitHub sent without its patch once a file read of it has been kept. A hunk's key SHALL be computed from its **body**: the bytes from just after its `@@` header line to the end of its last line, each line's marker and newline and any `\ No newline at end of file` line included. The bytes SHALL be exactly as the provider sent them, or as the local diff of a file read wrote them. The header, with its line ranges and its section heading, SHALL take no part, so a hunk whose lines a push leaves alone keeps its key wherever it moves. Identical bodies in one file SHALL be numbered in order, so marking one never marks another:

$$\text{key}(h_i) = \bigl(\text{SHA-256}(\text{body}(h_i)),\ n_i\bigr) \qquad n_i = \bigl|\{\, j \le i : \text{body}(h_j) = \text{body}(h_i) \,\}\bigr|$$

The digest SHALL be the full, hex-encoded SHA-256 of the bytes as received, never of decoded text and never shortened, for the file key's reasons.

**Writes.** For a file with current key $$k$$, stored key $$S_f$$ and stored hunk keys $$S_h$$, a hunk $$h$$ SHALL be viewed when $$S_f = k$$ or $$\text{key}(h) \in S_h$$. Let $$H$$ be the file's current hunks and $$V$$ the keys of those that are viewed. Each write SHALL replace both stored values:

| Write | Stored hunk keys after it | Stored file key after it |
|---|---|---|
| mark the file | every current hunk's key when its hunks are known, else $$S_h$$ unchanged | $$k$$ |
| unmark the file | none | none |
| mark hunk $$h$$ | $$V \cup \{\text{key}(h)\}$$ | $$k$$ when that covers every hunk of $$H$$, else $$S_f$$ unchanged |
| unmark hunk $$h$$ | $$V \setminus \{\text{key}(h)\}$$ | none |

After any write to a file whose hunks are known, no stored hunk key of that file matches none of its current hunks.

**States.** A file's state SHALL be derived from its keys, its inclusion and the skip patterns alone:

$$\text{state}(f) = \begin{cases} \text{viewed} & S_f = k \;\lor\; \bigl(H \text{ known} \wedge \forall h \in H:\ \text{viewed}(h)\bigr) \\ \text{changed since viewed} & \text{else when } S_f \text{ is stored} \\ \text{partly viewed} & \text{else when } \bigl(H \text{ known} \wedge \exists h \in H:\ \text{viewed}(h)\bigr) \lor \bigl(H \text{ not known} \wedge S_h \ne \emptyset\bigr) \\ \text{skipped} & \text{else when } \text{match}(f) \ne \bot \wedge \text{path}(f) \notin I \\ \text{unviewed} & \text{otherwise} \end{cases}$$

where $$I$$ is the entry's included paths and $$\text{match}(f)$$ is the first skip pattern that matches the file, or $$\bot$$ when none does (see *Review Skip Patterns*). The reader's marks therefore always come first: a file with any stored mark keeps the state those marks give it, whether or not a pattern matches it. A skipped file has nothing stored, so a push or a retarget never makes it changed since viewed. Each file's progress SHALL carry the pattern that matches it, whether or not the file is skipped, whether its path is included, and a separate `generated` flag, set when the base commit's root `.gitattributes` marks the file generated (see *Generated Files Are Skipped*). The flag SHALL take no part in the state or in the counts: a generated file is a file to view like any other.

The view's header SHALL show "n of m files viewed", how many files are skipped when any are, and how many files are changed since viewed, counted from these states. Skipped files SHALL be left out of the files the header counts, never counted as viewed:

$$m = |F| - s \qquad s = \bigl|\{\, f \in F : \text{state}(f) = \text{skipped} \,\}\bigr|$$

where $$F$$ is the cached detail's files. A partly viewed file counts in neither viewed nor changed since viewed. `lastMarkedHead` SHALL advance only when a file or a hunk is marked, and SHALL only date that count ("since you last marked, at `abc1234`").

**Reading.** `get_review_progress(reference)` SHALL answer for that one pull request, never for the whole store, and only while its provider is enabled, with the states of the cached detail's files under the skip patterns stored when it answers, each file's hunk states in order (none when its hunks are not known), and the cached detail's head and base commits, which those hunk states belong to. While the provider is disabled it SHALL refuse without content.

**Pruning.** An entry untouched for 90 days whose pull request its own provider no longer lists SHALL be pruned, but only while that provider is enabled and its list is complete, once every enabled provider has completed a successful, non-stale refresh in this run, and never at load, when no snapshot exists yet. A disabled provider's empty list proves nothing, so its entries SHALL be kept. Neither does an incomplete one, so while a provider's list is incomplete its entries SHALL be kept too. A GitHub list is incomplete when it reports results withheld (an organisation blocked by single sign-on), and a BitBucket list when it reports skipped workspaces:

$$\text{prune}(e) \iff \text{now} - \text{touchedAt}(e) \ge 90\ \text{days} \;\wedge\; p(e) \in \text{enabled} \;\wedge\; \text{complete}(S_{p(e)}) \;\wedge\; e \notin S_{p(e)} \;\wedge\; \forall p \in \text{enabled}:\ \text{refreshedThisRun}(p)$$

where $$p(e)$$ is the entry's provider.

**Notifying.** Each stored mark or unmark, of a file or of a hunk, and each stored inclusion or exclusion, SHALL raise a `review-progress-changed` notice carrying the reference, on a broadcast the application service owns. The desktop application SHALL forward it to every window, and the web transport's event stream SHALL carry it to every tab. It SHALL never be emitted directly by a command, and SHALL NOT be a variant of the cache-event stream. Every view of one pull request in one service, whether in the center pane, in a pull-request window or in a tab served by the desktop's embedded server, therefore stays in step.

**Transports.** `get_review_progress`, `set_file_viewed`, `set_hunk_viewed` and `set_file_included` SHALL be served on both transports, since progress is local state of the person using SpecForge rather than a write to either host.

**Two writers.** A standalone `specforge-serve` running beside the desktop application is a second writer of the same file. (The activity log is not shared this way: only the instance holding its persistence lease writes it — `activity-log`, *Single Persisting Instance*.) Each process SHALL re-read the file before each write. This narrows lost marks without closing the race, and neither process sees the other's marks until it re-reads. A version of SpecForge from before hunk marks rewrites any entry it marks or unmarks without its `hunks`. Its write therefore drops that pull request's hunk marks and keeps its file marks. A version from before skip patterns likewise rewrites the entry without its `included`, so the files of that pull request the reader included are skipped again unless a mark of theirs holds.

#### Scenario: A mark survives a restart and never leaves the machine

- **WHEN** the user marks a file viewed, restarts SpecForge and reopens the pull request
- **THEN** once its detail has been read again, the file is still viewed
- **AND** no request carrying the mark was sent to either host

#### Scenario: A push that changes a file flags it

- **WHEN** a file marked viewed through its box has the lines of one of its four hunks changed in a later push
- **THEN** the file is changed since viewed, with one hunk to review
- **AND** the header's changed-since-viewed count includes it
- **AND** its other three hunks are still viewed

#### Scenario: A push that leaves a file alone keeps its mark

- **WHEN** a later push changes other files and leaves a viewed file's patch byte-identical
- **THEN** that file is still viewed

#### Scenario: A file keyed by the head commit says why it changed

- **WHEN** a binary file of a BitBucket pull request was marked viewed and a later push changes the head commit
- **THEN** the file is changed since viewed
- **AND** the view says why

#### Scenario: A file without a patch is keyed by GitHub's blob

- **WHEN** a GitHub file with no `patch` and with a blob `sha` was marked viewed, and a later push leaves its `sha`, status, previous filename and base branch unchanged
- **THEN** the file is still viewed

#### Scenario: A mark against a different head is refused

- **WHEN** `set_file_viewed` names a head commit that differs from the cached detail's
- **THEN** the mark is refused and nothing is stored

#### Scenario: A path outside the detail is refused

- **WHEN** `set_file_viewed` names a path that is not among the cached detail's files
- **THEN** the mark is refused and nothing is stored

#### Scenario: Marking needs a cached detail

- **WHEN** `set_file_viewed` names a reference with no cached detail
- **THEN** the mark is refused and nothing is stored

#### Scenario: Unmarking creates nothing

- **WHEN** `set_file_viewed` unmarks a file of a pull request that has no entry
- **THEN** no entry is created

#### Scenario: The header counts progress

- **WHEN** a pull request has ten files, none of which a skip pattern matches, of which four are viewed and one is changed since viewed
- **THEN** the header shows "4 of 10 files viewed" and one file changed since viewed

#### Scenario: Progress is answered only while the provider is enabled

- **WHEN** GitHub is disabled and `get_review_progress` is invoked for a GitHub reference
- **THEN** it refuses without content

#### Scenario: Pruning waits for the lists

- **WHEN** SpecForge starts with an entry untouched for 120 days whose provider is enabled
- **THEN** the entry is not pruned at load
- **AND** it is pruned once every enabled provider has completed a successful, non-stale refresh in which its pull request is not listed

#### Scenario: Switching every provider off prunes nothing

- **WHEN** both providers are disabled and an entry has been untouched for 120 days
- **THEN** the entry is kept

#### Scenario: An incomplete list prunes nothing of its provider

- **WHEN** GitHub's successful refresh reports results withheld from an organisation that requires single sign-on, and a GitHub entry untouched for 120 days is not in the list
- **THEN** the entry is kept until a refresh that withholds nothing leaves it out

#### Scenario: A disabled provider's entries are kept

- **WHEN** BitBucket is disabled, GitHub is enabled and has completed a successful, non-stale refresh, and a BitBucket entry has been untouched for 120 days
- **THEN** the entry is kept

#### Scenario: A mark in one window reaches every view

- **WHEN** the user marks a file viewed in a pull-request window while the center pane and a tab served by the desktop's embedded server show the same pull request
- **THEN** both receive `review-progress-changed` and show the file viewed

#### Scenario: The browser skin marks files

- **WHEN** the browser skin sends `set_file_viewed` for a file of a pull request whose detail is cached
- **THEN** the web transport dispatches it and the mark is stored

#### Scenario: A second process's earlier mark is kept

- **WHEN** a standalone `specforge-serve` has stored a mark, and the desktop application then marks another file of the same pull request
- **THEN** the stored entry holds both marks

#### Scenario: A rebase that only moves a file's hunks keeps it viewed

- **WHEN** a viewed file's pull request is rebased onto a base that added lines above the file's hunks, so that every hunk's line ranges change and none of its lines do
- **THEN** the file is still viewed

#### Scenario: Marking a hunk leaves the others alone

- **WHEN** the reader marks the second of a file's three hunks viewed
- **THEN** the second hunk is viewed and the first and third are not
- **AND** the file is partly viewed

#### Scenario: Marking a file marks every hunk

- **WHEN** the reader marks a file of four hunks viewed
- **THEN** all four hunks are viewed
- **AND** the entry stores the file's key and its four hunk keys

#### Scenario: Marking the last hunk marks the file

- **WHEN** three of a file's four hunks are viewed and the reader marks the fourth
- **THEN** the file is viewed
- **AND** the entry stores the file's key

#### Scenario: Unmarking a hunk keeps the others viewed

- **WHEN** a file of four hunks was marked viewed through its box before hunk marks existed, so its entry stores its key and no hunk keys, and the reader unmarks one of its hunks
- **THEN** the file is partly viewed, with the other three hunks still viewed
- **AND** the entry stores those three hunk keys and no key for the file

#### Scenario: Unmarking a file clears its hunks

- **WHEN** a file has two viewed hunks and the reader unmarks the file
- **THEN** the file is unviewed
- **AND** the entry stores neither its key nor any of its hunk keys

#### Scenario: Identical hunks are marked apart

- **WHEN** a file has two hunks whose bodies are byte-identical and the reader marks the first viewed
- **THEN** the first is viewed and the second is not

#### Scenario: A hunk is keyed by the bytes the provider sent

- **WHEN** a hunk of a BitBucket pull request holding the Latin-1 byte `0xE9` was marked viewed, and a later push replaces that byte with `0xE8`, which decodes to the same replacement character
- **THEN** that hunk is unviewed

#### Scenario: Stored hunk keys follow the file's hunks

- **WHEN** a later push changed one of a file's viewed hunks, and the reader then marks another hunk of that file
- **THEN** the entry stores no key for the changed hunk's earlier body

#### Scenario: A hunk mark needs the file's hunks

- **WHEN** `set_hunk_viewed` names a file GitHub sent without its patch that has not been loaded
- **THEN** the mark is refused and nothing is stored

#### Scenario: A hunk past the last is refused

- **WHEN** `set_hunk_viewed` names hunk 4 of a file with four hunks
- **THEN** the mark is refused and nothing is stored

#### Scenario: A loaded file's hunks become known

- **WHEN** a file GitHub sent without its patch has been loaded
- **THEN** `get_review_progress` gives its hunk states
- **AND** `set_hunk_viewed` marks its hunks

#### Scenario: A file without hunks keeps a file mark only

- **WHEN** a binary file is marked viewed
- **THEN** it is viewed
- **AND** its progress carries no hunk states

#### Scenario: An unloaded file with hunk marks is partly viewed

- **WHEN** one hunk of a file GitHub sent without its patch was marked viewed, and after a restart the detail has been read again but the file has not been loaded
- **THEN** the file is partly viewed, with no hunk states

#### Scenario: Hunk states name their detail

- **WHEN** `get_review_progress` answers for a pull request whose cached detail has the head commit `abc1234` and the base commit `0f1e2d3`
- **THEN** the answer names those two commits

#### Scenario: A hunk mark reaches every view

- **WHEN** the user marks a hunk viewed in a pull-request window while the center pane shows the same pull request
- **THEN** the center pane receives `review-progress-changed` and shows the hunk viewed

#### Scenario: The browser skin marks hunks

- **WHEN** the browser skin sends `set_hunk_viewed` for a hunk of a file of a pull request whose detail is cached
- **THEN** the web transport dispatches it and the mark is stored

#### Scenario: An entry from before hunk marks reads unchanged

- **WHEN** `review-progress.json` holds an entry with file keys and no `hunks`
- **THEN** each of its files is in the state it was in before hunk marks existed

#### Scenario: A matching file with nothing stored is skipped

- **WHEN** the skip patterns hold `**/tests/**` and a pull request changes `crates/core/tests/parse.rs`, of which nothing is stored
- **THEN** `get_review_progress` gives that file the state skipped, the pattern `**/tests/**`, and no inclusion
- **AND** no entry is created

#### Scenario: Skipped files are counted apart

- **WHEN** a pull request has ten files, of which three are skipped, four are viewed and none is changed since viewed
- **THEN** the header shows "4 of 7 files viewed" and three files skipped

#### Scenario: A push never brings a skipped file back

- **WHEN** a skipped file's patch changes in a later push
- **THEN** the file is still skipped
- **AND** the header's changed-since-viewed count does not include it

#### Scenario: Including a skipped file

- **WHEN** the reader includes a skipped file through `set_file_included`
- **THEN** the file is unviewed, still carries its matching pattern, and is included
- **AND** `lastMarkedHead` is unchanged
- **AND** every view of the pull request receives `review-progress-changed`

#### Scenario: Inclusion survives a push

- **WHEN** an included file's patch changes in a later push
- **THEN** the file is still included and unviewed

#### Scenario: Excluding creates nothing

- **WHEN** `set_file_included` removes a path of a pull request that has no entry
- **THEN** no entry is created

#### Scenario: Including is refused as a mark is

- **WHEN** `set_file_included` names a head commit that differs from the cached detail's
- **THEN** it is refused and nothing is stored

#### Scenario: Marking a matching file includes it

- **WHEN** the reader marks a skipped file viewed and later unmarks it
- **THEN** the file is viewed after the mark and unviewed after the unmark, and included after both

#### Scenario: An older entry's marks outrank the patterns

- **WHEN** an entry written before skip patterns stores the key of `src/app.test.ts` and no `included`, and the skip patterns hold `*.test.{js,jsx,ts,tsx,mjs,cjs}`
- **THEN** the file is viewed while its key holds
- **AND** it is changed since viewed, not skipped, after a push changes it

#### Scenario: A generated file is skipped
- **WHEN** the base commit's root `.gitattributes` holds `dist/** linguist-generated` and the pull request changes `dist/app.js`, which no skip pattern matches
- **THEN** `dist/app.js` is not skipped: it is unviewed, flagged generated, and counted among the files to view
- **AND** it starts collapsed, labelled "Generated (.gitattributes)"
- **AND** marking it viewed counts it in "n of m files viewed"

### Requirement: Generated Files Are Skipped

A pull request's **generated files** SHALL be those its base commit's root `.gitattributes` marks with `linguist-generated` set, as linguist reads the attribute, by the last matching line, read with git's attribute pattern rules for that file: the attribute set, or given any value but `false` (`linguist-generated`, `=true`, `=1`, `=yes`), SHALL mark the file; `-linguist-generated`, `!linguist-generated` and `linguist-generated=false` SHALL NOT. No other attribute, macro or nested `.gitattributes` SHALL be honoured.

**Never the rules' own file.** A file whose new or old path is the root `.gitattributes`, compared without regard to ASCII case, SHALL never be generated, so neither a change to the rules nor a rename out of them is hidden.

**The base branch's, never the pull request's own.** The attributes SHALL be read at the cached detail's base commit, the base branch's, never at the head and never from the diff: a pull request's own changes to `.gitattributes` SHALL NOT decide which of its files are generated. While a pull request changes `.gitattributes`, Files SHALL say so in a note above its file list, whether or not any file is generated ("This pull request changes .gitattributes; generated files follow the base branch's").

**Collapsed, never skipped.** The base is not always reviewed code: in a stacked pull request, or one retargeted to a branch the author owns, the author writes it too. A generated file SHALL therefore never be skipped and SHALL NOT leave the files to view, as GitHub's convention has it: it SHALL count in "n of m files viewed", Previous and Next SHALL reach it, and it SHALL be marked and unmarked as any file is. Its progress SHALL carry the `generated` flag (see *Review Progress*). The view SHALL label it "Generated (.gitattributes)" in its header and with a quiet "generated" marker in its file-tree row, whose tooltip says it in full, and SHALL start its section collapsed the first time a progress read flags it, once: the reader can expand it, and a later read, a push included, SHALL NOT collapse it again while the view lives. A reader who wants a file out of the review uses their own skip patterns (see *Review Skip Patterns*).

The `.gitattributes` text SHALL come, once per cached detail's base commit and credential, whatever the head, from one **attributes read**, sent when review progress is first asked for at those commits: a GitHub contents `GET` of `.gitattributes` at the base commit, or a BitBucket `src` `GET` of `.gitattributes` at the base commit, scoped, budgeted, deadlined, redirect-free and classified as that provider's file text reads are (see *Pull-Request File Text Reads*). A base that is not a whole commit id (40 hexadecimal digits on GitHub; a payload commit on BitBucket) SHALL send nothing and leave nothing generated. A 404 SHALL mean no file and nothing generated. Any failure SHALL leave nothing generated and SHALL send nothing more until the next detail read of the pull request, which SHALL allow one retry, whether or not it reports new commits. A push while a read is out SHALL keep what it learns. When the attributes are learnt, the service SHALL raise `review-progress-changed` for the pull request. The text SHALL be kept with the cached detail under the terms its files are kept.

#### Scenario: The attributes are read once
- **WHEN** a pull request's progress is asked for twice at the same commits
- **THEN** one attributes read is sent

#### Scenario: No .gitattributes
- **WHEN** the attributes read answers 404
- **THEN** no file is generated and progress is unchanged

#### Scenario: Unset wins when it comes last
- **WHEN** `.gitattributes` holds `*.js linguist-generated` then `src/*.js -linguist-generated`
- **THEN** `src/app.js` is not generated and `dist/app.js` is

#### Scenario: Any value but false sets it
- **WHEN** `.gitattributes` holds `*.js linguist-generated=1` and `*.json linguist-generated=false`
- **THEN** `app.js` is generated and `app.json` is not

#### Scenario: A failed read is retried once per detail read
- **WHEN** the attributes read answers 500, and progress is asked for again
- **THEN** no second read is sent
- **AND** after a re-read of the same commits, the next progress ask sends one read

#### Scenario: A pull request cannot skip its own files
- **WHEN** the base commit has no `.gitattributes` and the pull request adds one holding `src/** linguist-generated`
- **THEN** no file is generated, every changed file under `src/` stays to be viewed
- **AND** Files says the pull request changes `.gitattributes`

#### Scenario: .gitattributes is never generated
- **WHEN** the base commit's `.gitattributes` holds `* linguist-generated` and the pull request changes `.gitattributes`, or renames `.GitAttributes` to `attributes.txt`
- **THEN** that file is not generated, and every other changed file is
- **AND** every file, generated or not, counts among the files to view

#### Scenario: A generated file starts collapsed once
- **WHEN** the reader expands a generated file's section and a later progress read, after a push, still flags it generated
- **THEN** the section stays expanded

#### Scenario: A base that is not a commit id sends nothing
- **WHEN** a GitHub pull request's cached base commit is not 40 hexadecimal digits
- **THEN** no attributes read is sent and no file is generated
