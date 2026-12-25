## [2026-12-25] plan | Two more rules for the module check

The author of MOD-33 wrote two modules by the guide and named the faults that no tool finds. AGT-41 takes two of them as rules of `fps-agent module check`: a manifest default that differs from the value under `vars`, and a literal backslash from single quotes. Bytes that nobody reads become an error of `module test` in AGT-36. The capture that cuts a session after 1 MiB without a word is bug #986.

## Shared page notes

none
