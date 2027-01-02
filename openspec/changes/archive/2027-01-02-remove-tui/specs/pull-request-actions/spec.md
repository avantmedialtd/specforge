## MODIFIED Requirements

### Requirement: Pull-Request Reviewing in the Desktop App and the Browser Skin

The native desktop application and the browser skin SHALL let a reviewer review a pull request with the same actions: comments on one current diff line or on a range of lines of one side within one hunk, replies to existing review threads, and an Approve or Request changes decision, each subject to the pull request's current capabilities and each sent at once.

The center-pane and detached-window presentations of a pull request SHALL offer the same actions, and so SHALL the browser skin, inside the boundary of *Browser Review Actions Hold to the Trusted Boundary*, through the shared application service. No comment or decision SHALL merge, close, decline or reopen a pull request, or resolve or reopen a thread; those happen only through *Immediate Pull-Request Actions*. SpecForge SHALL expose no action that creates a first-class structured suggestion item, or changes repository content or local git state. User-authored comment Markdown remains opaque prose and SHALL NOT be rewritten or censored merely because a provider may render some Markdown sequence specially.

#### Scenario: Both native presentations can review

- **WHEN** an actionable pull request is shown in the native main window and in its native pull-request window
- **THEN** both offer the same comment, reply and outcome controls

#### Scenario: The browser skin can review

- **WHEN** the same pull request is opened in the browser skin of a server bound to loopback
- **THEN** it offers the controls the native presentations offer, with the same outcomes

#### Scenario: A comment changes nothing but the conversation

- **WHEN** a comment, a reply or a decision is sent
- **THEN** it does not merge, decline, close or reopen the pull request, or resolve or reopen a thread
- **AND** no branch content or local work changes

### Requirement: Action Invalidations Reach Every Review Surface

The application service SHALL publish a review-action invalidation after every action that took effect, on a broadcast separate from cache events and `ServiceNotice`. Each invalidation SHALL carry only the canonical pull-request reference. The Tauri shell SHALL forward this broadcast to native windows, and the web server SHALL forward it to browser tabs over its event stream (see the *Event Transport Reproduces the Frontend Event Contract* requirement in the `web-ui` capability). Both SHALL use the one event name, `review-action-changed`, and the one payload the application layer defines for it. A refused action SHALL publish nothing.

The main and detached pull-request windows, and every browser tab showing the pull request, SHALL on the event read the pull request and its action state again. A receiver that missed an event SHALL obtain current state on mount. The broadcast is per process: a surface served by another process SHALL see the change on its next read.

#### Scenario: A comment posted in a detached window reaches the main window

- **WHEN** a reviewer posts a comment in a detached pull-request window
- **THEN** the main window showing that pull request receives the invalidation
- **AND** it reads the pull request again and shows the comment

#### Scenario: A desktop action reaches a browser tab

- **WHEN** a reviewer acts in a native window while a tab served by that application's web server shows the same pull request
- **THEN** the tab receives `review-action-changed` for that pull request over the event stream

#### Scenario: A browser action reaches the native windows

- **WHEN** a reviewer acts in a browser tab served by the desktop app's web server
- **THEN** the main and detached windows showing that pull request receive the invalidation

#### Scenario: The event names only the pull request

- **WHEN** an action invalidation is inspected
- **THEN** it contains a pull-request reference only
- **AND** it contains no comment, reply, note or credential-derived value

#### Scenario: A refused action is not announced

- **WHEN** an action is refused by the gate or by the provider
- **THEN** no invalidation is published
