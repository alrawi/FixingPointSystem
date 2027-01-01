## [2027-01-01] ingest | An agent takes a module from its controller

- The controller sends the manifest of each module with the plan, with the lines that prove it against the tree digest (CON-46, agent protocol 0.2.17, REST 0.23.0). An agent runs a module without functions of its own and without an extension from that, so nobody copies it to the agents.
- `fps module install` needs no `sudo` on a permanent install and prints no copy command for such an agent, and `--run` works with a controller on another computer.
- `fps-agent connect --installed-modules-only` turns it off for one agent.
- A vetting agent proposed the proof in place of a download of the whole tree.
- Checked with `fps up` and a client without access to its directories: `fps module install ./faraway --run` ran 64 of 64 sessions of a module that the directory of the agent does not hold.
- Updated [Agent](../Agent.md), [CLI](../CLI.md), and [Module Development](../Module-Development.md).
