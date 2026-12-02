# System Overview

## Purpose

This project is the desktop client of the visual regression review system. It
connects to the visual-test-app server over HTTP and gives the reviewer a
native interface for browsing screenshot sets, creating comparisons, inspecting
results, and saving review decisions.

## Scope boundaries

In the current version:

- All persistent state lives on the server. The client holds no catalog,
  comparison, or review data of its own.
- The client never performs image comparison itself and never talks to the
  database or object storage directly.
- Storybook screenshot capture is outside the system.
- Screenshot capture and additional client features are deliberately out of
  scope for this phase.

## Application shape

The app has two pages behind a navigation bar:

| Page | Purpose |
| --- | --- |
| Saved | Browse projects, branches, screenshot sets, and past comparisons; inspect story trees and images; delete sets or comparisons. |
| Comparison | Choose a reference set and a test set, create a comparison, watch it complete, and review the result. |

Both pages share one `CatalogStore`, created once at startup. It loads the
catalog from the server and notifies observers when data arrives.

## Module organization

```text
src/
  main.rs               process entrypoint: window, theme, services
  app.rs                root view: navigation bar and active page switching
  app_services.rs       app-wide services registered as a GPUI global
  catalog_store.rs      shared catalog state and refresh logic
  server_api.rs         request/response types copied from the server crate
  server_client.rs      blocking HTTP client for the server API
  settings.rs           small user-preference file persistence
  components/           pieces shared across pages
  pages/
    saved/              the Saved page: view, state, page-private components
    comparison/         the Comparison page: view, state, page-private components
```

`src/pages/<page>/` is private to its page; shared pieces live in
`src/components/`. `src/main.rs` stays a thin entrypoint.

## Runtime flow

1. `main.rs` initializes `AppServices`: the HTTP server client and shared UI
   state.
2. The server base URL comes from the build-time configuration described
   below.
3. `CatalogStore` requests `/catalog` on a background thread and publishes the
   result when it arrives.
4. The user works on the two pages; all data mutations go through the server
   API, and the affected views refresh from server responses.
5. Which projects are visible in the Saved page tab bar is the one persisted
   user preference, stored in a small JSON file in the user home directory.

## Configuration

The server base URL is compiled into the binary: `build.rs` forwards
`VISUAL_TEST_APP_SERVER_URL` at build time, and the binary falls back to
`http://127.0.0.1:8787` when it is unset. A finished binary needs no
environment setup — it talks to the server it was built for.

This is a deliberate simplification for the current phase, not the intended
final design. The planned direction is in-app server configuration, so that a
user can point the app at a different server without rebuilding. Until that UI
exists, compile-time configuration keeps the binary self-contained for the
single local-server workflow the app is used with today.

## Server contract

`src/server_api.rs` is a copy of the server crate's `api/src/lib.rs`. The two
files are meant to stay identical, so the client and server can never drift
into disagreement about field names or shapes. The HTTP layer underneath is a
blocking reqwest client; blocking calls always run on background threads, never
on the UI thread.
