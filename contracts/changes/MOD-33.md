# MOD-33: white space around a stored number

- Contract: the text of `contracts/README.md`, Variables across `after`. No version moves; no schema, proto, OpenAPI or checker change.
- The text now says what the engine does today. White space around an integer written in digits, with an optional sign, does not matter in a count and in an `int` argument of a core function, so a length that an `expect` with a `pattern` consumed with its line end, such as `64\r\n`, is the count 64. A float form of an integer, such as `2.` or `1e3`, reads as an integer there only without white space. A parameter of a module function gets the text as it is.
- The scenario `length_prefix` of `modules/_template/` and the guide `modules/AGENTS.md` rest on this rule. The tests `a_length_with_its_line_end_is_a_number_and_keeps_its_bytes` and `a_float_form_with_white_space_is_no_integer` of `engine/fps-flow` hold it.
- Clarification, additive. Vetted under D13 on 2026-12-25 (#993).
