# Visual Test App

A desktop application in Rust on `gpui-kit`: the client half of the visual
regression review system. It connects to the visual-test-app server over HTTP
and owns no persistent state of its own.

## Scope

This file states the rules for changing this repository.

The project is in an early fast development phase. Do not write test files,
and do not perform UI verification runs: the owner tests manually. Only write
tests or drive the UI when the owner asks explicitly. The compile-time gates
in this file still apply to every change.

The server lives in a separate repository. Do not modify it as part of client
work; server changes are a separate task and must be explicitly requested.

Do not build these without being asked: screenshot capture, additional pages
or navigation entries, client-side image comparison, local data persistence
beyond the existing preferences file, or extra server endpoints.

## Documentation

Detailed project knowledge lives in `docs/`:

- `docs/system-overview.md` — application structure, module organization,
  runtime flow
- `docs/behavior.md` — what the app must do from the user's point of view
- `docs/constraints.md` — the copied server contract, stable element identity,
  blocking HTTP thread rules

Read `docs/constraints.md` before touching `server_api.rs`, element ids, or
any code that calls the server. Its rules are contractual.

When a change alters behavior or architecture, update the matching doc in the
same change. If this file and a doc ever disagree, treat it as a bug: fix the
documentation instead of silently picking one.

## Required reading

`gpui-kit` has its own guides, and they outrank habits imported from other
frameworks:

- Before any architecture, state-ownership, public API, naming, or testing
  decision: read the gpui-kit Coding Guides in full.
- Before any visual work — layout, spacing, color, density, component choice,
  interaction states, overlays — read the gpui-kit Design Guides in full.

## Configuration

The server base URL is compiled into the binary. Set
`VISUAL_TEST_APP_SERVER_URL` for the build; the binary uses
`http://127.0.0.1:8787` when it is unset.

`build.rs` forwards that one variable into the crate and tells Cargo to
rebuild when it changes. There is no runtime lookup and no layered
configuration system for this setting. A finished binary always talks to the
server it was built for.

This is a deliberate simplification, documented with its reasoning and future
direction in `docs/system-overview.md`. Do not add runtime overrides or a
configuration system without asking the owner.

## Architecture and state

- Folder depth mirrors breadth of use. `src/components/` holds pieces shared
  across pages. `src/pages/<page>/` holds one page: a thin entry `view.rs`,
  state and logic modules, and a `components/` folder used only inside that
  page.
- Page internals stay private to their page: `pub(in crate::pages::<page>)`,
  never `pub` or `pub(crate)`. Nothing outside the page may depend on them.
- Dependency direction goes downward only: leaf vocabulary types, then feature
  modules, then `app.rs`, then `main.rs`. A deeper module never imports a
  shallower one.
- Genuinely app-wide services live in the `AppServices` GPUI global,
  registered once before the window opens. State with a natural owner does not
  belong there: passing one constructor parameter is not pain, and hidden
  dependencies are not convenience. The shared splitter position is the one
  deliberate exception — the user wants one position across pages.

## Writing style

Follow `docs/writing-style.md` for every change: thinking before coding,
simplicity first, surgical changes, duplication, error handling, and comments.


## Required checks

After every code change, these must pass with zero warnings before reporting
the change as done:

```bash
cargo fmt
cargo clippy --all-targets -- -D warnings
```

Do not silence warnings with `#[allow]` unless the owner explicitly approves.
Fix the cause instead.

## UI verification

Only when the owner asks for it explicitly:

- Drive the running app with `orca computer`: read accessibility snapshots,
  click by element index, take screenshots.
- Verify the behavior that changed, not just that the window opens — click
  through the flow, and for navigation confirm the round trip.
- Never claim a UI check that did not happen. Report the concrete evidence:
  what the snapshot showed, or what the screenshot contains.
- Static text does not appear in the accessibility tree. When a snapshot
  cannot prove a visual result, take a screenshot.
- Element indices are unstable across snapshots. Re-read the snapshot
  immediately before each click; never reuse an index captured earlier.
