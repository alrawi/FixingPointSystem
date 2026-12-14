set -x
# TRN-41 round 4 step 4 session. Starts only when ~/s4-go exists (raw files of 2026-12-13 committed) and the UTC time is 03:30-04:00, or later if ~/s4-go-any exists.
while :; do
  h=$(date -u +%H%M)
  if [ -f ~/s4-go ] && { [ "$h" -ge 0330 ] && [ "$h" -lt 0400 ] || [ -f ~/s4-go-any ]; } && ! { [ "$h" -ge 0050 ] && [ "$h" -lt 0330 ]; }; then break; fi
  sleep 30
done
grep -q exit=0 ~/s4-build.log || { echo BUILDFAIL > ~/s4-done; exit 1; }
df -h ~ > ~/s4-df.txt
cd ~/w-s4
O=$HOME/trn41-s4; mkdir -p $O
bash engine/fps-datapath/results/trn41/steal.sh $O/steal.tsv 86400 > /dev/null 2>&1 &
S=$!
A=$HOME/tgt-st3-a/release/fps-agent; B=$HOME/tgt-s4/release/fps-agent; R=$HOME/tgt-d09/release/fps-agent
run() { timeout 2400 bench/qa06/run.sh $O/$1 --agent $2 --backends af_xdp --max-extensions 0 --benchmarks session_rate --repeat 1 $3 > $O/$1.out 2>&1; echo "$1 exit=$?" >> $O/exits.txt; }
lv() { run $1-$3-$2 $4 "--levels session_rate=$3 --steady $5 $6"; }
arm() { case $1 in A) echo "$A|";; B) echo "$B|";; B10) echo "$B|--agent-flag lane-idle-sleep-us=10";; B3) echo "$B|--agent-flag lane-idle-sleep-us=3";; R) echo "$R|";; esac; }
run discard-90k $A "--levels session_rate=90000 --steady 60"
for r in 1 2 3; do
  case $r in 1) ord="A B B10 B3";; 2) ord="B B10 B3 A";; 3) ord="B10 B3 A B";; esac
  for spec in 5000:60 45000:60 90000:120 100000:60; do
    l=${spec%%:*}; s=${spec##*:}
    o="$ord"; [ $l = 5000 ] && o="$ord R"
    for a in $o; do x=$(arm $a); lv r$r $a $l "${x%%|*}" $s "${x#*|}"; done
  done
done
kill $S
echo ALLDONE > ~/s4-done
