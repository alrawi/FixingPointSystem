# The round 4, change 2 A/B as it ran on fps-qa06 on 2026-12-12 (started about 22:57 UTC).
# b = parent 13a872c9, c = change 2 alone (df5229d4), head = 53b53d87 (change 2, counters, agent send fields).
# Build targets live on the guest's disk (~/tgt-*); /tmp on the guest is a RAM tmpfs.
set -x
cd ~/fps
sleep 60
sudo -n rm -rf /tmp/trn41-ab2-* /tmp/trn41-r4-*
C="--backends af_xdp --benchmarks session_rate --max-extensions 0"
for i in 1 2 3; do
  timeout 450 bench/qa06/run.sh /tmp/trn41-ab2-b-$i $C --agent $HOME/tgt-r4b/release/fps-agent --levels session_rate=90000 --steady 120 --repeat 1 > ~/r4-ab-b-$i.log 2>&1; echo exit=$? >> ~/r4-ab-b-$i.log
  timeout 450 bench/qa06/run.sh /tmp/trn41-ab2-c-$i $C --agent $HOME/tgt-r4c/release/fps-agent --levels session_rate=90000 --steady 120 --repeat 1 > ~/r4-ab-c-$i.log 2>&1; echo exit=$? >> ~/r4-ab-c-$i.log
done
timeout 900 bench/qa06/run.sh /tmp/trn41-ab2-c-100k $C --agent $HOME/tgt-r4c/release/fps-agent --levels session_rate=100000 --steady 60 --repeat 3 > ~/r4-c-100k.log 2>&1; echo exit=$? >> ~/r4-c-100k.log
timeout 450 bench/qa06/run.sh /tmp/trn41-r4-head-120 $C --levels session_rate=90000 --steady 120 --repeat 1 > ~/r4-head-120.log 2>&1; echo exit=$? >> ~/r4-head-120.log
echo ALLDONE > ~/r4-done
