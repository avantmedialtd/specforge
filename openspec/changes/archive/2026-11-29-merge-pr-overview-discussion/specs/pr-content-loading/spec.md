## MODIFIED Requirements

### Requirement: Automatic Loads Follow Visible Content

Automatic loading SHALL begin only for content within one viewport height above or below its actual scroll viewport, while the document and the content's PR workspace tab are visible and its enclosing section/comment is expanded. One queue SHALL coordinate automatic changed-image, embedded-image and withheld-file reads within each PR presentation, admitting at most two such reads in flight:

$$I_{\text{changed images}} + I_{\text{embedded images}} + I_{\text{withheld files}} \le 2$$

Eligibility SHALL be rechecked immediately before starting each queued read. Waiting content that leaves the margin, becomes hidden/collapsed, loses its enabling preference or belongs to a disposed source/model SHALL be removed or suspended without starting a read. Disposing or pausing a queue SHALL prevent completion of an older promise from starting later work. A read already started SHALL be allowed to finish, but its result SHALL be applied only to its current source/model.

An item SHALL receive at most one automatic attempt per source/model generation. Failures, deferrals, rerenders, repeated observer entries and preference off/on cycles SHALL NOT form an implicit retry loop. A retryable failure SHALL retain an explicit retry control; no retry SHALL be scheduled by a timer. Duplicate occurrences of one embedded source in the same body and presentation SHALL share a read/result. Explicit user loads SHALL remain available and SHALL not duplicate an already in-flight read for that item.

Switching automation off SHALL stop new automatic work of that kind, without discarding previews already loaded. Near-viewport scheduling SHALL NOT be represented as a bound on all previously loaded content: loaded results remain until their source/model is replaced or their presentation closes.

#### Scenario: Opening a PR does not fetch all its content
- **WHEN** both preferences are on and a PR opens at Overview
- **THEN** only eligible near-viewport embedded images in Overview can start automatically
- **AND** no changed-file image or withheld diff loads from the hidden Files tab

#### Scenario: Mixed reads share the same concurrency limit
- **WHEN** two automatic reads of any supported kinds are in flight in one PR presentation
- **THEN** another eligible automatic read waits
- **AND** it starts only after a slot frees and it still qualifies

#### Scenario: Scrolling past a waiting placeholder cancels its queued read
- **WHEN** a placeholder leaves the near-viewport margin before its read starts
- **THEN** no read starts for that waiting entry

#### Scenario: Leaving Files pauses retained content
- **WHEN** the reader switches from Files to Overview while Files remains mounted
- **THEN** its waiting automatic file/image loads do not start
- **AND** a previously started promise settling does not pump hidden Files work

#### Scenario: Collapsed content is not fetched
- **WHEN** an image or withheld file is inside a collapsed section or minimized comment
- **THEN** it causes no automatic read until it is expanded and otherwise eligible

#### Scenario: Turning a preference off preserves loaded previews
- **WHEN** automatic images are switched off after one image has loaded and another is waiting
- **THEN** the loaded preview remains and the waiting image does not start
- **AND** explicit existing changed-file controls remain usable

#### Scenario: Failure is not retried by scrolling or toggling
- **WHEN** an automatic load fails or is deferred, then rerenders, leaves/re-enters the margin or its preference is toggled off/on
- **THEN** it makes no second automatic attempt for that source/model
- **AND** a retryable failure can be retried explicitly

#### Scenario: One embedded source appearing twice shares its result
- **WHEN** a published comment embeds the same canonical image source twice and both occurrences approach the viewport
- **THEN** that presentation performs only one read for that body/source generation

#### Scenario: Closing a view cannot leave a pumping queue
- **WHEN** a PR presentation unmounts while a read is outstanding
- **THEN** a late completion updates no unmounted view and starts no queued work
