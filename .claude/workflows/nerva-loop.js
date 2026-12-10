export const meta = {
  name: 'nerva-loop',
  description: 'Small Nerva self-improvement loop: a fresh agent extends the existing app, then friction is collected, fixes proposed and applied (no commit)',
  whenToUse: 'After language/docs changes, to measure how an agent fares extending a Nerva app and turn the friction into fixes',
  phases: [
    { title: 'Install', detail: 'rebuild and reinstall nerva so the agent sees the latest docs and diagnostics' },
    { title: 'Use', detail: 'a Haiku agent extends the existing app using only `nerva docs`' },
    { title: 'Propose', detail: 'rank the friction, keep only general fixes' },
    { title: 'Apply', detail: 'apply docs and diagnostic fixes, verify, no commit' },
  ],
}

// args (all optional): { label, base, tasks: string[], apply: bool, allowBuiltins: bool, skipInstall: bool }
const a = args || {}
const label = a.label || 'run'
const base = a.base || 'benchmark/work/nerva-1'
const work = `benchmark/work/loop-${label}`
const tasks = a.tasks || [
  'Add optional pagination to the task list endpoint: `limit` and `offset` query parameters (non-negative integers, 400 with a JSON error otherwise), keeping every existing filter working.',
  'Add `DELETE /tasks?done=true` that removes every completed task and returns 200 with the number removed as JSON; any other value of `done` is 400.',
]

const FRICTION = {
  type: 'object',
  properties: {
    tasksDone: { type: 'array', items: { type: 'string' } },
    gates: { type: 'string', description: 'result of nerva check --read-only and nerva test --coverage=90' },
    checkCycles: { type: 'number', description: 'how many times you ran nerva check or nerva test' },
    friction: {
      type: 'array',
      items: {
        type: 'object',
        properties: {
          what: { type: 'string', description: 'what was unclear, missing or misleading' },
          evidence: { type: 'string', description: 'the exact error text, docs page you searched, or probe you wrote' },
          cost: { type: 'string', description: 'rough extra tool calls or rewrite cycles it caused' },
          category: { type: 'string', enum: ['docs', 'diagnostic', 'builtin', 'language'] },
        },
        required: ['what', 'evidence', 'cost', 'category'],
      },
    },
    workarounds: { type: 'array', items: { type: 'string' }, description: 'helper code you wrote only to get around something Nerva lacks' },
  },
  required: ['tasksDone', 'gates', 'checkCycles', 'friction', 'workarounds'],
}

if (!a.skipInstall) {
  phase('Install')
  const inst = await agent(
    `Make sure the installed \`nerva\` is built from the current working tree, so the next agent sees the latest docs and diagnostics. ` +
      `From the repository root run \`make install\` (it runs cargo install --path language/crates/nerva-cli --force --locked). Do not edit any file. ` +
      `Then verify the install is not stale: (1) \`find language docs/agent -type f \\( -name '*.rs' -o -name '*.md' -o -name '*.toml' -o -name '*.nrv' \\) -newer "$(command -v nerva)"\` must print nothing; ` +
      `(2) for each of syntax, types, effects, tests, errors, commands, layers, the output of \`nerva docs <topic>\` must be byte-identical to docs/agent/<topic>.md (diff them; the core page is excluded because it adds a header). ` +
      `Return ok=true only if the install succeeded and both checks pass; otherwise ok=false and say which file or page is stale.`,
    {
      phase: 'Install',
      effort: 'low',
      label: 'install-nerva',
      schema: {
        type: 'object',
        properties: { ok: { type: 'boolean' }, detail: { type: 'string' } },
        required: ['ok', 'detail'],
      },
    },
  )
  if (!inst || !inst.ok) return { error: 'nerva is not up to date, stopped before spending tokens on the Use agent', detail: inst && inst.detail }
  log('Install: nerva rebuilt and verified against the working tree')
}

