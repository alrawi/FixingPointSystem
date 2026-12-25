// SPDX-License-Identifier: GPL-3.0-only
//
// The choice between a test on one machine and on two (UI-11), and what the two
// machines need before the run. It shows once two agents can take a side.

import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { Button } from "react-aria-components";
import { fetchAgents } from "../api/client";
import { useApiClient } from "../auth/session";
import {
  GATEWAY_PLACEHOLDER,
  POOLS,
  presetChoice,
  routeCommands,
  splitCandidates,
  twoMachineText,
  type Candidate,
  type Side,
  type SplitChoice,
} from "../config/twoMachines";
import { useRunSettings } from "../runs/useRunMetrics";
import { agentsKey } from "./runsQuery";

const SIDES: readonly Side[] = ["clients", "servers"];

interface MachineFieldsProps {
  side: Side;
  choice: SplitChoice;
  candidates: readonly Candidate[];
  onChange: (next: SplitChoice) => void;
}

/** The selects for the agent and the port of one side. */
function MachineFields({ side, choice, candidates, onChange }: MachineFieldsProps) {
  const other: Side = side === "clients" ? "servers" : "clients";
  const { agent, port } = choice[side];
  const chosen = candidates.find((candidate) => candidate.id === agent);
  const ports = chosen?.ports ?? [];
  return (
    <div className="machine-fields">
      <label className="field">
        Agent for the {side}
        <select
          value={agent}
          onChange={(event) => {
            const id = event.target.value;
            const next = candidates.find((candidate) => candidate.id === id);
            // One agent cannot take both sides, so choosing that of the other side swaps the two,
            // each agent with its port.
            const swap = choice[other].agent === id;
            const target = swap ? choice[other] : { agent: id, port: next?.ports[0] ?? "" };
            const swapped = swap ? choice[side] : choice[other];
            onChange({ ...choice, [side]: target, [other]: swapped });
          }}
        >
          {chosen === undefined && <option value={agent}>{agent} (not online)</option>}
          {candidates.map((candidate) => (
            <option key={candidate.id} value={candidate.id}>
              {candidate.id}
            </option>
          ))}
        </select>
      </label>
      <label className="field">
        Port for the {side}
        <select
          value={port}
          onChange={(event) => {
            onChange({ ...choice, [side]: { agent, port: event.target.value } });
          }}
        >
          {!ports.includes(port) && <option value={port}>{port}</option>}
          {ports.map((name) => (
            <option key={name} value={name}>
              {name}
            </option>
          ))}
        </select>
      </label>
    </div>
  );
}

/** What each machine needs before the run, with the commands. */
function Needs({ choice }: { choice: SplitChoice }) {
  return (
    <>
      <h3>What the two machines need before the run</h3>
      <p>
        The agent sets up no addresses and no routes. Run these commands as root on each machine.
        They last until the machine restarts.
      </p>
      {SIDES.map((side) => {
        const commands = routeCommands(choice, side);
        const other = side === "clients" ? "servers" : "clients";
        return (
          <div key={side}>
            <h4>
              Machine of agent {choice[side].agent} (the {side})
            </h4>
            <p>Make the addresses of the {side} local to this machine:</p>
            <pre>{commands.local}</pre>
            <p>
              Then add the route to the {other}. With a firewall or a router between the machines,
              replace <strong>{GATEWAY_PLACEHOLDER}</strong> with the address of that device on the
              side of this machine. The port needs an address in the network of that device:
            </p>
            <pre>{commands.gateway}</pre>
            <p>With both machines on one network and no device between them, use this instead:</p>
            <pre>{commands.direct}</pre>
          </div>
        );
      })}
      <p>
        A device between the machines needs its own routes: to {POOLS.clients} through the machine
        of the clients, and to {POOLS.servers} through the machine of the servers. The clocks of the
        two machines must agree within 10 ms, unless the controller sets another limit, so keep both
        synchronized, for example with NTP.
      </p>
      <p>
        A firewall between the machines that blocks the traffic gives a failed verdict, which can be
        the result that you want.
      </p>
    </>
  );
}

