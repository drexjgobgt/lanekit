#!/bin/bash
# repro.sh <exe> <home> <cmd>... : run LaneKit in a sandbox, send commands, report whether it stays alive
exe=$1; export LANEKIT_HOME=$2 LANEKIT_TEST_TITLE=LKTEST LANEKIT_FX=1 RUST_BACKTRACE=1; shift 2
"$exe" 2>"$LANEKIT_HOME/err.txt" & pid=$!; sleep 1.5
for c in "$@"; do "$exe" --cmd "$c"; sleep 0.8; kill -0 $pid 2>/dev/null || { wait $pid; echo "died after '$c' exit $?"; tail -c 1500 "$LANEKIT_HOME/err.txt"; exit; }; done
"$exe" --cmd "state $(cygpath -m "$LANEKIT_HOME")/r.json"; sleep 0.3; cat "$LANEKIT_HOME/r.json"; "$exe" --cmd quit; wait $pid; echo " alive to the end, exit $?"
