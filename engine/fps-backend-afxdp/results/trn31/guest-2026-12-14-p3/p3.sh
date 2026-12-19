#!/usr/bin/env bash
# TRN-31 P3 (vetting of 2026-12-14): the real controller and an unforced fps-agent (root, no --backend)
# on fps-qa06 run enterprise_mix_10g.yaml (phases shortened, objective lowered only).
set -uo pipefail
W=$HOME/p3; R=$HOME/w-trn31; A=$HOME/tgt-trn31/release/fps-agent; C=$W/fps-controller
O=$W/out; rm -rf $O $W/data $W/modules $W/agent-pki; mkdir -p $O
admin=p3-admin-0123456789; runner=p3-run-0123456789
sha256sum $A $C > $O/binaries.sha256
ip -br link > $O/links.txt
cat > $W/controller.yaml <<YML
listen: 127.0.0.1:18080
grpc_listen: 127.0.0.1:18443
enroll_listen: 127.0.0.1:18444
log_level: debug
data_dir: $W/data
tokens:
  - { name: admin, scope: admin, token: $admin }
  - { name: ci, scope: run, token: $runner }
YML
$C -config $W/controller.yaml 2> $O/controller.log & CP=$!
for i in $(seq 100); do [ -s $W/data/pki/ca.crt ] && curl -s -o /dev/null http://127.0.0.1:18080/ && break; sleep 0.2; done
call() { local m=$1 p=$2 t=$3; shift 3; curl -sS --fail-with-body -X "$m" -H "Authorization: Bearer $t" "$@" "http://127.0.0.1:18080$p"; }
(umask 077; $C token -agent-id agent-a -ttl 10m -config $W/controller.yaml > $W/token)
mkdir -p $W/modules
for m in http1 dns; do cp -r $R/modules/$m $W/modules/$m; rm -rf $W/modules/$m/native $W/modules/$m/tests; done
sudo -n $A capabilities > $O/agent-capabilities.txt 2>&1
sudo -n $A connect --controller https://127.0.0.1:18443 --agent-id agent-a --modules $W/modules \
  --cert-dir $W/agent-pki --tls-ca $W/data/pki/ca.crt --enroll-address 127.0.0.1:18444 \
  --enroll-token-file $W/token 2> $O/agent.log & AP=$!
st=""; for i in $(seq 150); do st=$(call GET /v1/agents $runner 2>/dev/null | python3 -c 'import json,sys; a=json.load(sys.stdin); a=a.get("agents",a) if isinstance(a,dict) else a; print(a[0]["state"] if a else "")' 2>/dev/null); [ "$st" = online ] && break; sleep 0.2; done
echo "agent state $st" > $O/steps.txt
call GET /v1/agents $runner > $O/agents.json
for m in http1 dns; do (cd $W/modules/$m && tar -czf $W/$m.tar.gz -- *); call POST /v1/modules $admin -H 'Content-Type: application/gzip' --data-binary @$W/$m.tar.gz > /dev/null && echo "installed $m" >> $O/steps.txt; done
python3 - $R/contracts/examples/tests/enterprise_mix_10g.yaml $O/test.yaml <<'PY'
import sys,yaml
t=yaml.safe_load(open(sys.argv[1]))
names={"http1/web_browse":"http1/keepalive_browse","http1/web_get":"http1/single_fetch","dns/lookup":"dns/lookup_a"}
for m in t["profile"]["mix"]: m["scenario"]=names[m["scenario"]]
t["profile"]["mix"][1]["params"].pop("requests")
for p in t["network"]["host_pools"]: p.pop("gateway")
t["load"]["objective"]["value"]=100000000
t["load"]["phases"]=[{"name":"ramp_up","duration_s":10,"shape":"linear"},{"name":"steady","duration_s":60,"shape":"hold"},{"name":"ramp_down","duration_s":10,"shape":"linear"}]
t["timeline"]["warmup_s"]=10
yaml.safe_dump(t,open(sys.argv[2],"w"),sort_keys=False)
PY
cfg=$(call POST /v1/configs $runner -H 'Content-Type: application/yaml' --data-binary @$O/test.yaml | python3 -c 'import json,sys;print(json.load(sys.stdin)["id"])')
call POST "/v1/configs/$cfg:validate" $runner > $O/validate.json
run=$(call POST /v1/runs $runner -H 'Content-Type: application/json' -d "{\"config_id\":\"$cfg\",\"agents\":[\"agent-a\"]}" | python3 -c 'import json,sys;print(json.load(sys.stdin)["id"])')
echo "run $run" >> $O/steps.txt
for i in $(seq 400); do s=$(call GET /v1/runs/$run $runner | python3 -c 'import json,sys;print(json.load(sys.stdin)["state"])'); case $s in completed|failed|aborted|stopped|error) break;; esac; sleep 1; done
echo "run state $s after ${i}s" >> $O/steps.txt
call GET /v1/runs/$run $runner > $O/run.json
call GET "/v1/runs/$run/metrics?view=application" $runner > $O/metrics.json 2>/dev/null
call GET /v1/agents $runner > $O/agents-after.json
sudo -n kill $AP 2>/dev/null; kill $CP 2>/dev/null; sleep 2
sudo -n chown -R $(id -u):$(id -g) $O $W/agent-pki 2>/dev/null
grep -E "selected the transport backend|bound the AF_XDP queues|fell back|refuse" $O/agent.log | head -20 >> $O/steps.txt
echo DONE >> $O/steps.txt
