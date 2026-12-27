import { mkdir, readFile, writeFile } from 'node:fs/promises'
import { homedir } from 'node:os'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { type ExtensionAPI, type ExtensionContext, getAgentDir } from '@earendil-works/pi-coding-agent'
import { Bridge } from './bridge.ts'

// This file only reports what happens and submits what it is given.
// Everything that decides anything is in `bframe bridge`.

/** The entry in Pi's session that says it is recorded. Pi never shows entries like this to the model. */
const RECORDED = 'buildframe'
/** A message Pi took starts its turn well before this, unless Pi could not start one. */
const NO_START_MS = 10_000

const SHELLS = new Set(['bash', 'powershell'])
const EDITORS = new Set(['edit', 'write'])

const sleep = (ms: number) => new Promise<void>(done => setTimeout(done, ms).unref())

/** The folders where every session is recorded. */
const alwaysFile = () => join(getAgentDir(), 'buildframe.json')

async function alwaysFolders(): Promise<string[]> {
  try {
    const { always } = JSON.parse(await readFile(alwaysFile(), 'utf8'))
    return Array.isArray(always) ? always.filter(folder => typeof folder === 'string') : []
  } catch {
    return []
  }
}

async function keepAlways(folder: string, wanted: boolean): Promise<void> {
  const known = await alwaysFolders()
  if (known.includes(folder) === wanted) return
  const always = wanted ? [...known, folder] : known.filter(other => other !== folder)
  await mkdir(dirname(alwaysFile()), { recursive: true })
  await writeFile(alwaysFile(), JSON.stringify({ always }, null, 2) + '\n')
}

/** Where Pi's own tools find this path. */
function whole(path: string, cwd: string): string {
  if (path.startsWith('file://')) {
    try {
      return fileURLToPath(path)
    } catch {
      return path
    }
  }
  return resolve(cwd, path.replace(/^~(?=$|[\\/])/, () => homedir()))
}

function textOf(content: unknown): string {
  if (typeof content === 'string') return content
  if (!Array.isArray(content)) return ''
  return content.flatMap(part => (part?.type === 'text' ? [String(part.text)] : [])).join('\n')
}

