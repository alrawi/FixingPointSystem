set -x
# TRN-47 session (method in plan/work-packages.yaml). 16 vCPU, E810, forced AF_XDP, 16 workers.
# M = 2f4f6ea1, F = 9de2203b (rebuild), R = 2b411f30; M1 and R1 = M and R with --agent-flag lane-timer-slack-ns=1.
O=$HOME/trn47; mkdir -p $O
for i in enp8s0np0 enp9s0np1; do sudo -n ip link set $i up; sudo -n ip link set $i promisc off; sudo -n ethtool -L $i combined 16; done
{ ip -br link | sed -E 's/([0-9a-f]{2}:){5}[0-9a-f]{2}/<removed>/g'; nproc; free -g; uname -r; grep CONFIG_HZ= /boot/config-$(uname -r); sudo -n cat /sys/kernel/debug/sched/preempt; sudo -n bpftrace --version; } > $O/setup.txt 2>&1
cd ~/w-46r
M=$HOME/tgt-46m/release/fps-agent; F=$HOME/tgt-47f/release/fps-agent; R=$HOME/tgt-46r/release/fps-agent
sha256sum $M $F $R > $O/binaries.sha256
cp ~/wake.bt ~/wakesum.py ~/trn47.sh $O/
IF="--client-if enp8s0np0 --server-if enp9s0np1"
bash engine/fps-datapath/results/trn41/steal.sh $O/steal.tsv 86400 > /dev/null 2>&1 & ST=$!
bin() { case $1 in M|M1) echo $M;; F) echo $F;; R|R1) echo $R;; esac; }
lf() { case $1 in M1|R1) echo "--agent-flag lane-timer-slack-ns=1";; esac; }
sr() { timeout 1200 bench/qa06/run.sh $O/$1 --agent $(bin $2) --backends af_xdp --max-extensions 0 --repeat 1 $IF $(lf $2) --benchmarks session_rate --levels session_rate=$3 --steady $4 > $O/$1.out 2>&1; echo "$1 exit=$?" >> $O/exits.txt; }
sr discard-93200-M M 93200 60
# part 1
for r in 1 2 3; do case $r in 1) ord="M F R M1 R1";; 2) ord="R1 M1 R F M";; 3) ord="F R1 M R M1";; esac
  for l in 93200 139800; do for a in $ord; do sr p1-r$r-$l-$a $a $l 60; done; done; done
# part 2
for r in 1 2 3; do case $r in 1) ord="M R M1 R1";; 2) ord="R1 M1 R M";; 3) ord="R M R1 M1";; esac
  for a in $ord; do sr p2-r$r-5000-$a $a 5000 120; done; done
# part 3: the tracer attaches when the agent runs, 14 s after its start, for 45 s
for r in 1 2 3; do for a in R R1; do n=p3-r$r-5000-$a
  sr $n $a 5000 60 & W=$!
  P=""; while [ -z "$P" ]; do sleep 0.2; P=$(pgrep -f "^$R run" | head -1); done
  sleep 14; sudo -n env BPFTRACE_MAX_MAP_KEYS=65536 timeout 90 bpftrace --no-warnings -f json $O/wake.bt $P 45 > $O/$n.trace.json 2> $O/$n.trace.err; echo "trace exit=$?" >> $O/$n.trace.err
  wait $W; done; done
kill $ST
echo ALLDONE > ~/trn47-done
