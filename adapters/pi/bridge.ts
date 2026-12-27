import { type ChildProcess, execFile, spawn } from 'node:child_process'
import { homedir } from 'node:os'
import { join } from 'node:path'

// Finds `bframe`, starts `bframe bridge` and carries lines both ways. The lines are listed in
// crates/bridge/src/lib.rs.

/** What this adapter speaks. */
const PROTOCOL = 3

export interface Heard {
  /** Enter this as the person's message. */
  submit(text: string): void
  /** Something the person should know. */
  problem(why: string): void
  /** The bridge is gone, and nobody asked it to go. */
  lost(): void
}

const sleep = (ms: number) => new Promise<void>(done => setTimeout(done, ms).unref())

function version(program: string): Promise<string | undefined> {
  return new Promise(done => {
    execFile(program, ['--version'], { timeout: 5000, windowsHide: true }, (error, stdout) =>
      done(error === null ? stdout : undefined),
    )
  })
}

/** A terminal opened before the install does not have its folder on the PATH, so the usual ones are tried too. */
async function findProgram(): Promise<{ program?: string; old: boolean }> {
  const own = process.env.BFRAME_BIN
  const usual =
    process.platform === 'win32'
      ? [join(homedir(), '.cargo', 'bin', 'bframe.exe')]
      : [
          join(homedir(), '.cargo/bin/bframe'),
          join(homedir(), '.local/bin/bframe'),
          '/opt/homebrew/bin/bframe',
          '/usr/local/bin/bframe',
        ]
  let old = false
  for (const program of own !== undefined ? [own] : ['bframe', ...usual]) {
    const said = await version(program)
    if (said === undefined) continue
    if (/^bframe \d/.test(said)) return { program, old }
    // The first BuildFrame also had a `bframe`, without a bridge.
    old = true
  }
  return { old }
}

export class Bridge {
  private waits = 0
  private readonly waiting = new Map<number, (waited: boolean) => void>()
  private readonly gone: Promise<void>
  private closing = false
  private alive = true
  private answered: (problem: string | undefined) => void = () => undefined
  /** Settles with what the bridge said first: a problem, or nothing when it records. */
  readonly ready = new Promise<string | undefined>(done => (this.answered = done))

  private constructor(
    private readonly child: ChildProcess,
    private readonly heard: Heard,
  ) {
    this.gone = new Promise(done => {
      const end = () => {
        if (!this.alive) return
        this.alive = false
        this.answered('BuildFrame could not start.')
        for (const go of this.waiting.values()) go(false)
        done()
        if (!this.closing) heard.lost()
      }
      child.once('error', end)
      child.once('close', end)
    })
    // Writing to a bridge that just left is not worth more than its `close`.
    child.stdin?.on('error', () => undefined)
    let rest = ''
    child.stdout?.setEncoding('utf8').on('data', (piece: string) => {
      const lines = (rest + piece).split('\n')
      rest = lines.pop() ?? ''
      for (const line of lines) this.hear(line)
    })
  }

  static async open(session: string, cwd: string, heard: Heard): Promise<Bridge | string> {
    const { program, old } = await findProgram()
    if (program === undefined) {
      return old
        ? 'The BuildFrame on this computer is too old. Update it, then run /buildframe again.'
        : 'BuildFrame is not installed. bframe was not on the PATH or in the usual folders.'
    }
    const child = spawn(program, ['bridge'], { cwd, stdio: ['pipe', 'pipe', 'ignore'], windowsHide: true })
    const bridge = new Bridge(child, heard)
    bridge.tell({ type: 'hello', harness: 'pi', session, cwd, protocol: PROTOCOL })
    return bridge
  }

  private hear(line: string): void {
    let message: { type?: string; id?: number; text?: string; why?: string; protocol?: number }
    try {
      message = JSON.parse(line)
    } catch {
      return
    }
    if (message.type === 'ready') {
      this.answered(undefined)
      // A bframe from before this adapter still records, but not all of it: say so rather than fail quietly.
      if ((message.protocol ?? 0) < PROTOCOL) {
        this.heard.problem('bframe is older than its Pi extension. Update bframe, then start a new session.')
      }
    }
    if (message.type === 'problem') {
      // It ends by itself after this, and its reason has been given.
      this.closing = true
      this.answered(message.why ?? 'BuildFrame cannot record here.')
    }
    if (message.type === 'notice') this.heard.problem(message.why ?? 'BuildFrame missed a picture.')
    if (message.type === 'go' && message.id !== undefined) this.waiting.get(message.id)?.(true)
    if (message.type === 'submit' && message.text !== undefined) this.heard.submit(message.text)
  }

  tell(message: Record<string, unknown>): void {
    if (this.alive && !this.closing) this.child.stdin?.write(JSON.stringify(message) + '\n')
  }

  /** Tells the bridge and waits until it has taken its picture. It never waits for long. */
  async settled(message: Record<string, unknown>): Promise<void> {
    if (!this.alive || this.closing) return
    const id = ++this.waits
    const ready = new Promise<boolean>(done => this.waiting.set(id, done))
    this.tell({ ...message, id })
    const waited = (await Promise.race([ready, sleep(500)])) === true
    this.waiting.delete(id)
    if (message.type === 'turn-start') this.tell({ type: 'turn-released', id, waited })
  }

  /** Closing its input lets the bridge save and leave by itself. The next one must not start before that. */
  async close(): Promise<void> {
    this.closing = true
    this.child.stdin?.end()
    await Promise.race([this.gone, sleep(2000)])
  }
}