export default function buildframe(pi: ExtensionAPI): void {
  let bridge: Bridge | undefined
  let connecting: Promise<string | undefined> | undefined

  /** The text of the running turn. Kept when nothing records, as recording can start in the middle. */
  let turn: string | undefined
  let ownTurn = false
  /** Pi announces the message that started the run too. */
  let startAnnounced = false
  /** Messages waiting to join the running turn. The others Pi holds get a turn of their own. */
  let steering = 0
  let last: { text: string; reason: string } | undefined

  /** Our message, from being given to us until its turn starts. */
  let ours: { text: string; sent: boolean; overtaken: boolean } | undefined

  /** Pi runs the tools of one message at once. */
  const editing = new Map<string, string>()
  const shells = new Set<string>()

  function show(ctx: ExtensionContext, text: string | undefined): void {
    ctx.ui.setStatus('buildframe', text === undefined ? undefined : ctx.ui.theme.fg('dim', text))
  }

  function refuse(): void {
    ours = undefined
    bridge?.tell({ type: 'refused' })
  }

  /** Enters the message once Pi is free, and only once. */
  async function submit(ctx: ExtensionContext, text: string): Promise<void> {
    const mine = { text, sent: false, overtaken: false }
    ours = mine
    while (!ctx.isIdle()) {
      await sleep(100)
      if (ours !== mine) return
    }
    mine.sent = true
    pi.sendUserMessage(text)
    // Pi does not tell us when it could not start, for example with no model or an expired login.
    for (let idle = 0; idle < NO_START_MS; idle = ctx.isIdle() ? idle + 250 : 0) {
      await sleep(250)
      if (ours !== mine) return
    }
    refuse()
  }

  function connect(ctx: ExtensionContext): Promise<string | undefined> {
    connecting ??= start(ctx).finally(() => (connecting = undefined))
    return connecting
  }

  /** Gives the reason when it cannot record. */
  async function start(ctx: ExtensionContext): Promise<string | undefined> {
    if (bridge !== undefined) return undefined
    const opened = await Bridge.open(ctx.sessionManager.getSessionId(), ctx.cwd, {
      submit: text => void submit(ctx, text).catch(() => undefined),
      problem: why => ctx.ui.notify(`BuildFrame: ${why}`, 'warning'),
      lost: () => {
        bridge = undefined
        ours = undefined
        show(ctx, 'bframe stopped recording · /buildframe')
      },
    })
    if (typeof opened === 'string') return opened
    bridge = opened
    if (turn !== undefined) bridge.tell({ type: 'turn-start', text: turn })
    const problem = await opened.ready
    if (problem !== undefined) bridge = undefined
    else if (bridge === opened) show(ctx, 'bframe')
    return problem
  }

  async function disconnect(ctx: ExtensionContext): Promise<void> {
    await connecting
    // A message still waiting for Pi to be free was never entered.
    if (ours?.sent === false) refuse()
    ours = undefined
    const closing = bridge
    bridge = undefined
    show(ctx, undefined)
    await closing?.close()
  }

  /** The turn's first picture comes before the agent works, or its first edit would count as the person's. */
  async function turnStarts(text: string, own: boolean): Promise<void> {
    turn = text
    ownTurn = own
    last = undefined
    await bridge?.settled({ type: 'turn-start', text })
  }

  function turnEnds(aborted: boolean): void {
    const reason =
      aborted || last?.reason === 'aborted'
        ? 'stopped'
        : last === undefined || last.reason === 'error'
          ? 'failed'
          : 'answer'
    // Only the answer to a message from BuildFrame leaves the session.
    bridge?.tell({ type: 'turn-end', reason, ...(ownTurn ? { answer: last?.text } : {}) })
    turn = undefined
    ownTurn = false
  }

  pi.on('session_start', async (_event, ctx) => {
    // Without a screen or a program behind it, this is a single run, often another agent's helper.
    if (!ctx.hasUI) return
    // A session recorded before goes on by itself, and so does a folder the person chose. The entry
    // names its session, because a fork begins with a copy of the entries.
    const id = ctx.sessionManager.getSessionId()
    let recorded = false
    for (const entry of ctx.sessionManager.getEntries()) {
      if (entry.type !== 'custom' || entry.customType !== RECORDED) continue
      const data = entry.data as { session?: string; on?: boolean } | undefined
      if (data?.session === id) recorded = data.on === true
    }
    if (!recorded && !(await alwaysFolders()).includes(ctx.cwd)) return
    // Pi does not wait for this: a turn that begins first is reported once the bridge is there.
    void connect(ctx).then(problem => {
      if (problem !== undefined) ctx.ui.notify(problem, 'warning')
    })
  })

  pi.on('session_shutdown', (_event, ctx) => disconnect(ctx))

  pi.registerCommand('buildframe', {
    description: 'Record this session, to review its changes in BuildFrame [always|off]',
    getArgumentCompletions: prefix =>
      ['always', 'off'].filter(word => word.startsWith(prefix)).map(word => ({ value: word, label: word })),
    handler: async (args, ctx) => {
      const word = args.trim().toLowerCase()
      const session = ctx.sessionManager.getSessionId()
      if (word === 'off') {
        pi.appendEntry(RECORDED, { session, on: false })
        await keepAlways(ctx.cwd, false)
        await disconnect(ctx)
        ctx.ui.notify('BuildFrame stopped recording this session.', 'info')
        return
      }
      if (word !== '' && word !== 'always') {
        ctx.ui.notify('Use /buildframe, /buildframe always or /buildframe off.', 'warning')
        return
      }
      const problem = await connect(ctx)
      if (problem !== undefined) {
        ctx.ui.notify(problem, 'error')
        return
      }
      pi.appendEntry(RECORDED, { session, on: true })
      if (word === 'always') await keepAlways(ctx.cwd, true)
      ctx.ui.notify(
        word === 'always'
          ? 'BuildFrame records every session in this folder from now on. Run bframe to review.'
          : 'BuildFrame is recording this session. Run bframe in another pane to review.',
        'info',
      )
    },
  })

  pi.on('input', event => {
    if (event.streamingBehavior === undefined) {
      if (ours?.sent === true && event.source !== 'extension') ours.overtaken = true
      return
    }
    if (event.streamingBehavior === 'steer') steering += 1
    bridge?.tell({ type: 'typed', text: event.text })
  })

  pi.on('before_agent_start', async event => {
    // Another extension can start a run without a message from the person.
    const text = event.messageType === 'custom' ? textOf(event.message.content) || event.message.customType : event.prompt
    const own = ours?.sent === true && event.messageType !== 'custom' && text === ours.text
    if (own) ours = undefined
    // The person was faster. Pi does not take a second message then.
    else if (ours?.overtaken === true) refuse()
    startAnnounced = event.messageType === 'custom'
    steering = 0
    editing.clear()
    shells.clear()
    await turnStarts(text, own)
  })

  pi.on('message_start', async event => {
    if (event.message.role !== 'user' || turn === undefined) return
    if (!startAnnounced) {
      startAnnounced = true
      return
    }
    // Pi delivers the messages that join a turn before those that wait for its end.
    if (steering > 0) {
      steering -= 1
      return
    }
    // A bridge that is told of a new turn ends the one before. Ours has an answer to give first.
    if (ownTurn) turnEnds(false)
    await turnStarts(textOf(event.message.content), false)
  })

  pi.on('message_end', event => {
    const { message } = event
    if (message.role === 'assistant') last = { text: textOf(message.content), reason: message.stopReason }
  })

  // Only this says that Pi will not go on by itself, to retry or to make room.
  pi.on('agent_settled', event => {
    if (turn !== undefined) turnEnds(event.aborted === true)
  })

  pi.on('tool_call', async (event, ctx) => {
    // An error here would stop the tool, so nothing in it may throw.
    const input = event.input as { path?: unknown; command?: unknown }
    if (EDITORS.has(event.toolName) && typeof input.path === 'string') {
      editing.set(event.toolCallId, whole(input.path, ctx.cwd))
    }
    if (SHELLS.has(event.toolName) && typeof input.command === 'string') {
      shells.add(event.toolCallId)
      // What changes after this belongs to the command, so the picture comes first.
      await bridge?.settled({ type: 'shell-start', command: input.command })
    }
  })

  // Unlike tool_result, this also comes for a call that was blocked.
  pi.on('tool_execution_end', event => {
    if (editing.has(event.toolCallId)) {
      // The picture taken now can already hold the edits that are still running.
      if (!event.isError) bridge?.tell({ type: 'edited', paths: [...new Set(editing.values())] })
      editing.delete(event.toolCallId)
    }
    // Commands that ran at once cannot be told apart, so the last one to end speaks for all.
    if (shells.delete(event.toolCallId) && shells.size === 0) bridge?.tell({ type: 'shell-end' })
  })
}
