#!/usr/bin/env bash
# E810 session B: QA-06 preset trn31 on the physical ports, 16 vCPU (8 P-cores + 8 E-cores pinned), 128 GiB,
# combined 16, agent main a71c4bf7 (bug #828 fixed: no manual promiscuous mode).
set -x
while :; do h=$(date -u +%H%M); { [ "$h" -ge 0050 ] && [ "$h" -lt 0330 ]; } || break; sleep 60; done
cd ~/w-e810b
A=$HOME/tgt-e810b/release/fps-agent; T=engine/fps-datapath/results/trn41
IF="--client-if enp8s0np0 --server-if enp9s0np1"
for i in enp8s0np0 enp9s0np1; do sudo -n ip link set $i up; sudo -n ip link set $i promisc off; sudo -n ethtool -L $i combined 16; ethtool -l $i | tail -5; cat /sys/class/net/$i/flags; done > ~/e810b-setup.txt 2>&1
{ nproc; free -g; lscpu | grep -E "Model name|MHz"; } >> ~/e810b-setup.txt 2>&1
sha256sum $A > ~/e810b-agent.sha256
bash $T/steal.sh ~/e810b-steal.tsv 86400 > /dev/null 2>&1 & S=$!
timeout 43200 bench/qa06/run.sh ~/e810b-pass1 --agent $A --preset trn31 $IF > ~/e810b-pass1.out 2>&1; echo "pass1 exit=$?" >> ~/e810b-exits.txt
timeout 43200 bench/qa06/run.sh ~/e810b-pass2 --agent $A --preset trn31 --refine ~/e810b-pass1 $IF > ~/e810b-pass2.out 2>&1; echo "pass2 exit=$?" >> ~/e810b-exits.txt
kill $S
echo ALLDONE > ~/e810b-done
