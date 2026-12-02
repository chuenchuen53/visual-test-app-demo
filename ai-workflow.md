# AI-Assisted Workflow

A short account of how this project was designed and built with AI tools.

## Key steps

Every feature followed the same loop:

1. The requirement is stated in conversation.
2. The agent drafts a specification document for it.
3. The draft is reviewed by the human and revised by the agent, looping
   until the human approves it.
4. The approved spec is handed to a fresh agent session for implementation,
   keeping implementation context clean and the spec as the single input.
5. The implementation is tested — compile gates on every change,
   integration tests against real infrastructure for the server.
6. If implementation reveals the spec itself was wrong, the agent reports
   back and the spec is corrected rather than worked around. `behavior.md`
   in each project is the living result of this loop.

## How results were checked

- `cargo fmt` and `cargo clippy --all-targets -- -D warnings` — zero
  warnings, enforced after every change.
- `cargo test` on the server, including integration tests against real
  infrastructure.
- Manual UI testing of the client, plus scripted UI verification through
  accessibility automation for specific bug fixes.
- Critical review loops: AI output was regularly cross-examined rather than
  accepted — including cases where the AI's advice was wrong.

## Approximate time spent

2 nights.
