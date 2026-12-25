// SPDX-License-Identifier: GPL-3.0-only
//
// The test configuration editor. Forms and a YAML view edit one text. The
// browser checks the text against the JSON Schema of the contract on every
// change, and the controller validates a stored copy on request. See
// config/document.ts for what a round trip preserves.

import { useQueryClient } from "@tanstack/react-query";
import { useEffect, useMemo, useState } from "react";
import { Button } from "react-aria-components";
import { Link, useParams } from "react-router";
import {
  ApiError,
  createConfig,
  validateConfig,
  type Finding,
  type ValidationReport,
} from "../api/client";
import { useApiClient, useSession } from "../auth/session";
import { analyze, canonicalYaml, readPath, type ConfigIssue } from "../config/document";
import { ConfigModelProvider, useConfigDraft } from "../config/model";
import { TEST_CONFIG_SCHEMA } from "../config/schema";
import {
  CriteriaSection,
  GeneralSection,
  LoadSection,
  NetworkSection,
  ProfileSection,
  TimelineSection,
} from "../config/sections";
import { BLANK_TEXT } from "../config/starter";
import type { SplitChoice } from "../config/twoMachines";
import { configsKey, useConfig } from "./configsQuery";
import { StarterChoice } from "./StarterChoice";
import { useModules, useSignOutWhenUnauthorized } from "./modulesQuery";
import { useAgents } from "./runsQuery";
import { useStarter } from "./starterQuery";
import { useHeadingFocus } from "./useHeadingFocus";

function controllerIssue(finding: Finding): ConfigIssue {
  return {
    pointer: finding.path,
    message: finding.message,
    severity: finding.severity,
    source: "controller",
  };
}

/** The copy of the configuration that the controller holds. */
interface StoredCopy {
  id: string;
  name: string;
  /** The text that the controller holds, to tell whether the editor still shows it. */
  text: string;
}

/** The answer of the controller for one text. */
interface ControllerResult {
  text: string;
  issues: ConfigIssue[];
  report: ValidationReport | null;
}

type Notice = { kind: "ok" | "error"; text: string };

function ProblemList({ issues }: { issues: ConfigIssue[] }) {
  return (
    <ul className="problems">
      {issues.map((issue) => (
        <li key={`${issue.source}:${issue.pointer}:${issue.message}`}>
          <strong>{issue.source === "yaml" ? "YAML" : issue.source}</strong>{" "}
          {issue.line === undefined
            ? issue.pointer === ""
              ? ""
              : `${issue.pointer}: `
            : `line ${String(issue.line)}, column ${String(issue.column ?? 1)}: `}
          {issue.message}
        </li>
      ))}
    </ul>
  );
}

interface ConfigEditorProps {
  /** The text to start from. */
  initialText: string;
  /** Set when the text came from a stored configuration. */
  stored?: { id: string; name: string };
  /** The starter scenario of a new configuration, which the choice of machines needs. */
  scenario?: string | undefined;
  /** The two machines of a starter text that one machine cannot run. */
  twoOnly?: SplitChoice | undefined;
}

