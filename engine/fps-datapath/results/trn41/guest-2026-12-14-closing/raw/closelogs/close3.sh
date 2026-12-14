set -x
cd ~/w-close
A=$HOME/tgt-close/release/fps-agent; T=engine/fps-datapath/results/trn41
bash $T/steal.sh ~/qa-after-steal.tsv 86400 > /dev/null 2>&1 &
S=$!
timeout 5400 bench/qa06/run.sh ~/qa-after --agent $A --backends af_xdp --benchmarks none --sustain 1800 --sustain-level 154000 --overload-step > ~/qa-after.out 2>&1; echo "after exit=$?" >> ~/close3-exits.txt
( timeout 600 bench/qa06/run.sh ~/qa-fail169 --agent $A --backends af_xdp --benchmarks session_rate --levels session_rate=169400 --steady 60 --repeat 1 --max-extensions 0 --sustain 0 > ~/qa-fail169.out 2>&1; echo "fail169 exit=$?" >> ~/close3-exits.txt ) &
R=$!; sleep 20; sudo -n bash $T/threads.sh ~/qa-fail169-threads 40 > ~/qa-fail169-threads.log 2>&1; wait $R
( timeout 600 bench/qa06/run.sh ~/qa-perf154 --agent $A --backends af_xdp --benchmarks session_rate --levels session_rate=154000 --steady 60 --repeat 1 --max-extensions 0 --sustain 0 > ~/qa-perf154.out 2>&1; echo "perf154 exit=$?" >> ~/close3-exits.txt ) &
R=$!; sleep 20; sudo -n bash $T/threads.sh ~/qa-perf154-threads 40 > ~/qa-perf154-threads.log 2>&1; wait $R
kill $S
echo ALLDONE > ~/close3-done
