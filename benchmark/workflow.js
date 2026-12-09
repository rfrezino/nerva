export const meta = {
  name: 'nerva-benchmark',
  description: 'Run the Go / Python / Nerva agent benchmark (build + change phases) and summarise time, tokens, cost and hidden-test pass rate',
  whenToUse: 'After benchmark/spec and benchmark/runner exist. Pass {dryRun: true} first to check the wiring without spending money.',
  phases: [
    { title: 'Run', detail: 'one chain per lane; repetitions run one after another inside a lane' },
    { title: 'Summarise', detail: 'tabulate every result file' },
  ],
}

// args: {lanes?: string[], runs?: number, dryRun?: boolean, model?: string}  (model defaults to claude-sonnet-5-5 in the runner)
const cfg = args || {}
const LANES = cfg.lanes || ['go', 'python', 'nerva']
const RUNS = cfg.runs || 3
const DRY = (cfg.dryRun ? ' --dry-run' : '') + (cfg.model ? ` --model ${cfg.model}` : '')
const ROOT = '/Users/rodrigo.rezino/repositories/freshbooks/nerva/benchmark'

// The agent only launches the runner and reports its result file. Time, tokens and cost are measured by
// `claude -p --output-format json` inside runner/run-lane.sh, never by the agent that launches it.
const RESULT = {
  type: 'object',
  properties: {
    lane: { type: 'string' },
    run: { type: 'integer' },
    ok: { type: 'boolean' },
    resultFile: { type: 'string' },
    buildPassRate: { type: 'number' },
    changePassRate: { type: 'number' },
    durationMs: { type: 'number' },
    costUsd: { type: 'number' },
    inputTokens: { type: 'number' },
    outputTokens: { type: 'number' },
    error: { type: 'string' },
  },
  required: ['lane', 'run', 'ok', 'resultFile'],
}

function runPrompt(lane, n) {
  return `Run one benchmark lane and report its result. Do not build, edit or fix anything yourself.

1. In ${ROOT}, run: runner/run-lane.sh ${lane} ${n}${DRY}
   It takes up to an hour. Start it with run_in_background and wait for it to exit; do not poll in a tight loop.
2. When it exits, its last stdout line is the path of a result JSON file. Read that file.
3. Return lane, run, ok, resultFile and the numbers from it: buildPassRate, changePassRate (0..1), durationMs, costUsd,
   inputTokens, outputTokens. Copy them exactly. Do not estimate or round.
4. If the script fails or the file is missing, return ok=false, resultFile="" and put the last error lines in error.
Never open ${ROOT}/acceptance.`
}

phase('Run')
const lanes = await parallel(
  LANES.map(lane => async () => {
    const results = []
    for (let n = 1; n <= RUNS; n++) {
      const r = await agent(runPrompt(lane, n), {
        label: `${lane} #${n}`,
        phase: 'Run',
        schema: RESULT,
        effort: 'low',
      })
      if (!r) log(`${lane} #${n}: agent returned nothing, recorded as failed`)
      results.push(r || { lane, run: n, ok: false, resultFile: '', error: 'agent returned nothing' })
    }
    return results
  }),
)
const all = lanes.filter(Boolean).flat()
const failed = all.filter(r => !r.ok)
if (failed.length) log(`${failed.length} of ${all.length} runs failed: ${failed.map(r => `${r.lane}#${r.run}`).join(', ')}`)

phase('Summarise')
const summary = await agent(
  `In ${ROOT}, run runner/summarise.sh. It reads results/*.json and prints a markdown table (lane x phase: pass rate, time, tokens, cost, turns, check/test cycles; mean and range over runs). Return its stdout exactly, nothing else.`,
  { label: 'summary', phase: 'Summarise', effort: 'low' },
)

return { dryRun: !!cfg.dryRun, runs: all, summary }
