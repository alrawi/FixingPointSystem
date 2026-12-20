#!/usr/bin/env bash
# E810 session A: QA-06 preset trn31 on the physical ports, 8 vCPU (comparable to 2026-12-14 virtio).
# Promiscuous mode by hand until bug #828 is fixed.
set -x
while [ ! -s ~/e810-built ]; do sleep 10; done; [ "$(cat ~/e810-built)" = 0 ] || { echo build failed > ~/e810a-done; exit 1; }
now=$(date -u +%s); start=$(date -u -d "today 03:35" +%s); [ $now -lt $start ] && sleep $((start-now))
cd ~/w-e810
A=$HOME/tgt-e810/release/fps-agent; T=engine/fps-datapath/results/trn41
IF="--client-if enp8s0np0 --server-if enp9s0np1"
for i in enp8s0np0 enp9s0np1; do sudo -n ethtool -L $i combined 8; sudo -n ip link set $i promisc on; ethtool -l $i | tail -5; done > ~/e810a-setup.txt 2>&1
sha256sum $A > ~/e810a-agent.sha256
bash $T/steal.sh ~/e810a-steal.tsv 86400 > /dev/null 2>&1 & S=$!
timeout 36000 bench/qa06/run.sh ~/e810-pass1 --agent $A --preset trn31 $IF > ~/e810-pass1.out 2>&1; echo "pass1 exit=$?" >> ~/e810a-exits.txt
timeout 36000 bench/qa06/run.sh ~/e810-pass2 --agent $A --preset trn31 --refine ~/e810-pass1 $IF > ~/e810-pass2.out 2>&1; echo "pass2 exit=$?" >> ~/e810a-exits.txt
kill $S
echo ALLDONE > ~/e810a-done
