# Writing Style

How code is written in this repository. These rules apply to every change,
whether made by a human or an AI agent.

## 1. Think Before Coding

- State assumptions explicitly. If uncertain, ask.
- When several interpretations exist, present them — do not pick silently.
- When a simpler approach exists, say so. Push back when warranted.
- If something is unclear, stop and name what is confusing. Do not guess
  past it.

## 2. Simplicity First

Write the minimum code that solves the problem:

- No features beyond what was asked.
- No abstractions for single-use code.
- No flexibility or configurability nobody requested.
- No error handling for scenarios that cannot happen.
- If a change could be half the size, make it half the size.

## 3. Surgical Changes

Touch only what the task requires:

- Do not improve adjacent code, comments, or formatting while editing.
- Do not refactor things that are not broken.
- Match the existing style of the file, even when you would write it
  differently.
- Mention unrelated dead code instead of deleting it.
- Do remove what your own change made unused: imports, variables, functions.

Every changed line should trace back to the request.

## 4. Duplication and Abstraction

- Prefer repetition over the wrong abstraction.
- When similar logic appears in a small number of places, leaving it as-is
  is often the cheaper choice in Rust: extracting it usually costs type
  parameters, lifetimes, or trait objects that every later reader must pay
  for.
- Extract only when the abstraction itself is easier to read than the copies.

## 5. Error Handling

- Handle errors at appropriate boundaries rather than wrapping every line in
  ceremony.
- A failed database, storage, or network operation must never be silently
  ignored.
- A function that cannot do anything useful with an error should pass it
  upward instead of inventing a hollow recovery.

## 6. Comments

- Write comments sparingly. A comment should say what the code cannot: why
  an unusual approach was chosen, or a fact about the domain that the type
  system cannot express.
- Never use comments to narrate behavior — unclear code should be fixed, not
  explained.
- Style and convention knowledge belongs in this document, not in comments.
