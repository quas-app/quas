# 0014. Features for developing Quas exist only in development builds

- Status: Accepted
- Date: 2026-11-27

## Context

Developing Quas in Quas needs features that only make sense when Quas runs from its source with `npm run tauri dev`: running a workspace's checkout as Quas, knowing which checkout Quas was built from, keeping that checkout from being removed ([D1](../development.md#d1-developing-quas-in-quas)). In a packaged Quas they would do harm. A contributor with a workspace of Quas would see Run This as Quas, which quits Quas to run `tauri dev`, and the checkout Quas was built from, taken from `CARGO_MANIFEST_DIR`, is a path on the machine that built the release.

## Decision

- Development features live in `src-tauri/src/dev.rs`, compiled only with `debug_assertions`, which `tauri dev` builds have and `tauri build` release builds do not. Scripts they run, such as `scripts/run-as-quas.sh`, are included from there, so a release carries none of them.
- The commands the page calls for them exist in every build, so the page needs no build flag of its own; in a release build they report nothing to offer (an empty list) or refuse.
- They are specified in [docs/development.md](../development.md), numbered D1, D2, ..., apart from the product's requirements.

## Alternatives considered

| Alternative | Why not |
|---|---|
| A Cargo feature, such as `dev`, turned on for `tauri dev` | `tauri dev` would need it passed every time, and forgetting it silently drops the features; debug and release already draw the line where it belongs. |
| A runtime setting | The code and scripts would still ship, and a setting could be turned on by mistake. |
| A separate launcher app for development | A second program to build and keep in step with Quas, for a menu item and a script. |

## Consequences

- A debug build made by hand, such as `cargo build -p quas-app`, has the development features too; that is a development build as well.
- What `tauri dev` shows is not exactly what ships: checking a release means building one.
