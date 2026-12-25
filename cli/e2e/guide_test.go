// SPDX-License-Identifier: GPL-3.0-only

//go:build linux

//nolint:gosec // G204, G304: the test runs what the guide of this repository says, on files of a temporary directory.
package e2e

// modules/AGENTS.md is all that an author with a download reads, so every
// command block of it runs here as it is written, against a real controller and
// a real agent. A new block fails the test until the test says what it must do.
// The capture needs root and the decoder needs tshark: without them those
// blocks skip, and FPS_REQUIRE_DECODER=1 makes that a failure.

import (
	"encoding/json"
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"regexp"
	"slices"
	"strconv"
	"strings"
	"testing"
	"time"
)

const (
	guidePath     = "../../modules/AGENTS.md"
	referencePath = "../../docs/wiki/Module-Development.md"
	guideModule   = "acme_kv"
)

func readText(t *testing.T, path string) string {
	t.Helper()
	data, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	return string(data)
}

// blocks returns the fenced blocks of a page in one language.
func blocks(page, language string) []string {
	var out []string
	for _, m := range regexp.MustCompile("(?ms)^```"+language+"\n(.*?)^```$").FindAllStringSubmatch(page, -1) {
		out = append(out, m[1])
	}
	return out
}

// withoutComments drops the comment lines of a YAML file.
func withoutComments(text string) string {
	return regexp.MustCompile(`(?m)^ *#.*\n`).ReplaceAllString(text, "")
}

// guideRun runs the blocks of the guide and remembers which ones ran.
type guideRun struct {
	*install
	blocks []string
	ran    map[int]bool
}

// find returns the one block that holds the text.
func (g *guideRun) find(t *testing.T, mark string) string {
	t.Helper()
	at := -1
	for i, b := range g.blocks {
		if strings.Contains(b, mark) {
			if at >= 0 {
				t.Fatalf("two blocks of the guide hold %q", mark)
			}
			at = i
		}
	}
	if at < 0 {
		t.Fatalf("no block of the guide holds %q", mark)
	}
	g.ran[at] = true
	return g.blocks[at]
}

// bash runs a script as the user, and expects it to pass.
func (g *guideRun) bash(t *testing.T, script string) string {
	t.Helper()
	cmd := g.command(nil, "")
	cmd.Path, cmd.Args = "/bin/bash", []string{"bash", "-eo", "pipefail", "-c", script}
	var stdout, all lockedBuffer
	cmd.Stdout, cmd.Stderr = &stdout, &all
	cmd.WaitDelay = 10 * time.Second
	err := cmd.Run()
	t.Logf("$ %s\n%s%s", script, stdout.String(), all.String())
	if err != nil {
		t.Fatalf("the block failed: %v", err)
	}
	return stdout.String()
}

// decoded checks what the decoding block printed: nothing from its first
// command, and for each port the length that its sessions have, in requests and
// in replies.
func decoded(t *testing.T, output string, sizes []string) {
	t.Helper()
	// Lines of uniq -c: how often, the server port, the lengths of a frame.
	line := regexp.MustCompile(`^ *(\d+) (\d+)\t(?:4,)?(\d+)$`)
	seen := map[string][]string{} // port and size: how often in each direction
	for l := range strings.Lines(output) {
		m := line.FindStringSubmatch(strings.TrimRight(l, "\n"))
		if m == nil {
			t.Errorf("the decoder printed %q", l)
			continue
		}
		if m[3] == "4" { // the 4 of ECHO, in a frame that ends before the body does
			continue
		}
		key := m[2] + " " + m[3]
		seen[key] = append(seen[key], m[1])
	}
	for i, size := range sizes {
		key := strconv.Itoa(9001+i) + " " + size
		if n := seen[key]; len(n) != 2 || n[0] != n[1] {
			t.Errorf("port and size %s: %v requests and replies, want the same number of both", key, n)
		}
		delete(seen, key)
	}
	if len(seen) > 0 {
		t.Errorf("the decoder shows lengths that no test set: %v", seen)
	}
}

