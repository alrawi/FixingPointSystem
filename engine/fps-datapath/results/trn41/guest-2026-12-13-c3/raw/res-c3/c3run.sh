set -x
. $HOME/.cargo/env
while [ ! -f ~/c3-built ]; do sleep 30; done
grep -q exit=0 ~/c3-build-c.log && grep -q exit=0 ~/c3-build-h.log || { echo BUILDFAIL > ~/c3-done; exit 1; }
now=$(date -u +%s); start=$(date -u -d "today 03:35" +%s); [ $now -lt $start ] && sleep $((start-now))
cd ~/fps
mkdir -p ~/res-c3
C="--backends af_xdp --max-extensions 0"
S="$C --benchmarks session_rate"
P=$HOME/tgt-trn41-p/release/fps-agent; X=$HOME/tgt-trn41-c/release/fps-agent; H=$HOME/tgt-trn41-h/release/fps-agent
for i in 1 2 3; do
  timeout 450 bench/qa06/run.sh /tmp/c3-p-$i $S --agent $P --levels session_rate=90000 --steady 120 --repeat 1 > ~/c3-p-$i.log 2>&1; cp -r /tmp/c3-p-$i ~/res-c3/
  timeout 450 bench/qa06/run.sh /tmp/c3-c-$i $S --agent $X --levels session_rate=90000 --steady 120 --repeat 1 > ~/c3-c-$i.log 2>&1; cp -r /tmp/c3-c-$i ~/res-c3/
done
timeout 450 bench/qa06/run.sh /tmp/c3-h $S --agent $H --levels session_rate=90000 --steady 120 --repeat 1 > ~/c3-h.log 2>&1; cp -r /tmp/c3-h ~/res-c3/
timeout 900 bench/qa06/run.sh /tmp/c3-c-100k $S --agent $X --levels session_rate=100000 --steady 60 --repeat 3 > ~/c3-c-100k.log 2>&1; cp -r /tmp/c3-c-100k ~/res-c3/
for i in 1 2; do
  timeout 1800 bench/qa06/run.sh /tmp/c3-tp-p-$i $C --benchmarks throughput --agent $P > ~/c3-tp-p-$i.log 2>&1; cp -r /tmp/c3-tp-p-$i ~/res-c3/
  timeout 1800 bench/qa06/run.sh /tmp/c3-tp-c-$i $C --benchmarks throughput --agent $X > ~/c3-tp-c-$i.log 2>&1; cp -r /tmp/c3-tp-c-$i ~/res-c3/
done
echo ALLDONE > ~/c3-done
