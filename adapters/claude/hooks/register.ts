import type { Child, EngineInterface, Register } from 'claude-code'

// This file only reports what happens and submits what it is given.
// Everything that decides anything is in `bframe bridge`.

let child: Child | undefined
/** Our message, from being submitted until its turn starts. */
let submitted: string | undefined
let ownTurn: string | undefined
let turnRunning = false
/** The bridge answered and is still there. */
let recording = false
/** Counts the waits for the bridge's `go`, to tell them apart. */
let settles = 0
const waiting = new Map<number, (waited: boolean) => void>()

/** What this adapter speaks; see the table in crates/bridge/src/lib.rs. */
const PROTOCOL = 3

const RECORDED = 'recorded'
const ALWAYS = 'always'

async function list($: EngineInterface, key: string): Promise<string[]> {
  const value = await $.store.get(key)
  return Array.isArray(value) ? value.filter(item => typeof item === 'string') : []
}

async function keep($: EngineInterface, key: string, item: string, wanted: boolean): Promise<void> {
  const others = (await list($, key)).filter(known => known !== item)
  // Old sessions fall off the end, so the list never grows without limit.
  await $.store.set(key, wanted ? [...others, item].slice(-500) : others)
}

async function tell($: EngineInterface, message: Record<string, unknown>): Promise<void> {
  if (child === undefined) return
  try {
    await $.process.send({ token: child, text: JSON.stringify(message) + '\n' })
  } catch {
    child = undefined
  }
}

/** Being recorded is one dim word in the footer. Only what needs the person gets a line of its own. */
function showRecording($: EngineInterface, on: boolean): void {
  recording = on
  $.ui.status(undefined)
  $.ui.invalidate('ui.render')
}

/** A terminal opened before the install does not have its folder on the PATH, so the usual ones are tried too. */
async function findProgram($: EngineInterface): Promise<{ program?: string; old: boolean }> {
  const own = await $.env.get('BFRAME_BIN')
  const unix = await $.env.get('HOME')
  const windows = await $.env.get('USERPROFILE')
  const places = own !== undefined ? [own] : ['bframe']
  if (own === undefined && unix !== undefined) {
    places.push(`${unix}/.cargo/bin/bframe`, `${unix}/.local/bin/bframe`, '/opt/homebrew/bin/bframe', '/usr/local/bin/bframe')
  }
  if (own === undefined && windows !== undefined) places.push(`${windows}\\.cargo\\bin\\bframe.exe`)
  let old = false
  for (const program of places) {
    try {
      const { stdout } = await $.process.run([program, '--version'], { timeoutMs: 5000 })
      if (/^bframe \d/.test(stdout)) return { program, old }
      // The first BuildFrame also had a `bframe`, without a bridge.
      old = true
    } catch {
      // Not in this place.
    }
  }
  return { old }
}

async function connect($: EngineInterface): Promise<string | undefined> {
  if (child !== undefined) return undefined
  const found = await findProgram($)
  if (found.program === undefined) {
    return found.old
      ? 'The BuildFrame on this computer is too old. Update it, then run /buildframe again.'
      : 'BuildFrame is not installed. bframe was not on the PATH or in the usual folders.'
  }
  try {
    child = (await $.process.open({ argv: [found.program, 'bridge'] })).token
  } catch {
    return 'BuildFrame could not start.'
  }
  await tell($, {
    type: 'hello',
    harness: 'claude',
    session: await $.session.id(),
    cwd: await $.session.cwd(),
    protocol: PROTOCOL,
  })
  void listen($, child)
  return undefined
}

async function disconnect($: EngineInterface): Promise<void> {
  const token = child
  child = undefined
  showRecording($, false)
  // Closing its input lets the bridge save and leave by itself.
  if (token !== undefined) await $.process.end({ token }).catch(() => undefined)
}

async function listen($: EngineInterface, token: Child): Promise<void> {
  let rest = ''
  try {
    for (;;) {
      const piece = await $.process.read({ token })
      if ('exit' in piece) break
      if (piece.stream !== 'stdout' || !('text' in piece)) continue
      const lines = (rest + piece.text).split('\n')
      rest = lines.pop() ?? ''
      for (const line of lines) hear($, JSON.parse(line))
    }
  } catch {
    // The session is ending, or the bridge is gone.
  }
  for (const go of waiting.values()) go(false)
  if (child === token) {
    child = undefined
    showRecording($, false)
    $.ui.status('stopped recording · /buildframe')
  }
}

function hear(
  $: EngineInterface,
  message: { type: string; id: number; text: string; why: string; protocol?: number },
): void {
  if (message.type === 'ready') {
    showRecording($, true)
    // A bframe from before this plugin still records, but not all of it: say so rather than fail quietly.
    if ((message.protocol ?? 0) < PROTOCOL) {
      $.ui.toast('BuildFrame: bframe is older than its Claude Code plugin. Update bframe, then start a new session.')
    }
  }
  if (message.type === 'problem' || message.type === 'notice') $.ui.toast(`BuildFrame: ${message.why}`)
  if (message.type === 'go') waiting.get(message.id)?.(true)
  if (message.type !== 'submit') return
  submitted = message.text
  const refused = () => {
    submitted = undefined
    void tell($, { type: 'refused' })
  }
  $.prompt.submit({ text: message.text, asUser: true }).then(result => {
    if (result.drop !== undefined) refused()
  }, refused)
}