func TestModuleGuideCommands(t *testing.T) {
	in := newInstall(t, withModuleTest(t))
	page := readText(t, guidePath)
	g := &guideRun{install: in, blocks: blocks(page, "bash"), ran: map[int]bool{}}
	// The guide runs in the directory of the download, which the user owns.
	if err := os.Symlink(filepath.Join(in.bundle, "fps"), filepath.Join(in.work, "fps")); err != nil {
		t.Fatal(err)
	}
	in.up(t).expect(t, "up", 0) // on free ports, so that `./fps up` finds it running

	if out := g.bash(t, "./fps module guide"); out != page {
		t.Error("fps module guide does not print modules/AGENTS.md")
	}
	if out := g.bash(t, g.find(t, "./fps up\n")); !regexp.MustCompile(`Verdict: +passed`).MatchString(out) {
		t.Error("the loop of the guide does not end with a passed run")
	}

	// The scenario of the guide is that of the new module without its comments.
	scenario := withoutComments(in.read(t, guideModule+"/scenarios/length_prefix.yaml"))
	if !slices.Contains(blocks(page, "yaml"), scenario) {
		t.Errorf("the guide does not hold the scenario of the template without its comments:\n%s", scenario)
	}

	manifest := guideModule + "/manifest.yaml"
	in.edit(t, manifest, "length_prefix: 156", "length_prefix: 1")
	g.bash(t, g.find(t, "--write-expected-bytes"))
	if !strings.Contains(in.read(t, manifest), "\n  length_prefix: 156\n") {
		t.Error("the test did not write the measured bytes")
	}
	in.edit(t, manifest, "summary: ", "summary: Changed. ")
	if out := g.bash(t, g.find(t, "install ./acme_kv --bump")); !strings.Contains(out, "0.1.0 to 0.1.1") {
		t.Error("--bump did not raise the version")
	}
	g.bash(t, g.find(t, "--transcript bytes"))
	if got := in.read(t, "bytes/length_prefix.echo.client-to-server.bin"); len(got) != 85 || !strings.HasPrefix(got, "*2\r\n$4\r\nECHO\r\n$64\r\n") {
		t.Errorf("the transcript holds %q", got)
	}

	// The commands in the text.
	inline := map[string]bool{
		"./fps module guide": true, "./fps token": true, "./fps --version": false, "./fps module pack ./acme_kv": false,
	}
	for _, m := range regexp.MustCompile("`(\\./fps [^`\n]+)`").FindAllStringSubmatch(page, -1) {
		done, known := inline[m[1]]
		if !known {
			t.Errorf("the guide names the command %q, which this test does not run", m[1])
		}
		if !done {
			g.bash(t, m[1])
			inline[m[1]] = true
		}
	}

	sizesBlock := g.find(t, "> sizes.yaml")
	g.bash(t, sizesBlock)
	list := regexp.MustCompile(`for size in ([\d ]+);`).FindStringSubmatch(sizesBlock)
	if list == nil {
		t.Fatal("no list of sizes in the guide")
	}
	sizes := strings.Fields(list[1])
	if sizes[0] != "1" || sizes[len(sizes)-1] != "1048576" {
		t.Errorf("the sizes %v do not go from 1 byte to 1 MiB", sizes)
	}
	look, capture, agentCapture, decode := g.find(t, "tshark -G"), g.find(t, "sudo "), g.find(t, "run=$("), g.find(t, "tshark -r")
	for i, b := range g.blocks {
		if !g.ran[i] {
			t.Errorf("this test does not know the block:\n%s", b)
		}
	}

	// A capture of the agent needs no root and no tshark.
	small := slices.Concat(sizes[:len(sizes)-1], []string{"500000"})
	if !strings.Contains(page, "end the sizes at 500000") {
		t.Error("the guide names another largest size for the capture of the agent")
	}
	g.bash(t, strings.Replace(sizesBlock, " 1048576;", " 500000;", 1))
	g.bash(t, strings.Replace(agentCapture, ":8443/", fmt.Sprintf(":%d/", in.port), 1))
	if in.read(t, "run.pcap") == "" {
		t.Error("the capture of the agent is empty")
	}

	lacks := func(why string) {
		t.Helper()
		if os.Getenv("FPS_REQUIRE_DECODER") == "1" {
			t.Fatal(why + ", and FPS_REQUIRE_DECODER=1")
		}
		t.Skip(why + ", so the other blocks of the guide did not run")
	}
	if _, err := exec.LookPath("tshark"); err != nil {
		lacks("tshark is not installed")
	}
	if out := g.bash(t, look); !strings.Contains(out, "\tresp\t") || !strings.Contains(out, "\tresp.bulk_string.length\t") {
		t.Error("the commands do not show the decoder and its length field")
	}
	decoded(t, g.bash(t, decode), small)

	// The first line of the capture runs as root, the others as the user.
	first, rest, _ := strings.Cut(capture, "\n")
	dump, ok := strings.CutSuffix(first, " &")
	if !ok {
		t.Fatalf("the first line of the capture does not run beside the others: %s", first)
	}
	if os.Geteuid() == 0 {
		dump = strings.TrimPrefix(dump, "sudo ")
	} else {
		if err := exec.Command("sudo", "-n", "true").Run(); err != nil {
			lacks("tcpdump needs root, and sudo asks for a password")
		}
		dump = strings.Replace(dump, "sudo ", "sudo -n ", 1)
	}
	if err := os.Remove(filepath.Join(in.work, "run.pcap")); err != nil {
		t.Fatal(err)
	}
	g.bash(t, sizesBlock)
	root := exec.Command("/bin/bash", "-c", dump)
	root.Dir = in.work
	var said lockedBuffer
	root.Stdout, root.Stderr = &said, &said
	if err := root.Start(); err != nil {
		t.Fatal(err)
	}
	g.bash(t, rest)
	err := root.Wait() // timeout ends it, with exit code 124
	t.Logf("$ %s\n%s%v", dump, said.String(), err)
	if !strings.Contains(said.String(), " 0 packets dropped by kernel") && !strings.Contains(said.String(), "\n0 packets dropped by kernel") {
		t.Error("tcpdump lost packets")
	}
	decoded(t, g.bash(t, decode), sizes)
}

