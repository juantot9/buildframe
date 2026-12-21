import type { Child, EngineInterface, Register } from 'claude-code'

// Everything that decides anything lives in the bridge. This file only reports and submits.
let child: Child | undefined
let expecting: { id: number; text: string } | undefined
let foreign = false
let ownTurn: string | undefined
let calls = 0
const waiting = new Map<number, () => void>()

async function tell($: EngineInterface, message: Record<string, unknown>): Promise<void> {
  if (child === undefined) return
  try {
    await $.process.send({ token: child, text: JSON.stringify({ ...message, at: Date.now() }) + '\n' })
  } catch {
    child = undefined
  }
}

async function connect($: EngineInterface): Promise<void> {
  if (child !== undefined) return
  const opened = await $.process.open({ argv: ['bframe-spike', 'bridge'] })
  child = opened.token
  await tell($, { type: 'hello', harness: 'claude', session: await $.session.id(), cwd: await $.session.cwd() })
  void listen($, opened.token)
}

async function listen($: EngineInterface, token: Child): Promise<void> {
  let rest = ''
  try {
    for (;;) {
      const piece = await $.process.read({ token })
      if ('exit' in piece) break
      if (piece.stream !== 'stdout' || !('text' in piece)) continue
      rest += piece.text
      const lines = rest.split('\n')
      rest = lines.pop() ?? ''
      for (const line of lines) hear($, JSON.parse(line))
    }
  } catch {
    // The session is ending, or the bridge is gone.
  }
  if (child === token) {
    child = undefined
    $.ui.status(undefined)
  }
}

function hear($: EngineInterface, message: { type: string; id: number; text: string; known?: boolean }): void {
  if (message.type === 'ready') $.ui.status(message.known ? 'BuildFrame: recording again' : 'BuildFrame: recording')
  if (message.type === 'go') waiting.get(message.id)?.()
  if (message.type === 'submit') {
    expecting = { id: message.id, text: message.text }
    $.prompt.submit({ text: message.text, asUser: true }).then(
      result => {
        if (result.drop !== undefined) void tell($, { type: 'refused', id: message.id, why: result.drop })
      },
      error => void tell($, { type: 'refused', id: message.id, why: String(error) }),
    )
  }
}

export const register: Register = on => {
  on('session.start', async ($, e, next) => {
    await $.command.register({ name: 'bfspike', description: 'Record this session for BuildFrame' })
    const started = await next(e)
    // A session recorded before is picked up again without asking.
    const known = await $.store.get('recorded')
    if (Array.isArray(known) && known.includes(await $.session.id())) await connect($)
    return started
  })

  on('command.run', { command: 'bfspike' }, async $ => {
    await connect($)
    const known = await $.store.get('recorded')
    await $.store.set('recorded', [...(Array.isArray(known) ? known : []), await $.session.id()].slice(-200))
    return {}
  })

  on('prompt.submit', async ($, e, next) => {
    // Something the person typed. If our turn is running, its outcome is no longer ours to claim.
    if (e.origin?.kind !== 'plugin') foreign = true
    return next(e)
  })

  on('turn.start', async ($, e, next) => {
    if (e.agentId !== undefined) return next(e)
    const ours = expecting !== undefined && e.text === expecting.text
    ownTurn = ours ? e.turnId : undefined
    foreign = false
    if (ours) expecting = undefined
    await tell($, { type: 'turn-start', turn: e.turnId, text: e.text, ours })
    return next(e)
  })

  on('turn.complete', async ($, e, next) => {
    if (e.agentId === undefined) {
      const ours = ownTurn === e.turnId
      await tell($, { type: 'turn-end', turn: e.turnId, reason: e.reason, foreign, ...(ours ? { answer: e.answer } : {}) })
    }
    return next(e)
  })

  on('tool.call', { tool: 'Edit' }, async ($, e, next) => {
    const ran = await next(e)
    if (ran.deny === undefined && ran.isError !== true) await tell($, { type: 'edited', path: e.file_path })
    return ran
  })
  on('tool.call', { tool: 'Write' }, async ($, e, next) => {
    const ran = await next(e)
    if (ran.deny === undefined && ran.isError !== true) await tell($, { type: 'edited', path: e.file_path })
    return ran
  })

  on('tool.call', { tool: 'Bash' }, async ($, e, next) => {
    if (child === undefined) return next(e)
    const id = ++calls
    // Wait for the picture before the command, but never for long.
    const ready = new Promise<void>(done => waiting.set(id, done))
    await tell($, { type: 'tool-start', id, command: e.command })
    await Promise.race([ready, $.clock.sleep(300)])
    waiting.delete(id)
    const ran = await next(e)
    await tell($, { type: 'tool-end', id })
    return ran
  })
}
