# Install trial log, 2026-12-25

## Person 1 (network engineer)

Sessions: each on.sh call is a fresh login shell (stands in for closing/reopening the terminal). No browser.

1. `tar -xzf fixingpoint-linux-x86_64.tar.gz` ok. README.txt is short and clear.
2. `cd fixingpoint` (README: "Run these in this directory")
3. `./fps up` -> "FixingPointSystem is running. It keeps running when you close this terminal." + Web UI/Next/Stop. Clear.
4. `./fps demo` (README step 2) -> "fps: the local agent is not ready, see fps status / the log of the agent is .../agent.log" exit 1.
5. `./fps status` -> all "running", "online local", exit 0. Dead end.
BLOCKER: fps demo fails every time (immediately ~7 ms; again after 60 s; after down/up; with --port 9443; --json). No report.html. status says all is well; agent.log has only INFO; message says `fps status` (not ./fps) . Fix: make demo pass; print the actual reason.
   Diagnosis (outside Person 1's path): config taken from the fps binary, `fps config upload` ok; `fps run start CFG` without --agent -> "HTTP 409 Conflict: start run <id>: no agents for the run / name the local agent with --agent local"; with `--agent local` run completed, verdict passed, 1048/1048.
- BLOCKER count: commands to report = none reached (5 tried).
- MINOR token: `./fps token` prints "This token is the password of your install..." (stderr) then 64 chars; "install" although nothing is installed. Person 1 understands "password".
- Return in new terminal at home: `fps status` -> "-bash: fps: command not found"; `./fps status` -> "No such file or directory". SLOW: README/up screen should print the full path or `cd ~/Downloads/fixingpoint` first ("Stop: ./fps down" assumes directory).
- After cd: status good. Web UI: HTTP 200 on 127.0.0.1:8443, token accepted by API (200), wrong token 401. Sign-in page itself NOT seen.
- `./fps down` -> "stopped the agent / stopped the controller / The data stays in ..." clear.
Mistakes:
- demo before up: "fps: FixingPointSystem is not running; start it with: ./fps up" good.
- up twice: "FixingPointSystem is already running." + same block. good.
- wrong directory: shell errors only (above). Cannot be fixed by product except by printing full paths.
- down twice: "Nothing is running." good.
- status when down: "fps: nothing runs; start it with: ./fps up" good (exit 1).
- port busy (systemd-socket-activate as root on 127.0.0.1:8443): "fps: port 8443 is in use by a program of the user root; stop that program, or choose other ports with: ./fps up --port N" good; --port 9443 worked (Elsewhere line follows).
- unpack over running: tar silent, status still "running", old processes keep running; nothing says to restart. down/up kept the old run. MINOR.
Report (rendered from the diagnostic run with `fps report ID --format html`; Person 1 never gets it): says "Verdict: pass" clearly, but "sessions.failed_ratio == 0", "observed 0 == 0 holds for side=client", "Backend. local ran kernel", "Realism: The run reported no realism results.", a "Concurrent sessions" chart flat at 0 while 1048 sessions ran. Nothing says in words what was tested or that it stayed inside this computer. MINOR.

## Person 2 (system administrator)

[Correction from coordinator, mid-run] The `fps demo` BLOCKER above (and in Person 2) was caused by the test computer having NO NETWORK CARD (loopback only). Mark: "computer without a network card". The message is still wrong on such a computer (says "local agent is not ready" while status says all is well). Cleaning, restarting with a network card, and repeating.

Person 2 notes, computer without a network card (before the repeat):
- setup dry-run/real setup clear; second run "already installed; nothing else was changed". Restart: both services active (new boot), earlier run listed, new run with --agent local passed; demo failed as above.
- secrets: token files denied to user `other`; not in ps, journal, logs; /metrics and /healthz open without token.
- `./fps up` after permanent install, when the personal install had used --port 9443 before: starts a second personal copy on 9443 without any warning.
- `fps uninstall --purge` (cleanup): prints ~1000 "remove <file>" lines, then "FixingPointSystem is removed, with its data." Left: ~/.local/state/fps/configs.json (history of uploads) and the personal install's ~/.local/state/fixingpoint (expected: different install, not mentioned). Removed by hand, user `other` deleted.

# REPEAT: computer WITH a network card (host0 192.0.2.10/24), restarted 12:23
## Person 1
Commands to report: 4 (tar, cd, ./fps up, ./fps demo). demo output: clear (what, verdict passed, report path, web UI).
- demo before up: "fps: FixingPointSystem is not running; start it with: ./fps up" good.
- report.html text: "Verdict: pass"; but "sessions.failed_ratio == 0", "observed 0 == 0 holds for side=client", "Backend. local ran kernel", "Realism: The run reported no realism results.", "Concurrent sessions" 0/flat chart with 1048 sessions, "Failed session ratio" chart with y 0..1; nothing about "on this computer only" (terminal says it). MINOR. Fix: one plain sentence at top.
- "Open the report in a web browser": no command; a person double-clicks it (not checked, no desktop).
- New terminal: `fps status` / `./fps status` from home fail (shell). After cd: status good; page 200; token accepted; not reachable via 192.0.2.10 (000). down good.
- Port 8443 busy: clear message with --port; then `./fps demo` says not running / start with ./fps up (without --port) (MINOR). --port 9443 then demo passed. Port stays 9443 on later plain `up` (not said). 8080 busy: no effect (product does not use 8080).

## Person 2 (with network card)
- setup: dry-run lists steps and changes nothing; real setup clear. `sudo fps demo` passed; report written to /home/engineer/report.html owned by root (MINOR). Engineer without sudo: demo passed.
- user `other` (not added): token and data denied; message says how to be added. /metrics and /healthz open without token. All 3 ports on 127.0.0.1; not reachable on 192.0.2.10. Tokens found only in their token files (not journal, ps).
- restart: new boot 12:25:09; both units active, enabled, NRestarts=0; 2 earlier runs listed; new demo passed.
- second setup: download copy "already installed; nothing else was changed"; installed copy prints only the token readers line (MINOR).
- add colleague: `sudo /usr/local/bin/fps setup --operator other` -> other ran demo, passed.
- uninstall dry-run 1198 lines, uninstall ~1200 lines, nearly all file removals (MINOR/SLOW). Keeps /var/lib/fps, /var/lib/fps-agent, /var/lib/fps-setup, users fps/fps-agent, per-user ~/.local/state/fps and report.html.
- setup while `fps up` holds 8443: excellent message naming process and fix.
- reinstall: 4 old runs listed. Colleague lost group membership, must be re-added; reinstall does not say so (MINOR).
- Person 1's personal runs are not in the permanent install; setup does not say (MINOR).
- uninstall --purge: left per-user ~/.local/state/fps (upload history), ~/.local/state/fixingpoint (personal trial, incl. token and CA key), report.html files; journal entries. No message mentions them (MINOR).
- README says `sudo /usr/local/bin/fps uninstall ... keeps your data`: true.
Cleanup done; computer running and clean.