// lengthScenarios use each function of the table of section 3 of the guide. A
// side reads by the length that came, so a function that gives a wrong number
// fails the test.
const lengthScenarios = `scenario: counted
description: Lengths that count more than the body, as text and as 4 bytes.
vars:
  server_port: 9000
  body_size: 64
flows:
  - id: counted
    module: acme_kv
    client:
      - connect: { port: "{{ vars.server_port }}" }
      - set: { message: "head{{ rand_int(1, 999999) }} {{ fill(vars.body_size) }}" }
      - send: "{{ ftp.length(vars.message) }}:{{ vars.message }}"
      - expect: { bytes: 4 }
      - set: { all: "{{ smb2.message_length(last) }}" }
      - set: { rest: "{{ smb2.add(vars.all, -4) }}" }
      - expect: { bytes: "{{ vars.rest }}" }
      - close: fin
    server:
      - accept: { port: "{{ vars.server_port }}" }
      - expect: { pattern: ":" }
      - set: { size: "{{ ftp.number(last) }}" }
      - expect: { bytes: "{{ vars.size }}" }
      - set: { total: "{{ smb2.add(vars.body_size, 5) }}" }
      - send: "{{ int_bytes(vars.total, 4) }}{{ hex('01') }}{{ fill(vars.body_size) }}"
      - close: fin
  - id: two_bytes
    module: acme_kv
    after: counted
    client:
      - connect: { port: "{{ vars.server_port }}" }
      - send: "{{ int_bytes(300, 2) }}{{ fill(300) }}"
      - close: fin
    server:
      - accept: { port: "{{ vars.server_port }}" }
      - expect: { bytes: 2 }
      - set: { short: "{{ dns.tcp_length(last) }}" }
      - expect: { bytes: "{{ vars.short }}" }
      - close: fin
  - id: nested
    module: acme_kv
    after: two_bytes
    client:
      - connect: { port: "{{ vars.server_port }}" }
      - expect: { bytes: 4 }
      - set: { outer: "{{ smb2.message_length(last) }}" }
      - set: { message_size: "{{ smb2.add(vars.outer, -4) }}" }
      - expect: { bytes: 4 }
      - set: { field_size: "{{ smb2.message_length(last) }}" }
      - expect: { bytes: "{{ vars.field_size }}" }
      # the block of the guide
      - close: fin
    server:
      - accept: { port: "{{ vars.server_port }}" }
      - set: { outer: "{{ smb2.add(vars.body_size, 4) }}" }
      - send: "{{ int_bytes(vars.outer, 4) }}{{ int_bytes(vars.body_size, 4) }}{{ fill(vars.body_size) }}"
      - close: fin
`

