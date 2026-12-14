. $HOME/.cargo/env
cd ~/w-c3 && CARGO_TARGET_DIR=~/tgt-trn41-c cargo build --release -p fps-agent > ~/c3-build-c.log 2>&1; echo exit=$? >> ~/c3-build-c.log
cd ~/w-c3h && CARGO_TARGET_DIR=~/tgt-trn41-h cargo build --release -p fps-agent > ~/c3-build-h.log 2>&1; echo exit=$? >> ~/c3-build-h.log
echo done > ~/c3-built
