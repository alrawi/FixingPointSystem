set -x
# QA-14 session (rule in plan/work-packages.yaml). Agent = main cf536857 (~/tgt-q14), bench/qa06 = wp/QA-14 head (~/w-qa14).
O=$HOME/qa14; mkdir -p $O
for i in enp8s0np0 enp9s0np1; do sudo -n ip link set $i up; sudo -n ip link set $i promisc off; sudo -n ethtool -L $i combined 16; done
{ ip -br link | sed -E 's/([0-9a-f]{2}:){5}[0-9a-f]{2}/<removed>/g'; nproc; free -g; uname -r; } > $O/setup.txt 2>&1
cd ~/w-qa14; git rev-parse HEAD > $O/bench-commit.txt; git -C ~/w-q14main rev-parse HEAD > $O/agent-commit.txt
A=$HOME/tgt-q14/release/fps-agent; sha256sum $A > $O/binaries.sha256; cp ~/qa14.sh $O/
IF="--client-if enp8s0np0 --server-if enp9s0np1"
bash engine/fps-datapath/results/trn41/steal.sh $O/steal.tsv 86400 > /dev/null 2>&1 & ST=$!
cc() { # name backend level extra
  timeout 1200 bench/qa06/run.sh $O/$1 --agent $A --backends $2 --max-extensions 0 --repeat 1 $IF --benchmarks concurrency --levels concurrency=$3 $4 > $O/$1.out 2>&1; echo "$1 exit=$?" >> $O/exits.txt; }
cc discard-484000-X af_xdp 484000
for r in 1 2 3; do for l in 484000 1000000 2000000; do cc x-r$r-$l-X af_xdp $l; done; done
cc xr-fixed-2000000-X af_xdp 2000000 "--concurrency-open-rate 0"
cc xr-2200000-X af_xdp 2200000
for r in 1 2 3; do for l in 1000000 2000000; do cc k-r$r-$l-K kernel $l; done; done
cc kr-fixed-2000000-K kernel 2000000 "--concurrency-open-rate 0"
cc kr-2200000-K kernel 2200000
kill $ST
echo ALLDONE > ~/qa14-done