func TestModuleGuideLengths(t *testing.T) {
	in := newInstall(t, withModuleTest(t))
	page := readText(t, guidePath)
	for _, call := range regexp.MustCompile(`(?m)^\| .* \| .*$`).FindAllString(page, -1) {
		for _, name := range regexp.MustCompile("`([a-z0-9_]+\\.)?([a-z_]+)\\(").FindAllStringSubmatch(call, -1) {
			if !strings.Contains(lengthScenarios, name[1]+name[2]+"(") {
				t.Errorf("the guide names %s%s, which this test does not call", name[1], name[2])
			}
		}
	}
	modules := filepath.Join(in.work, "modules")
	for _, m := range []string{"dns", "ftp", "smb2"} {
		if err := os.MkdirAll(filepath.Join(modules, m), 0o755); err != nil {
			t.Fatal(err)
		}
		text := readText(t, filepath.Join("../../modules", m, "manifest.yaml"))
		if err := os.WriteFile(filepath.Join(modules, m, "manifest.yaml"), []byte(text), 0o644); err != nil {
			t.Fatal(err)
		}
	}
	in.fps(t, "module", "new", guideModule).expect(t, "new", 0)
	requires, nested := "", ""
	for _, b := range blocks(page, "yaml") {
		if strings.HasPrefix(b, "requires:\n") {
			requires = b
		}
		if strings.HasPrefix(b, "- set: { used:") {
			nested = regexp.MustCompile("(?m)^-").ReplaceAllString(b, "      -")
		}
	}
	if requires == "" || nested == "" {
		t.Fatal("the guide has no block with requires, or none for a length inside a message")
	}
	scenarios := strings.Replace(lengthScenarios, "      # the block of the guide\n", nested, 1)
	manifest := guideModule + "/manifest.yaml"
	in.edit(t, manifest, "\nparameters:\n", "\n"+requires+"  - { module: dns, version: \">=0.1\" }\nparameters:\n")
	in.edit(t, manifest, "  - scenarios/length_prefix.yaml\n", "  - scenarios/length_prefix.yaml\n  - scenarios/counted.yaml\n")
	in.edit(t, manifest, "  length_prefix: 156\n", "  length_prefix: 156\n  counted: 1\n")
	if err := os.WriteFile(filepath.Join(in.work, guideModule, "scenarios", "counted.yaml"), []byte(scenarios), 0o644); err != nil {
		t.Fatal(err)
	}
	o := in.fps(t, "module", "check", "./"+guideModule, "--modules", modules).expect(t, "check", 0)
	contains(t, o, "0 errors, 0 warnings")
	o = in.fps(t, "module", "test", "./"+guideModule, "--modules", modules, "--scenario", "counted").expect(t, "test", 0)
	contains(t, o, "ok: scenario counted")
	if strings.Contains(o.stdout, "unread-bytes") || strings.Contains(o.stdout, "parameter-bound") {
		t.Error("a length of the table is not right for every size")
	}

	// The block of the guide finds a wrong outer length, which no other tool does.
	counted := guideModule + "/scenarios/counted.yaml"
	for _, wrong := range []string{"3", "5"} {
		in.edit(t, counted, "smb2.add(vars.body_size, 4)", "smb2.add(vars.body_size, "+wrong+")")
		o = in.fps(t, "module", "test", "./"+guideModule, "--modules", modules, "--scenario", "counted").expect(t, "test with a wrong outer length", 1)
		contains(t, o, "flow 'nested'")
		if err := os.WriteFile(filepath.Join(in.work, counted), []byte(scenarios), 0o644); err != nil {
			t.Fatal(err)
		}
	}
}