phase('Use')
const use = await agent(
  `You are a coding agent new to the Nerva language. Work only inside ${work}. ` +
    `If that directory does not exist, copy ${base} to it first (cp -R); if ${base} does not exist either, build the project described in benchmark/spec/PROJECT.md from scratch in ${work}. ` +
    `FIRST, before reading anything else or writing any code, run \`nerva docs\` and read all of its output: it is the language reference for the installed version (deeper pages: \`nerva docs --list\`, then \`nerva docs <topic>\`). ` +
    `Then work only from that. Do NOT read docs/, language/, benchmark/acceptance/ or any other source of the language; this measures what the shipped docs and diagnostics give an agent. ` +
    `Read the existing project first, then do these tasks, in order:\n${tasks.map((t, i) => `${i + 1}. ${t}`).join('\n')}\n\n` +
    `Gates, all must pass: \`nerva check . --read-only\` reports no errors, warnings or recommendations, and \`nerva test . --coverage=90\` passes. Add tests for what you add. ` +
    `Keep a running note as you go of every moment Nerva slowed you down: an error you did not expect, a docs page you searched without finding the answer, a scratch program you wrote to learn how a builtin behaves, a rewrite loop, code you wrote only to work around something missing. ` +
    `Be factual and quote the exact error text; do not guess causes. When done, return the structured report.`,
  { phase: 'Use', model: 'haiku', schema: FRICTION, label: 'use-nerva' },
)
if (!use) return { error: 'the Use agent returned nothing' }
log(`Use: ${use.friction.length} friction items, ${use.checkCycles} check/test cycles, ${use.workarounds.length} workarounds`)

phase('Propose')
const PROPOSAL = {
  type: 'object',
  properties: {
    proposals: {
      type: 'array',
      items: {
        type: 'object',
        properties: {
          title: { type: 'string' },
          fix: { type: 'string', description: 'the smallest change: a docs line, a diagnostic that names the fix, a builtin, or a language change' },
          kind: { type: 'string', enum: ['docs', 'diagnostic', 'builtin', 'language'] },
          general: { type: 'boolean', description: 'true only if it helps any program of that kind, not just these tasks' },
          files: { type: 'array', items: { type: 'string' } },
          evidence: { type: 'string' },
        },
        required: ['title', 'fix', 'kind', 'general', 'files', 'evidence'],
      },
    },
    rejected: { type: 'array', items: { type: 'string' }, description: 'friction items not worth fixing, with the reason' },
  },
  required: ['proposals', 'rejected'],
}
const prop = await agent(
  `A fresh agent extended the Nerva app in ${work} and reported this friction (self-reported; verify claims against the code before trusting them):\n${JSON.stringify(use, null, 2)}\n\n` +
    `For each item decide whether a change to the language, docs or diagnostics would help ANY program of that kind. Rules from CLAUDE.md: never write a feature or docs around the benchmark or its tasks; if a fix only helps these tasks, reject it and say so. ` +
    `Prefer, in order: a docs line, a diagnostic that names the fix, a builtin, a language change. First check what already exists: grep docs/agent/*.md and the checker for the behaviour, since the agent may simply have missed an existing doc (then the fix is making it findable). ` +
    `Check docs/rfcs/RFC-022 and RFC-024 before proposing a builtin. Rank by (extra tool calls saved) x (how general the cause is). Return at most 5 proposals.`,
  { phase: 'Propose', schema: PROPOSAL, label: 'propose' },
)
if (!prop) return { use, error: 'the Propose agent returned nothing' }

const keep = prop.proposals.filter(p => p.general && (p.kind === 'docs' || p.kind === 'diagnostic' || (a.allowBuiltins && p.kind === 'builtin')))
const held = prop.proposals.filter(p => !keep.includes(p))
log(`Propose: ${keep.length} to apply, ${held.length} held for the owner`)

if (a.apply === false || keep.length === 0) {
  return { use, proposals: prop.proposals, applied: [], held, rejected: prop.rejected }
}

phase('Apply')
const applied = await agent(
  `Apply these approved fixes to the Nerva toolchain in the repository root. Do not commit and do not touch benchmark/.\n${JSON.stringify(keep, null, 2)}\n\n` +
    `Rules (CLAUDE.md): any change to a language feature, builtin, diagnostic code or behaviour updates docs/agent/*.md in the same change, within the size limits in language/crates/nerva-cli/tests/docs.rs, and every doc example must pass \`nerva check\` and \`nerva test\`. ` +
    `Verify with \`nerva run\` and a built binary when behaviour changes. Reuse the shared AST visitor (nerva-parser/src/visit.rs) rather than adding a walker. ` +
    `Reinstall with \`make install\` before checking. Capture a baseline first (cargo test --workspace, workspace clippy error count, nerva check/test output on examples/*) and compare after; do not add new clippy errors. ` +
    `Write a short note of what changed and what you verified to .claude/thoughts/loops/${label}.md (create the folder), including the held proposals: ${JSON.stringify(held.map(h => h.title))}. ` +
    `Return what you changed, the checks that passed, and anything you did not verify.`,
  { phase: 'Apply', label: 'apply' },
)

return { use, proposals: prop.proposals, held, rejected: prop.rejected, applied }
