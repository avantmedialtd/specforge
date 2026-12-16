## ADDED Requirements

### Requirement: Commit File Text Reads

`get_commit_file_text(repoId, sha, path, oldPath)` SHALL read one changed file's new version in a commit as text, from local git, for context expansion in commit detail (see the *Hidden Context Can Be Expanded* requirement in the `diff-view` capability). It SHALL read on the same recipe and with the same argument hygiene as the commit's image read (object ids only from git's own output, literal pathspecs, the revision after `--end-of-options`), in a bounded number of git processes whatever the file's size, and SHALL answer the version's lines, or a refusal when the file was deleted, the version passes 8 MiB, or it holds a NUL byte or is not valid UTF-8.

#### Scenario: Expanding a commit's file
- **WHEN** the reader expands context in a file of a commit shown in commit detail
- **THEN** the file's new version is read once from local git, with no network request

#### Scenario: A binary file is refused
- **WHEN** the text read is asked for a version holding a NUL byte
- **THEN** it answers a refusal and nothing is expanded