// anchors returns the anchors of a page, as GitHub makes them.
func anchors(page string) map[string]bool {
	out := map[string]bool{}
	page = regexp.MustCompile("(?ms)^```.*?^```$").ReplaceAllString(page, "")
	for _, m := range regexp.MustCompile(`(?m)^#+ (.+)$`).FindAllStringSubmatch(page, -1) {
		a := regexp.MustCompile(`[^\p{L}\p{N}_ -]`).ReplaceAllString(strings.ToLower(m[1]), "")
		out[strings.ReplaceAll(a, " ", "-")] = true
	}
	return out
}

// The reference leads from each rule of the check to a section that exists.
func TestModuleReferenceRules(t *testing.T) {
	agent := withModuleTest(t)
	data, err := exec.Command(agent, "module", "check", "--rules", "--json").Output()
	if err != nil {
		t.Fatal(err)
	}
	var rules []struct{ ID, Level string }
	if err := json.Unmarshal(data, &rules); err != nil || len(rules) == 0 {
		t.Fatalf("%v: %s", err, data)
	}
	want := map[string]string{}
	for _, r := range rules {
		want[r.ID] = r.Level
	}
	page := readText(t, referencePath)
	// The table after this one has the findings of `module test`, in the same form.
	table, _, ok := strings.Cut(page, "\n`fps module test` names what it finds")
	if !ok {
		t.Fatal("the end of the table of rules is not where it was")
	}
	got := map[string]string{}
	for _, m := range regexp.MustCompile("(?m)^\\| `([a-z-]+)` \\| (error|warning) \\| (.+) \\|$").FindAllStringSubmatch(table, -1) {
		got[m[1]] = m[2]
		if !strings.Contains(m[3], "](#") {
			t.Errorf("the rule %s names no section", m[1])
		}
	}
	for id, level := range want {
		if got[id] != level {
			t.Errorf("rule %s is %q in the table of %s, and the check says %q", id, got[id], referencePath, level)
		}
	}
	for id := range got {
		if want[id] == "" {
			t.Errorf("the table of %s holds %s, which is no rule of the check", referencePath, id)
		}
	}
}

// The links to sections of the reference, in it and in other pages, resolve.
func TestModuleReferenceAnchors(t *testing.T) {
	page := readText(t, referencePath)
	have := anchors(page)
	links := regexp.MustCompile(`\]\(#([^)]+)\)`).FindAllStringSubmatch(page, -1)
	files, err := filepath.Glob("../../docs/wiki/*.md")
	if err != nil {
		t.Fatal(err)
	}
	for _, f := range append(files, guidePath, "../../README.md", "../../AGENTS.md", "../../modules/_template/README.md") {
		links = append(links, regexp.MustCompile(`Module-Development(?:\.md)?#([^)\s]+)\)`).FindAllStringSubmatch(readText(t, f), -1)...)
	}
	if len(links) < 20 {
		t.Errorf("only %d links found", len(links))
	}
	for _, l := range links {
		if !have[l[1]] {
			t.Errorf("no section has the anchor of %s", l[0])
		}
	}
}
