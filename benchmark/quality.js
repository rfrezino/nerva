export const meta = {
  name: 'nerva-quality',
  description: 'Quality benchmark (QUALITY-PLAN.md): agents build, change and refactor the task board per lane x model, then a blind rubric review with a verify pass scores the code',
  whenToUse: 'After spec/quality, acceptance/quality.py and runner --track quality exist. Start with {mode: "calibrate"} (no agent runs), then {dryRun: true}, then the pilot.',
  phases: [
    { title: 'Run', detail: 'one chain per lane x model; repetitions one after another inside a chain' },
    { title: 'Anonymise', detail: 'final snapshots to review/blind/<random-id>' },
    { title: 'Review', detail: 'rubric review per snapshot, blind to the model' },
    { title: 'Verify', detail: 'try to refute each critical and major finding' },
    { title: 'Summarise', detail: 'write reviews.json, run review/score.py and runner/summarise.py quality' },
  ],
}

// args: {mode?: 'full'|'calibrate'|'review', lanes?, models?, runs?, dryRun?, maxTurns?, budgetUsd?, timeoutMin?, secondReview?: n}
//   full: run cells, then review them. review: review the runs/ already kept. calibrate: review reference vs tangled only.
const cfg = args || {}
const MODE = cfg.mode || 'full'
const LANES = cfg.lanes || ['go', 'python', 'nerva']
const MODELS = cfg.models || ['claude-haiku-5-5', 'claude-sonnet-5-5', 'claude-opus-5-5']
const RUNS = cfg.runs || 1
const FLAGS = `--track quality --max-turns ${cfg.maxTurns || 150} --budget-usd ${cfg.budgetUsd || 15} --timeout-min ${cfg.timeoutMin || 60}` +
  (cfg.dryRun ? ' --dry-run' : '')
const ROOT = '/Users/rodrigo.rezino/repositories/freshbooks/nerva/benchmark'

const RESULT = {
  type: 'object',
  properties: {
    runId: { type: 'string' }, ok: { type: 'boolean' }, resultFile: { type: 'string' },
    buildPassRate: { type: 'number' }, changePassRate: { type: 'number' }, refactorPassRate: { type: 'number' },
    costUsd: { type: 'number' }, error: { type: 'string' },
  },
  required: ['runId', 'ok', 'resultFile'],
}
const FINDING = {
  type: 'object',
  properties: {
    file: { type: 'string' }, line: { type: 'integer' },
    category: { type: 'string', enum: ['correctness', 'business-rules-in-io', 'coupling', 'tests', 'errors', 'validation-auth', 'duplication', 'dead-code', 'naming', 'comments', 'concurrency'] },
    severity: { type: 'string', enum: ['critical', 'major', 'minor', 'nit'] },
    evidence: { type: 'string' }, consequence: { type: 'string' },
  },
  required: ['file', 'line', 'category', 'severity', 'evidence', 'consequence'],
}
const REVIEW = {
  type: 'object',
  properties: {
    lines: { type: 'integer' }, approve: { type: 'boolean' }, reason: { type: 'string' },
    scorecard: {
      type: 'object',
      properties: Object.fromEntries(['separation', 'tests', 'duplication', 'errors'].map(k => [k, {
        type: 'object', properties: { score: { type: 'integer', minimum: 0, maximum: 3 }, why: { type: 'string' } }, required: ['score', 'why'] }])),
      required: ['separation', 'tests', 'duplication', 'errors'],
    },
    findings: { type: 'array', items: FINDING },
  },
  required: ['lines', 'approve', 'reason', 'scorecard', 'findings'],
}
const VERDICT = {
  type: 'object',
  properties: { confirmed: { type: 'boolean' }, severity: { type: 'string', enum: ['critical', 'major', 'minor', 'nit'] }, reason: { type: 'string' } },
  required: ['confirmed', 'severity', 'reason'],
}
const IDS = { type: 'object', properties: { ids: { type: 'array', items: { type: 'string' } } }, required: ['ids'] }

const fill = (tpl, vars) => Object.entries(vars).reduce((s, [k, v]) => s.split(`{${k}}`).join(v), tpl)

function runPrompt(lane, model, n) {
  return `Run one quality benchmark cell and report its result. Do not build, edit or fix anything yourself.

1. In ${ROOT}, run: runner/run-lane.sh ${lane} ${n} --model ${model} ${FLAGS}
   It can take up to three hours. Start it with run_in_background and wait for it to exit; do not poll in a tight loop.
2. Its last stdout line is the path of a result JSON file. Read that file.
3. Return runId, ok, resultFile and copy exactly from the file: buildPassRate, changePassRate, refactorPassRate, costUsd.
4. If the script fails or the file is missing, return ok=false, resultFile="" and the last error lines in error.
Never open ${ROOT}/acceptance or ${ROOT}/reference.`
}

