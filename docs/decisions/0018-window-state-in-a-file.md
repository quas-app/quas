# 0018. The window's state is kept in a file

- Status: Accepted
- Date: 2026-12-04

## Context

Quas kept its window preferences, kept tabs ([F20](../requirements.md#f20-keeping-tabs-across-restarts)) and Aide's state in the webview's storage. That storage belongs to the webview, not the app: the app run with `npm run tauri dev` stores under its executable's name and the page's origin `http://localhost:1420`, and the built app under its identifier and `tauri://localhost`. So opening the built app showed none of the tabs the development one kept, and the reverse. The same split would hit anyone who changes how they run Quas, and the storage moves whenever the identifier does.

## Decision

- Everything the page kept in the webview's storage is kept in one JSON object in `store.json` in the app's data directory, where kept screens already are ([ADR 0011](0011-terminal-screens-on-disk.md)). It is written readable only by the user (0600), through a temporary file and a rename.
- The page reads the file once, before it starts, and then reads and writes a copy in memory, as it did the webview's storage. Every change writes the whole object again, one write at a time, the latest last; quitting waits for the last write.
- When there is no file yet, the keys Quas kept in the webview's storage (`quas.*`) are copied into it. The webview's storage is left as it was.

## Alternatives considered

| Alternative | Why not |
|---|---|
| Copy one webview's storage into the other once | Fixes today's pair only; the two drift apart again from the next change. |
| A file per key, or per workspace | More files and writes to keep consistent, for a store of well under a megabyte. |
| Tauri's store plugin | Another dependency for what two small commands do; its writes are not atomic by default. |
| SQLite | A database for one small object. |

## Consequences

- The built app and the development one share tabs, sizes and Aide's state. The test Quas ([D2](../development.md#d2-a-second-quas-for-testing)) has its own identifier, so its own file.
- Two Quas running at once on the same data directory write over each other's changes; the one that wrote last wins.
- Every change rewrites the file, about half a megabyte today. A drag that changes sizes as it goes writes one after another, never two at once, and the changes made during a write go out together in the next.
