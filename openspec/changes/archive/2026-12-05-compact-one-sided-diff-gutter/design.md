## Context

Unified rows reserve space for old and new line numbers. In an added or deleted file, one column stays empty on every row.

## Decisions

Use `oneColumnSide(hunks)`, the same test used by split layout. Check the whole file so the gutter never changes width between hunks. If the file has a context line or contains both additions and removals, keep both columns.

Keep the available line action beside its number. Derive the inset for hunk headings and line slots from the number of columns, including the extra room reserved for actions on touch devices.