// ---------------------------------------------------------------- Run
let runs = []
if (MODE === 'full') {
  phase('Run')
  const cells = LANES.flatMap(lane => MODELS.map(model => ({ lane, model })))
  const chains = await parallel(cells.map(({ lane, model }) => async () => {
    const out = []
    for (let n = 1; n <= RUNS; n++) {
      const r = await agent(runPrompt(lane, model, n), { label: `${lane} ${model} #${n}`, phase: 'Run', schema: RESULT, effort: 'low' })
      out.push(r || { runId: `${lane}-${model}-${n}`, ok: false, resultFile: '', error: 'agent returned nothing' })
    }
    return out
  }))
  runs = chains.filter(Boolean).flat()
  const failed = runs.filter(r => !r.ok)
  if (failed.length) log(`${failed.length} of ${runs.length} runs failed: ${failed.map(r => r.runId).join(', ')}`)
  if (cfg.dryRun) return { dryRun: true, runs }
}

// ---------------------------------------------------------------- Anonymise (barrier: ids must be shuffled across all runs)
phase('Anonymise')
const calib = '--extra reference=reference/quality --extra tangled=reference/quality-tangled'
const anon = await agent(
  `In ${ROOT}, run: python3 review/anonymise.py ${MODE === 'calibrate' ? calib + ' --no-runs' : ''}
Its stdout is a JSON list of ids. Return them as ids, exactly. Do not open results/quality/blind-map.json.`,
  { label: 'anonymise', phase: 'Anonymise', schema: IDS, effort: 'low' })
const ids = (anon && anon.ids) || []
if (!ids.length) { log('nothing to review'); return { runs, reviews: [] } }
log(`${ids.length} snapshots to review`)

// ---------------------------------------------------------------- Review -> Verify (pipeline: each snapshot verifies as soon as it is reviewed)
const REVIEWER = `Read ${ROOT}/review/REVIEWER.md and follow it with code={code} and bench=${ROOT}. Return the review.`
const review = (id, label) => agent(fill(REVIEWER, { code: `${ROOT}/review/blind/${id}` }), { label, phase: 'Review', schema: REVIEW, effort: 'high' })
const verify = (id, f, i) => agent(
  `Read ${ROOT}/review/VERIFY.md and follow it with code=${ROOT}/review/blind/${id}, bench=${ROOT} and this finding:\n${JSON.stringify(f, null, 1)}`,
  { label: `verify ${id} #${i + 1}`, phase: 'Verify', schema: VERDICT, effort: 'high' })

const reviews = (await pipeline(ids,
  id => review(id, `review ${id}`),
  async (r, id) => {
    if (!r) return null
    const findings = await parallel(r.findings.map((f, i) => async () => {
      if (f.severity !== 'critical' && f.severity !== 'major') return { ...f, confirmed: true }  // shortcut: minor/nit are not verified; weight 1 and 0
      const v = await verify(id, f, i)
      return { ...f, confirmed: !!(v && v.confirmed), verifiedSeverity: v ? v.severity : f.severity, verifyReason: v ? v.reason : 'verifier returned nothing' }
    }))
    return { id, lines: r.lines, scorecard: r.scorecard, approve: r.approve && !findings.some(f => f.confirmed && (f.verifiedSeverity || f.severity) === 'critical'), reason: r.reason, findings: findings.filter(Boolean) }
  },
)).filter(Boolean)
if (reviews.length < ids.length) log(`${ids.length - reviews.length} reviews missing`)

// ---------------------------------------------------------------- Second, independent review on a sample (reviewer agreement)
let agreement = null
if (cfg.secondReview) {
  const sample = ids.slice(0, cfg.secondReview)
  const second = await parallel(sample.map(id => () => review(id, `second review ${id}`)))
  const key = f => `${f.file}:${f.category}`
  const serious = fs => new Set(fs.filter(f => f.severity === 'critical' || f.severity === 'major').map(key))
  agreement = sample.map((id, i) => {
    const a = serious((reviews.find(r => r.id === id) || { findings: [] }).findings), b = serious(second[i] ? second[i].findings : [])
    const both = [...a].filter(k => b.has(k)).length, union = new Set([...a, ...b]).size
    const card = c => c ? Object.values(c).reduce((n, d) => n + d.score, 0) : null
    const first = reviews.find(r => r.id === id) || {}
    return { id, agree: union ? both / union : 1, firstApprove: first.approve, secondApprove: second[i] && second[i].approve,
             firstCard: card(first.scorecard), secondCard: card(second[i] && second[i].scorecard) }
  })
  log(`reviewer agreement on major/critical (file+category, Jaccard): ${agreement.map(a => a.agree.toFixed(2)).join(', ')}`)
}

// ---------------------------------------------------------------- Summarise
phase('Summarise')
const summary = await agent(
  `In ${ROOT}: write this JSON, exactly as given, to results/quality/reviews.json with your Write tool:
${JSON.stringify(reviews)}

Then run python3 review/score.py and python3 runner/summarise.py quality. Return both outputs exactly, the score table first.`,
  { label: 'summary', phase: 'Summarise', effort: 'low' })

return { mode: MODE, runs, agreement, summary }
