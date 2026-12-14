set -x
cd ~/w-close
A=$HOME/tgt-close/release/fps-agent; T=engine/fps-datapath/results/trn41
bash $T/steal.sh ~/qa-A-steal.tsv 86400 > /dev/null 2>&1 &
S=$!
timeout 900 bench/qa06/run.sh ~/qa-warm --agent $A --backends af_xdp --benchmarks none --sustain 60 --sustain-level 90000 > ~/qa-warm.out 2>&1; echo "warm exit=$?" >> ~/closeA-exits.txt
timeout 5400 bench/qa06/run.sh ~/qa-after2 --agent $A --backends af_xdp --benchmarks none --sustain 120,120,120,600,1800 --sustain-level 140000 --overload-step > ~/qa-after2.out 2>&1; echo "after2 exit=$?" >> ~/closeA-exits.txt
kill $S
echo ALLDONE > ~/closeA-done
