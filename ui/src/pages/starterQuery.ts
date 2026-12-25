// SPDX-License-Identifier: GPL-3.0-only

import { useQuery } from "@tanstack/react-query";
import { fetchAgents, fetchModule, fetchModules } from "../api/client";
import { useApiClient } from "../auth/session";
import { pickScenario, pickTarget, starterText, type Missing } from "../config/starter";
import {
  presetChoice,
  splitCandidates,
  twoMachineText,
  type SplitChoice,
} from "../config/twoMachines";
import { useRunSettings } from "../runs/useRunMetrics";
import { modulesKey } from "./modulesQuery";
import { agentsKey } from "./runsQuery";

/**
 * The text of a new configuration, or what is missing to make it. It reads the agents and the
 * modules afresh, never from the cache, and again every few seconds while something is missing.
 */
export function useStarter(): {
  text?: string;
  scenario?: string;
  /** Set when the text is the test on two machines, because one machine cannot run it. */
  twoOnly?: SplitChoice;
  missing: Missing[];
  error: Error | null;
} {
  const client = useApiClient();
  const { pollMs } = useRunSettings();
  const fresh = { staleTime: 0, refetchInterval: pollMs * 5 } as const;
  const agents = useQuery({
    queryKey: agentsKey,
    queryFn: ({ signal }) => fetchAgents(client, signal),
    ...fresh,
  });
  const modules = useQuery({
    queryKey: modulesKey,
    queryFn: ({ signal }) => fetchModules(client, { signal }),
    ...fresh,
  });
  const scenario = useQuery({
    queryKey: ["starter-scenario", modules.data],
    queryFn: ({ signal }) =>
      pickScenario(modules.data ?? [], (name, version) =>
        fetchModule(client, name, version, signal),
      ),
    enabled: modules.isFetchedAfterMount && modules.data !== undefined,
  });
  const error = agents.error ?? modules.error ?? scenario.error;
  if (!agents.isFetchedAfterMount || agents.data === undefined || scenario.data === undefined) {
    return { missing: [], error };
  }
  const target = pickTarget(agents.data);
  // Agents that selected AF_XDP cannot take the test on one machine, but two of them can take a
  // side each.
  const pair = "what" in target ? presetChoice(splitCandidates(agents.data)) : undefined;
  if (pair !== undefined && typeof scenario.data === "string") {
    return {
      text: twoMachineText(pair, scenario.data),
      scenario: scenario.data,
      twoOnly: pair,
      missing: [],
      error,
    };
  }
  if ("what" in target || typeof scenario.data !== "string") {
    const missing = [target, scenario.data].filter(
      (part): part is Missing => typeof part === "object" && "what" in part,
    );
    return { missing, error };
  }
  return {
    text: starterText(target, scenario.data),
    scenario: scenario.data,
    missing: [],
    error,
  };
}
