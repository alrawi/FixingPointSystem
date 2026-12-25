# CON-38 The contracts say what set and pattern do

Contracts. The text of `contracts/README.md` and `contracts/extension/README.md`, and one description in `contracts/schemas/scenario.schema.json`. The change is issue #950. It lands with ENG-32 (issue #951), which changes the engine. The owner agreed on 2026-12-25 that `set` keeps the text that it stored (issue #947).

Problem. The documents said that `set` parses its result as a command line override. The engine did so, and a stored `03` was sent as `3`, `.4` as `0.4`, and bytes that are not UTF-8 were replaced, without any message. No document said that `expect.pattern` is literal text. Rule 5 of the template grammar said that the controller registry accepts a module named `profiles`, `dist`, or `all`, but the registry rejects all eight reserved names.

## What changes

| Place | Change |
|---|---|
| `contracts/README.md`, Module calls and Variables across `after` | A `set` result is an `int`, `float`, or `boolean` only when that value renders back to the same bytes. Other text stays text, and other bytes stay bytes. Text that spells a number still reads as one where a number is asked for. Command line overrides and test parameters keep their rule |
| `contracts/README.md`, rule 5 of the grammar | The validator and the registry reject all eight reserved names |
| `contracts/extension/README.md`, Template functions | The same rule of `set`, as an extension sees it |
| `contracts/schemas/scenario.schema.json`, `expect.pattern` | A `description`: literal text, no placeholders |

No version moves. The schema accepts the same documents. The copy that the controller registry embeds, `controller/internal/registry/schema/scenario.schema.json`, changes with it, because a test keeps the two byte identical. Besides that, no file under `contracts/examples/` changes, and `engine_api` stays at 0.2.8.

## Compatibility

A scenario changes its bytes only when it stored a text that is a number or boolean in another form than the engine writes it, or bytes that are not UTF-8, and then it sends what it stored. A module function receives text where it received a number for such a value on an `any` parameter. ENG-32 lists the forms.
