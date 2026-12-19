set -x
cd ~/w-close
A=$HOME/tgt-close/release/fps-agent; T=engine/fps-datapath/results/trn41; O=$HOME/qa-diag; mkdir -p $O
sha256sum $A > $O/agent.sha256
bash $T/steal.sh $O/steal.tsv 86400 > /dev/null 2>&1 &
S=$!
run() { timeout 900 bench/qa06/run.sh $O/$1 --agent $A --backends af_xdp --benchmarks none $2 > $O/$1.out 2>&1; echo "$1 exit=$?" >> $O/exits.txt; }
run warm "--sustain 60 --sustain-level 90000"
arm() { case $1 in A) echo "--overload-level 140000";; F) echo "--overload-level 140000 --agent-flag tcp-rto-ms=1000";; L) echo "--overload-level 130000";; esac; }
r=1; for ord in "A F L" "F L A" "L A F"; do for a in $ord; do run r$r-$a "$(arm $a)"; done; r=$((r+1)); done
kill $S
echo ALLDONE > ~/closeD-done
