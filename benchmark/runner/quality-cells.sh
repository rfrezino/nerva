#!/bin/sh
# Run quality-track cells in parallel, then print the summary. Start it from your own terminal, not from inside an
# agent session: the benchmarked agents need --permission-mode bypassPermissions, which a nested session does not get.
# START=<n> numbers the first run n instead of 1 (the friction loop uses 90, so it never overwrites a real run).
# usage: runner/quality-cells.sh "nerva go" "claude-haiku-5-5" 1 [claude|opencode]
# Then review with the Workflow tool: benchmark/quality.js with {mode: "review"}.
cd "$(dirname "$0")/.." || exit 1
LANES=${1:-"nerva go"}; MODELS=${2:-"claude-haiku-5-5"}; RUNS=${3:-1}; AGENT=${4:-claude}
mkdir -p results/quality
for lane in $LANES; do for model in $MODELS; do
  ( n=${START:-1}; last=$((n + RUNS - 1)); while [ "$n" -le "$last" ]; do
      runner/run-lane.sh "$lane" "$n" --track quality --agent "$AGENT" --model "$model" --max-turns 150 --budget-usd 15 --timeout-min 60 \
        > "results/quality/$lane-$(basename "$model" | sed s/^claude-//)-$n.out" 2>&1
      echo "done: $lane $model #$n"; n=$((n + 1))
    done ) &
done; done
wait
python3 runner/summarise.py quality