/** The editor for one configuration, new or loaded. */
export function ConfigEditor({ initialText, stored, scenario, twoOnly }: ConfigEditorProps) {
  const client = useApiClient();
  const { signOut } = useSession();
  const queryClient = useQueryClient();
  const modules = useModules();
  const { draft, setText, edit } = useConfigDraft(initialText);
  const [copy, setCopy] = useState<StoredCopy | null>(
    stored === undefined ? null : { ...stored, text: initialText },
  );
  const [result, setResult] = useState<ControllerResult | null>(null);
  const [notice, setNotice] = useState<Notice | null>(null);
  const [busy, setBusy] = useState<"save" | "validate" | null>(null);
  const heading = useHeadingFocus<HTMLHeadingElement>();

  const scenarios = useMemo(
    () =>
      (modules.data ?? []).flatMap((module) =>
        (module.scenarios ?? []).map((scenario) => `${module.name}/${scenario}`),
      ),
    [modules.data],
  );
  // Findings of the controller describe one text. After any edit they are stale.
  const controllerIssues = useMemo(
    () => (result?.text === draft.text ? result.issues : []),
    [result, draft.text],
  );
  const issues = [...draft.syntaxIssues, ...draft.schemaIssues, ...controllerIssues];
  const clean = draft.syntaxIssues.length === 0 && draft.schemaIssues.length === 0;

  async function store(text: string): Promise<StoredCopy> {
    const ref = await createConfig(client, text);
    const next = { id: ref.id, name: ref.name, text };
    setCopy(next);
    await queryClient.invalidateQueries({ queryKey: configsKey });
    return next;
  }

  function fail(error: unknown, text: string) {
    if (error instanceof ApiError && error.isUnauthorized) {
      signOut("The controller no longer accepts the token. Sign in again.");
      return;
    }
    const findings = error instanceof ApiError ? (error.problem?.errors ?? []) : [];
    setResult({ text, issues: findings.map(controllerIssue), report: null });
    setNotice({
      kind: "error",
      text: error instanceof Error ? error.message : "The request failed.",
    });
  }

  async function save() {
    const text = draft.text;
    setBusy("save");
    setNotice(null);
    try {
      const next = await store(text);
      setResult(null);
      setNotice({ kind: "ok", text: `Saved as a new configuration with the id ${next.id}.` });
    } catch (error) {
      fail(error, text);
    } finally {
      setBusy(null);
    }
  }

  async function validate() {
    const text = draft.text;
    setBusy("validate");
    setNotice(null);
    try {
      // The controller validates only stored configurations, so a changed text is stored first.
      const target = copy?.text === text ? copy : await store(text);
      const report = await validateConfig(client, target.id);
      setResult({ text, issues: report.findings.map(controllerIssue), report });
      setNotice({
        kind: report.valid ? "ok" : "error",
        text: report.valid
          ? `The controller accepts the configuration ${target.id}.`
          : `The controller found problems in the configuration ${target.id}.`,
      });
    } catch (error) {
      fail(error, text);
    } finally {
      setBusy(null);
    }
  }

  const title = stored === undefined ? "New configuration" : `Configuration ${stored.name}`;
  const status = !draft.parsed
    ? "The YAML has a syntax error. The forms are paused until it is fixed."
    : draft.schemaIssues.length > 0
      ? `The schema check found ${String(draft.schemaIssues.length)} ${draft.schemaIssues.length === 1 ? "problem" : "problems"}.`
      : "The configuration passes the schema check in the browser.";

  return (
    <>
      <h1 ref={heading} tabIndex={-1}>
        {title}
      </h1>
      <p>
        <Link to="/configs">Back to the configurations</Link>
      </p>

      <section aria-labelledby="ed-check" className="editor-check">
        <h2 id="ed-check">Checks</h2>
        <p role="status">{status}</p>
        {issues.length > 0 && <ProblemList issues={issues} />}
        <div className="editor-actions">
          <Button
            isDisabled={!clean || busy !== null}
            onPress={() => {
              void save();
            }}
          >
            Save as new
          </Button>
          <Button
            isDisabled={!clean || busy !== null}
            onPress={() => {
              void validate();
            }}
          >
            Validate on controller
          </Button>
        </div>
        <p className="hint">
          Saving always stores a new configuration. The controller validates stored configurations
          only, so validating changed text stores it first.
        </p>
        {busy !== null && (
          <p role="status">{busy === "save" ? "Saving the configuration" : "Validating"}</p>
        )}
        {notice !== null && (
          <p role={notice.kind === "error" ? "alert" : "status"} className={notice.kind}>
            {notice.text}
            {copy !== null && notice.kind === "ok" && (
              <>
                {" "}
                <Link to={`/configs/${encodeURIComponent(copy.id)}`}>Open the stored copy</Link>
                <RunLink id={copy.id} text={copy.text} />
              </>
            )}
          </p>
        )}
        {result?.text === draft.text && result.report?.capacity !== undefined && (
          <p>
            Agents required {String(result.report.capacity.agents_required ?? "unknown")}, agents
            available {String(result.report.capacity.agents_available ?? "unknown")}.
          </p>
        )}
      </section>

      {scenario !== undefined && (
        <StarterChoice
          initial={initialText}
          only={twoOnly}
          scenario={scenario}
          text={draft.text}
          setText={setText}
        />
      )}

      <div className="editor-grid">
        <div className="editor-forms">
          <ConfigModelProvider
            draft={draft}
            edit={edit}
            controllerIssues={controllerIssues}
            scenarios={scenarios}
          >
            <fieldset disabled={!draft.parsed} className="editor-fieldset">
              <legend className="visually-hidden">Configuration forms</legend>
              <GeneralSection />
              <NetworkSection />
              <ProfileSection />
              <LoadSection />
              <TimelineSection />
              <CriteriaSection />
            </fieldset>
          </ConfigModelProvider>
        </div>
        <div className="editor-yaml">
          <h2 id="yaml-heading">YAML</h2>
          <textarea
            aria-labelledby="yaml-heading"
            className="yaml"
            spellCheck={false}
            wrap="off"
            rows={36}
            value={draft.text}
            aria-invalid={!clean || undefined}
            onChange={(event) => {
              setText(event.target.value);
            }}
          />
        </div>
      </div>
    </>
  );
}

