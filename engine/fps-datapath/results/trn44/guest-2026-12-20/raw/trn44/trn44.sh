set -x
# TRN-44 session: 16 vCPU, E810 ports, forced AF_XDP, 16 workers. M = parent of the merge, P/S = merge commit binary.
O=$HOME/trn44; mkdir -p $O
for i in enp8s0np0 enp9s0np1; do sudo -n ip link set $i up; sudo -n ip link set $i promisc off; sudo -n ethtool -L $i combined 16; done
{ ip -br link; cat /sys/class/net/enp8s0np0/flags /sys/class/net/enp9s0np1/flags; nproc; free -g; } > $O/setup.txt 2>&1
cd ~/w-44p
M=$HOME/tgt-44m/release/fps-agent; P=$HOME/tgt-44p/release/fps-agent
sha256sum $M $P > $O/binaries.sha256
IF="--client-if enp8s0np0 --server-if enp9s0np1"
bash engine/fps-datapath/results/trn41/steal.sh $O/steal.tsv 86400 > /dev/null 2>&1 & ST=$!
run() { timeout 1200 bench/qa06/run.sh $O/$1 --agent $2 --backends af_xdp --max-extensions 0 --benchmarks session_rate --repeat 1 --levels session_rate=$3 --steady 60 $IF $4 > $O/$1.out 2>&1; echo "$1 exit=$?" >> $O/exits.txt; }
run discard-93200-P $P 93200 ""
for r in 1 2 3; do
  case $r in 1) ord="P S";; 2) ord="S P M";; 3) ord="P S";; esac
  for l in 5000 18600 46600 62100 93200 139800; do
    for a in $ord; do
      case $a in M) run r$r-$l-M $M $l "";; P) run r$r-$l-P $P $l "";; S) run r$r-$l-S $P $l "--agent-flag lane-timer-slack-ns=1";; esac
    done
  done
done
kill $ST
echo ALLDONE > ~/trn44-done
