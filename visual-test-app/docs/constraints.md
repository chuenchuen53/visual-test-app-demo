# Constraints

This document collects constraints that are easy to violate accidentally
because the failure is invisible in code review or appears far from its cause.

## The copied server contract

`src/server_api.rs` is a byte-for-byte copy of the server crate's
`api/src/lib.rs`. Do not edit it to fit a client-side need: the copy only
works because the two files stay identical. If the contract needs to change,
the change happens in the server repository first and the file is copied again.
Local additions or "small fixes" in this file silently break that discipline.

## Stable element identity

Repeated elements must have stable, domain-based element ids — scoped by their
owning project, branch, or set — never bare indices or labels. This is not
cosmetic:

- duplicate ids have crashed the debug build's accessibility tree in this
  project
- regenerated ids silently reset element-internal state such as scroll
  position and input focus

Two list boxes rendering similar content are exactly where duplicate ids slip
in. When a scroll position resets "for no reason" or the debug build panics in
the accessibility tree, suspect element identity first.

## Blocking HTTP never runs on the UI thread

`server_client` is a blocking reqwest client by design. Every call must run on
a background thread — one blocking call on the UI thread freezes the entire
interface for the duration of the network round trip. Nothing in the type
system prevents this mistake, and it passes review easily because the call
itself looks ordinary.