/** The agents that the port locations of the text pin a port to. */
function pinnedAgents(text: string): string[] {
  const ports = readPath(analyze(text).value, ["network", "ports"]);
  const agents = (Array.isArray(ports) ? ports : []).flatMap((port: unknown) => {
    const location = readPath(port, ["location"]);
    const [agent, iface] = typeof location === "string" ? location.split("/") : [];
    return agent !== undefined && agent !== "*" && iface !== undefined ? [agent] : [];
  });
  return [...new Set(agents)];
}

/**
 * A link to the run form with the stored copy and its agents chosen. It shows only while an
 * agent can take the run.
 */
function RunLink({ id, text }: { id: string; text: string }) {
  const agents = useAgents();
  const usable = (agents.data ?? [])
    .filter((agent) => agent.state === "online" || agent.state === "reserved")
    .map((agent) => agent.id);
  const pinned = pinnedAgents(text);
  if (usable.length === 0 || !pinned.every((agent) => usable.includes(agent))) return null;
  const query = new URLSearchParams([["config", id], ...pinned.map((agent) => ["agent", agent])]);
  return (
    <>
      {" "}
      <Link to={`/runs?${query.toString()}`}>Run this configuration</Link>
    </>
  );
}

/**
 * The route `/configs/new`. The starter text is made once, from what the controller has when the
 * page opens. Later changes of the agents or modules never touch the editor, so nothing that the
 * user typed is lost.
 */
export function NewConfigPage() {
  const [start, setStart] = useState<StarterStart | null>(null);
  if (start !== null) {
    const { text, scenario, twoOnly } = start;
    return <ConfigEditor initialText={text} scenario={scenario} twoOnly={twoOnly} />;
  }
  return <Starter onReady={setStart} />;
}

/** What the editor of a new configuration starts with. */
interface StarterStart {
  text: string;
  /** Set when the text is the starter test, and absent for a test written by hand. */
  scenario?: string | undefined;
  twoOnly?: SplitChoice | undefined;
}

/** Waits for the starter text, or says what the system lacks to make one. */
function Starter({ onReady }: { onReady: (start: StarterStart) => void }) {
  const starter = useStarter();
  const unauthorized = useSignOutWhenUnauthorized(starter.error);
  const heading = useHeadingFocus<HTMLHeadingElement>();
  const ready = starter.text;
  const { scenario, twoOnly } = starter;
  useEffect(() => {
    if (ready !== undefined) onReady({ text: ready, scenario, twoOnly });
  }, [ready, scenario, twoOnly, onReady]);
  const blocked = starter.missing.length > 0 || starter.error !== null;
  return (
    <>
      <h1 ref={heading} tabIndex={-1}>
        New configuration
      </h1>
      <p>
        <Link to="/configs">Back to the configurations</Link>
      </p>
      {ready === undefined && !blocked && (
        <p role="status" aria-live="polite">
          Looking for agents and modules
        </p>
      )}
      {starter.error !== null && !unauthorized && (
        <p role="alert" className="notice">
          The agents and modules could not be loaded. {starter.error.message}
        </p>
      )}
      {starter.missing.length > 0 && (
        <section aria-labelledby="missing-heading" className="notice">
          <h2 id="missing-heading">No test can run yet</h2>
          <ul>
            {starter.missing.map((missing) => (
              <li key={missing.what}>
                {missing.what} {missing.todo}{" "}
                <Link to={missing.page}>
                  {missing.page === "/agents" ? "See the agents" : "See the modules"}
                </Link>
              </li>
            ))}
          </ul>
          <p>This page fills in a test by itself when that is done.</p>
        </section>
      )}
      {blocked && !unauthorized && (
        <p>
          <Button
            onPress={() => {
              onReady({ text: BLANK_TEXT });
            }}
          >
            Write a test by hand
          </Button>
        </p>
      )}
    </>
  );
}

/** The route `/configs/:id`, which loads a stored configuration. */
export function StoredConfigPage() {
  const { id = "" } = useParams();
  const query = useConfig(id);
  const unauthorized = useSignOutWhenUnauthorized(query.error);
  const text = useMemo(
    () => (query.data === undefined ? null : canonicalYaml(query.data, TEST_CONFIG_SCHEMA)),
    [query.data],
  );
  const heading = useHeadingFocus<HTMLHeadingElement>();
  if (text !== null && query.data !== undefined) {
    return (
      <ConfigEditor key={id} initialText={text} stored={{ id, name: query.data.metadata.name }} />
    );
  }
  return (
    <>
      <h1 ref={heading} tabIndex={-1}>
        Configuration
      </h1>
      {query.isPending && (
        <p role="status" aria-live="polite">
          Loading the configuration
        </p>
      )}
      {query.isError && !unauthorized && (
        <p role="alert" className="notice">
          The configuration could not be loaded. {query.error.message}{" "}
          <Link to="/configs">Back to the configurations</Link>
        </p>
      )}
    </>
  );
}