export const register: Register = on => {
  on('session.start', async ($, e, next) => {
    const started = await next(e)
    try {
      await $.command.register({
        name: 'buildframe',
        description: 'Record this session, to review its changes in BuildFrame',
        argumentHint: '[always|off]',
      })
    } catch {
      $.ui.toast('BuildFrame: another plugin already owns /buildframe. Remove the older BuildFrame plugin.')
    }
    // A session recorded before goes on by itself, and so does a folder the person chose.
    const wanted = (await list($, RECORDED)).includes(await $.session.id()) || (await list($, ALWAYS)).includes(e.cwd)
    if (wanted) await connect($)
    return started
  })

  on('command.run', { command: 'buildframe' }, async ($, e) => {
    const word = e.args.trim().toLowerCase()
    const cwd = await $.session.cwd()
    if (word === 'off') {
      await keep($, RECORDED, await $.session.id(), false)
      await keep($, ALWAYS, cwd, false)
      await disconnect($)
      $.ui.toast('BuildFrame stopped recording this session.')
      return {}
    }
    if (word !== '' && word !== 'always') {
      $.ui.toast('Use /buildframe, /buildframe always or /buildframe off.')
      return {}
    }
    const problem = await connect($)
    if (problem !== undefined) {
      $.ui.toast(problem)
      return {}
    }
    await keep($, RECORDED, await $.session.id(), true)
    if (word === 'always') await keep($, ALWAYS, cwd, true)
    $.ui.toast(
      word === 'always'
        ? 'BuildFrame records every session in this folder from now on. Run bframe to review.'
        : 'BuildFrame is recording this session. Run bframe in another pane to review.',
    )
    return {}
  })

  on('ui.render', { component: 'SessionMode' }, ($, e, next) =>
    recording ? next({ ...e, props: { ...e.props, modes: [...e.props.modes, 'bframe'] } }) : next(e),
  ).catch(($, e, next) => next(e))

  on('prompt.submit', async ($, e, next) => {
    if (turnRunning && e.origin?.kind !== 'plugin') await tell($, { type: 'typed', text: e.text })
    return next(e)
  }).catch(($, e, next) => next(e))

  on('turn.start', async ($, e, next) => {
    // Subagents run inside the person's turn.
    if (e.agentId !== undefined) return next(e)
    turnRunning = true
    ownTurn = submitted !== undefined && e.text === submitted ? e.turnId : undefined
    if (ownTurn !== undefined) submitted = undefined
    // The turn's first picture comes before the agent works, or its first edit would count as the person's.
    await settled($, { type: 'turn-start', text: e.text })
    return next(e)
  })

  on('turn.complete', async ($, e, next) => {
    if (e.agentId !== undefined) return next(e)
    turnRunning = false
    const reason = e.reason === 'answer' ? 'answer' : e.reason === 'aborted' ? 'stopped' : 'failed'
    // Only the answer to a message from BuildFrame leaves the session.
    await tell($, { type: 'turn-end', reason, ...(ownTurn === e.turnId ? { answer: e.answer } : {}) })
    ownTurn = undefined
    return next(e)
  })

  on('tool.call', { tool: 'Edit' }, async ($, e, next) => {
    const ran = await next(e)
    if (ran.deny === undefined && ran.isError !== true) await tell($, { type: 'edited', path: e.file_path })
    return ran
  }).catch(($, e, next) => next(e))
  on('tool.call', { tool: 'Write' }, async ($, e, next) => {
    const ran = await next(e)
    if (ran.deny === undefined && ran.isError !== true) await tell($, { type: 'edited', path: e.file_path })
    return ran
  }).catch(($, e, next) => next(e))
  on('tool.call', { tool: 'NotebookEdit' }, async ($, e, next) => {
    const ran = await next(e)
    if (ran.deny === undefined && ran.isError !== true) await tell($, { type: 'edited', path: e.notebook_path })
    return ran
  }).catch(($, e, next) => next(e))

  on('tool.call', { tool: 'Bash' }, async ($, e, next) => {
    await beforeShell($, e.command)
    const ran = await next(e)
    await tell($, { type: 'shell-end' })
    return ran
  }).catch(($, e, next) => next(e))
  on('tool.call', { tool: 'PowerShell' }, async ($, e, next) => {
    await beforeShell($, e.command)
    const ran = await next(e)
    await tell($, { type: 'shell-end' })
    return ran
  }).catch(($, e, next) => next(e))
}

/** What changes after this belongs to the command, so the picture comes first. */
async function beforeShell($: EngineInterface, command: string): Promise<void> {
  await settled($, { type: 'shell-start', command })
}

/** Tells the bridge and waits until it has taken its picture. It never waits for long. */
async function settled($: EngineInterface, message: Record<string, unknown>): Promise<void> {
  const token = child
  if (token === undefined) return
  const id = ++settles
  const ready = new Promise<boolean>(done => waiting.set(id, done))
  const deadline = $.clock.sleep(500)
  await tell($, { ...message, id })
  const waited = (await Promise.race([ready, deadline])) === true
  waiting.delete(id)
  if (child === token && message.type === 'turn-start') await tell($, { type: 'turn-released', id, waited })
}