interface StarterChoiceProps {
  /**
   * The starter text on one machine, or on two when `only` is set, which the editor starts with.
   */
  initial: string;
  /** Set when no agent can take a test on one machine: the two machines of the starter text. */
  only?: SplitChoice | undefined;
  scenario: string;
  /** The text that the editor shows. */
  text: string;
  setText: (text: string) => void;
}

/**
 * The choice writes its text into the editor. A text that the person edited stays until they ask
 * for the replacement.
 */
export function StarterChoice({ initial, only, scenario, text, setText }: StarterChoiceProps) {
  const client = useApiClient();
  const { pollMs } = useRunSettings();
  const agents = useQuery({
    queryKey: agentsKey,
    queryFn: ({ signal }) => fetchAgents(client, signal),
    refetchInterval: pollMs * 5,
  });
  const [two, setTwo] = useState(only !== undefined);
  const [choice, setChoice] = useState(only);
  // The last text that this choice wrote, to tell it from one that the person edited.
  const [written, setWritten] = useState(initial);
  const candidates = splitCandidates(agents.data ?? []);

  if (!two && candidates.length < 2) return null;

  const gone = two
    ? SIDES.flatMap((side) => {
        const agent = choice?.[side].agent ?? "";
        return candidates.some((candidate) => candidate.id === agent) ? [] : [agent];
      })
    : [];
  const afXdp = two
    ? candidates.filter(
        (candidate) =>
          candidate.afXdp === true && SIDES.some((side) => choice?.[side].agent === candidate.id),
      )
    : [];
  const offered = two && choice !== undefined && gone.length === 0;
  const target = !two ? initial : offered ? twoMachineText(choice, scenario) : undefined;

  /** Writes the text of the new choice, unless the person edited the one that is there. */
  function choose(nextTwo: boolean, next: SplitChoice | undefined) {
    setTwo(nextTwo);
    setChoice(next);
    if (text !== written) return;
    const usable =
      next !== undefined &&
      SIDES.every((side) => candidates.some((candidate) => candidate.id === next[side].agent));
    // A choice that offers nothing leaves the starter text behind.
    const replacement = !nextTwo || !usable ? initial : twoMachineText(next, scenario);
    setText(replacement);
    setWritten(replacement);
  }

  const edited = target !== undefined && text !== target && text !== written;

  return (
    <section aria-labelledby="machines-heading" className="machines">
      <h2 id="machines-heading">Machines</h2>
      <fieldset>
        <legend>Where the test runs</legend>
        <label>
          <input
            type="radio"
            name="machines"
            checked={!two}
            disabled={only !== undefined}
            onChange={() => {
              choose(false, choice);
            }}
          />{" "}
          One machine
        </label>
        <label>
          <input
            type="radio"
            name="machines"
            checked={two}
            onChange={() => {
              choose(true, choice ?? presetChoice(candidates));
            }}
          />{" "}
          Two machines
        </label>
      </fieldset>
      {only !== undefined && (
        <p className="hint">
          One machine needs an agent with the kernel backend. Start an agent with --backend kernel
          to get that choice.
        </p>
      )}
      {two && choice !== undefined && (
        <>
          {SIDES.map((side) => (
            <MachineFields
              key={side}
              side={side}
              choice={choice}
              candidates={candidates}
              onChange={(next) => {
                choose(true, next);
              }}
            />
          ))}
        </>
      )}
      <div role="status">
        {gone.map((agent) => (
          <p key={agent}>The agent {agent} is not online. Start it again, or choose another one.</p>
        ))}
        {afXdp.map((candidate) => (
          <p key={candidate.id}>
            The agent {candidate.id} selected AF_XDP: this test runs on the kernel backend there,
            and an agent that was started with --backend af_xdp refuses it.
          </p>
        ))}
        {offered && !edited && (
          <p>
            The YAML text now has the clients on {choice.clients.agent} and the servers on{" "}
            {choice.servers.agent}.
          </p>
        )}
      </div>
      {edited && (
        <p>
          You edited the YAML text, so it did not change.{" "}
          <Button
            onPress={() => {
              setText(target);
              setWritten(target);
            }}
          >
            Replace my changes with the test for this choice
          </Button>
        </p>
      )}
      {offered && <Needs choice={choice} />}
    </section>
  );
}
