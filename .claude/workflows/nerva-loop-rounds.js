export const meta = {
  name: 'nerva-loop-rounds',
  description: 'Run the nerva-loop several rounds in a row, each with different generic tasks, applying the docs and diagnostic fixes it finds (no commit)',
  whenToUse: 'To iterate on Nerva docs and diagnostics without waiting between rounds',
  phases: [{ title: 'Rounds', detail: 'sequential nerva-loop runs, stops early when two rounds in a row find nothing to fix' }],
}

// args (optional): { rounds: number (default 5), start: number (first label, default 3), allowBuiltins: bool }
const a = args || {}
const LOOP = '/Users/rodrigo.rezino/repositories/freshbooks/nerva/.claude/workflows/nerva-loop.js'
const rounds = a.rounds || 5
const start = a.start || 3

// Generic feature requests. Nothing here is tuned to a known gap. A round with base 'none'
// has no existing project, so the Use agent builds benchmark/spec/PROJECT.md from scratch first.
const SETS = [
  { base: 'none', tasks: ['After building the project from the spec, add `sort` (id, title or priority) and `order` (asc or desc) query parameters to the task list; anything else is 400.'] },
  { base: 'benchmark/work/nerva-1', tasks: ['Add an optional `tags` field to tasks: a JSON array of 1 to 20 short strings (at most 20 characters each), validated on create and update, returned in every task response.', 'Add a `tag` query filter to the task list that keeps only tasks carrying that tag.'] },
  { base: 'benchmark/work/nerva-1', tasks: ['Add `PUT /tasks/{id}` that replaces a task entirely: title is required, priority defaults to normal, done defaults to false; 404 for an unknown id, 400 for a bad body.'] },
  { base: 'benchmark/work/nerva-1', tasks: ['Add a case-insensitive substring search `q` on the task title to the list endpoint, combinable with the existing filters.', 'Add `GET /tasks/{id}/duplicates` returning the other tasks whose trimmed, lower-cased title equals this one; 404 for an unknown id.'] },
  { base: 'none', tasks: ['After building the project from the spec, add an optional `note` field (text, at most 200 characters) to tasks, validated on create and update and returned in every task response.'] },
]

phase('Rounds')
const results = []
let dry = 0
for (let i = 0; i < rounds; i++) {
  const set = SETS[i % SETS.length]
  const label = `r${start + i}`
  log(`Round ${i + 1}/${rounds} (${label}, ${set.base === 'none' ? 'greenfield build' : 'extend existing app'})`)
  let out = null
  try {
    out = await workflow({ scriptPath: LOOP }, { label, base: set.base, tasks: set.tasks, apply: true, allowBuiltins: !!a.allowBuiltins })
  } catch (e) {
    log(`Round ${label} failed: ${String(e).slice(0, 200)}`)
  }
  if (!out || out.error) {
    results.push({ label, error: out ? out.error : 'workflow threw', detail: out && out.detail })
    break // do not keep spending tokens on a broken round (for example a stale install)
  }
  const row = {
    label,
    base: set.base,
    cycles: out.use.checkCycles,
    gates: out.use.gates,
    friction: out.use.friction.map(f => `${f.category}: ${f.what}`),
    workarounds: out.use.workarounds,
    applied: out.applied ? String(out.applied).slice(0, 1500) : null,
    held: (out.held || []).map(h => `${h.kind}: ${h.title}`),
    rejected: out.rejected,
  }
  results.push(row)
  const changedSomething = !!out.applied && (out.proposals || []).some(p => p.general)
  dry = changedSomething ? 0 : dry + 1
  if (dry >= 2) {
    log('Two rounds in a row found nothing general to fix: stopping early')
    break
  }
}
return { rounds: results }
