set -x
# TRN-42 session (plan entry merged in #830, rule in the plan before the session). Runs after E810 session A.
# Virtio ports eth1/eth2, 8 vCPU, AF_XDP forced, 8 workers; E810 ports down and not promiscuous.
while [ ! -f ~/e810a-done ]; do sleep 60; done
while :; do h=$(date -u +%H%M); { [ "$h" -ge 0050 ] && [ "$h" -lt 0330 ]; } || break; sleep 60; done
grep -q exit=0 ~/42a-build.log && grep -q exit=0 ~/42b-build.log || { echo BUILDFAIL > ~/trn42-done; exit 1; }
O=$HOME/trn42; mkdir -p $O
for i in enp8s0np0 enp9s0np1; do sudo -n ip link set $i promisc off; sudo -n ip link set $i down; done
{ ip -br link; cat /sys/class/net/enp8s0np0/flags /sys/class/net/enp9s0np1/flags; nproc; df -h ~; } > $O/setup.txt 2>&1
cd ~/w-42a
A=$HOME/tgt-42a/release/fps-agent; B=$HOME/tgt-42b/release/fps-agent
sha256sum $A $B > $O/binaries.sha256
bash engine/fps-datapath/results/trn41/steal.sh $O/steal.tsv 86400 > /dev/null 2>&1 & S=$!
run() { timeout 2400 bench/qa06/run.sh $O/$1 --agent $2 --backends af_xdp --max-extensions 0 --benchmarks session_rate --repeat 1 $3 > $O/$1.out 2>&1; echo "$1 exit=$?" >> $O/exits.txt; }
lv() { run $1-$3-$2 $4 "--levels session_rate=$3 --steady $5"; }
bin() { case $1 in A) echo $A;; B) echo $B;; esac; }
run discard-90k $A "--levels session_rate=90000 --steady 60"
for r in 1 2 3; do
  case $r in 1) ord="A B";; 2) ord="B A";; 3) ord="A B";; esac
  for spec in 5000:60 15000:60 30000:60 45000:60 60000:60 90000:120 100000:60; do
    l=${spec%%:*}; s=${spec##*:}
    for a in $ord; do lv r$r $a $l $(bin $a) $s; done
  done
done
# Ladder for B regardless; A runs a rung three times when B misses it.
for l in 105000 115000 130000 140000; do
  miss=0
  for k in 1 2 3; do lv lad$k B $l $B 60; grep -q "passed False" $O/lad$k-$l-B.out && miss=1; grep -q "lad$k-$l-B exit=0" $O/exits.txt || miss=1; done
  [ $miss = 1 ] && for k in 1 2 3; do lv lad$k A $l $A 60; done
done
# Throughput row twice for B, alternating with A.
for p in 1 2; do for a in A B; do timeout 2400 bench/qa06/run.sh $O/tp$p-$a --agent $(bin $a) --backends af_xdp --max-extensions 0 --benchmarks throughput --repeat 1 > $O/tp$p-$a.out 2>&1; echo "tp$p-$a exit=$?" >> $O/exits.txt; done; done
kill $S
for i in enp8s0np0 enp9s0np1; do sudo -n ip link set $i up; done
echo ALLDONE > ~/trn42-done
