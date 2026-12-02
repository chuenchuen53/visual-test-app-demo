# Behavior

## Scope

This document records what the client must do from the user's point of view.
Server-side semantics — classification rules, lifecycle states, deletion
consequences — are the server's contract and are not repeated here.

## Catalog loading

The catalog loads once when the app starts and can be refreshed explicitly.
While loading, the previous data stays visible. A failed load surfaces an
error rather than empty or misleading content.

Catalog responses can arrive out of order when refreshes overlap. Only the
latest request may update the view; stale responses are discarded.

The Saved page shows projects as selectable tabs. The chosen tabs survive
restarts. When a project disappears from the catalog, it also disappears from
the saved selection; when nothing valid remains, the first available project
becomes the selection.

## Comparison creation

A comparison can be created only when all of these hold:

- a reference branch and set are selected
- a test branch and set are selected
- the comparison name is non-empty

The name is always typed by the user; the app never invents one. Until every
input is present, the Compare action stays disabled.

Creation does not block the UI. The client polls the server until the
comparison reaches a terminal state, then displays the result or the failure
the server reported.

## Reviewing a comparison

Review decisions are presented as three states:

| State | Meaning |
| --- | --- |
| pending | no decision saved |
| approved | the change is accepted |
| rejected | the change is rejected, optionally with a comment |

Only `diff`, `added`, and `removed` items offer review controls. `same` and
`skip` items do not. Saving and clearing decisions go to the server
immediately; the client does not keep a local review draft.

## Error presentation

Server failures — unreachable server, rejected requests, failed comparisons —
are shown as errors in the relevant view. The app does not silently retry
mutations, and it does not present empty content as though loading succeeded.
