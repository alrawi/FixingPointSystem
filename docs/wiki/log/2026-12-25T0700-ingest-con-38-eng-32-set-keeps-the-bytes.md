## [2026-12-25] ingest | CON-38 and ENG-32: set keeps the bytes that it rendered

A `set` result is a number or boolean only when it renders back to the same bytes. Text such as `03` stays `03`, and bytes that are not UTF-8 stay bytes (`Value::Bytes`). Where a number is asked for, such text still reads as that number: counts, core functions, and `int` and `float` parameters of module functions, which the loader marks by the manifest catalogs. [Engine](../Engine.md) and [Contracts](../Contracts.md) describe it. The controller copy of the scenario schema follows the new `description` of `expect.pattern`.

## Shared page notes

**Module-Development.md, table of actions.** Replace the row of `set` with:

| `set` | A mapping from variable names to templates | The variable keeps the rendered bytes. It is an `int`, `float`, or `boolean` only when that value renders back to the same bytes, so `42` binds an integer. `03`, `.4`, `2.`, and `+5` stay text, and bytes that are not UTF-8 stay bytes. Text such as `03` still reads as 3 in a count, in a core function, and in an `int` or `float` parameter that takes the variable. Command line overrides and test parameters read `03` as the integer 3 |

Replace the row of `expect` with:

| `expect` | One of `pattern`, `bytes`, `min_bytes`, plus `timeout_ms` and, for UDP, `max_datagram` | `pattern` is literal text: placeholders are not rendered in it, so `{{ vars.x }}` waits for those very characters. It consumes through the first match, `bytes` consumes exactly N, `min_bytes` waits for N and consumes everything buffered. `bytes` and `min_bytes` may be templates. The default timeout is 10,000 ms. The consumed bytes become `last`. |

**Module-Development.md, after the table of template functions.** Add:

`fill(n)` draws printable bytes from letters, digits, the space, the characters `.,;:-_<>/="'`, and the line feed (LF). It never draws a carriage return (CR), so a `fill` body never holds CR LF, but it does hold lines that end with a bare LF. A protocol that ends a message with a line of its own, such as `.` in SMTP and POP3, needs a check for bare LF lines if the peer splits on LF.

**Module-Development.md, Watch out for.** Add:

**A stored number is text when it is not written as the engine writes it (ENG-32).** What you see: a module function fails with `argument 'value' of 'next' ...` or a text comparison gets `007` where it got `7` before. Why: `set` keeps the bytes that it rendered. What to do: declare a parameter that needs a number as `int` or `float`, which reads such text, and do not declare it `any` when the function expects an integer.

**Modules.md (MOD), outdated sentences.** In the HTTP/2 paragraph, "A flow cannot parse a frame with a variable, because `set` renders to text and corrupts binary data" is no longer true: `set` keeps binary bytes, and a `bytes` parameter takes them. In the SMB2 paragraph, "A `set` action keeps text, so a token that must stay intact travels as `smb2.hex(...)`" can read: a `set` action keeps bytes, and the `smb2.hex` round trip is no longer needed for that reason.

**Capture.md (CAP).** The sentence that a numeric token with trailing zeros changes its text when `set` stores it is no longer true. The literal letter can stay.
