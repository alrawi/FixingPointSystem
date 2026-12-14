set -x
cd ~/w-close
A=$HOME/tgt-close/release/fps-agent
bash engine/fps-datapath/results/trn41/steal.sh ~/qa-close-steal.tsv 86400 > /dev/null 2>&1 &
S=$!
timeout 10800 bench/qa06/run.sh ~/qa-pass1 --agent $A --preset trn31 --sustain 0 > ~/qa-pass1.out 2>&1; echo "pass1 exit=$?" >> ~/close2-exits.txt
timeout 10800 bench/qa06/run.sh ~/qa-pass2 --agent $A --preset trn31 --refine ~/qa-pass1 > ~/qa-pass2.out 2>&1; echo "pass2 exit=$?" >> ~/close2-exits.txt
kill $S
echo ALLDONE > ~/close2-done
