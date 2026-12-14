set -x
. $HOME/.cargo/env
cd ~/w-close
cargo build --release -p fps-agent --target-dir ~/tgt-close > ~/close-build.log 2>&1; echo exit=$? >> ~/close-build.log
grep -q exit=0 ~/close-build.log || { echo BUILDFAIL > ~/close1-done; exit 1; }
sha256sum ~/tgt-close/release/fps-agent > ~/close-agent.sha256; df -h ~ > ~/close-df.txt
A=$HOME/tgt-close/release/fps-agent
timeout 2400 bench/qa06/run.sh ~/qa-reh --agent $A --benchmarks none --sustain 20,20,20,120 --sustain-level 100000 --overload-step > ~/qa-reh.out 2>&1; echo "reh exit=$?" > ~/close1-done
