## ADDED Requirements

### Requirement: Pull-Request File Text Reads

`get_pull_request_file_text(reference, path, head, base)` SHALL read one changed file's new version as text, for context expansion (see the *Hidden Context Can Be Expanded* requirement in the `diff-view` capability). It SHALL name the head and base commits the view rendered, and SHALL answer with one of three outcomes:

- `text`, carrying the version's lines;
- `changed`, when no detail is cached, either commit differs from the cached detail's, or no file of the cached detail has that path, after which the view reads the pull request again;
- `failed`, carrying a reason the view words: `deferred` with the time a read becomes possible, `unauthenticated`, `unavailable`, `refused` (a deleted file, a version past 8 MiB, a NUL byte or invalid UTF-8), `transient` or `redirected`.

The pull request's owner and repository SHALL come from the matched row, and the file's new path and the head commit from the cached detail, as an image read takes them (see *Pull-Request Image Reads*). A read SHALL send exactly one request: on GitHub, a contents `GET` of the new path at the head commit with the raw media type; on BitBucket, a `src` `GET` of the new path at the head commit. It SHALL be classified, deadlined and counted against the detail budget as that provider's file or image reads are, SHALL follow no redirect, and SHALL be refused before anything is sent while the provider is disabled, the pull request is not listed, or a path segment is `.` or `..`. The text SHALL be kept with the cached file while the credential generation and the commits stay the same, so a second expansion of the same file sends nothing, and dropped by a read reporting other commits.

#### Scenario: One read serves every expansion of a file
- **WHEN** the reader expands above two hunks of `src/api.ts` in a listed pull request
- **THEN** one request reads `src/api.ts` at the head commit, and the second expansion sends nothing

#### Scenario: A push since the view's read
- **WHEN** the reader expands context after the branch received a push the view has not read
- **THEN** the answer is `changed` and the view reads the pull request again

#### Scenario: A deleted file has no context to read
- **WHEN** a text read is asked for a deleted file
- **THEN** it answers `failed` as refused and sends nothing
