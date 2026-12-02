import { execFile } from 'node:child_process';
import { mkdir, mkdtemp, rm, writeFile } from 'node:fs/promises';
import { connect } from 'node:net';
import path from 'node:path';
import { promisify } from 'node:util';

import { openWorkspaceRuntimeOwner, type WorkspaceRuntimeOwner } from '@buildframe/workspace/runtime';
import { afterEach, expect, it } from 'vitest';

import type { RuntimeCodeIdentity, RuntimeGeneration } from '../../src/index.js';
import { publicIntegrationEndpoint, startLocalRuntimeServer, type LocalRuntimeServer } from '../../src/launcher.js';

const execFileAsync = promisify(execFile);
let root: string | undefined;
let owner: WorkspaceRuntimeOwner | undefined;
let server: LocalRuntimeServer | undefined;
const originalState = process.env.XDG_STATE_HOME;
const originalRuntime = process.env.XDG_RUNTIME_DIR;

afterEach(async () => {
  await server?.dispose();
  await owner?.dispose();
  if (originalState === undefined) delete process.env.XDG_STATE_HOME;
  else process.env.XDG_STATE_HOME = originalState;
  if (originalRuntime === undefined) delete process.env.XDG_RUNTIME_DIR;
  else process.env.XDG_RUNTIME_DIR = originalRuntime;
  if (root !== undefined) await rm(root, { recursive: true, force: true });
});

/** Sends one line and resolves with the first line back. */
async function exchange(socketPath: string, message: object): Promise<Record<string, unknown>> {
  const socket = connect(socketPath);
  try {
    await new Promise<void>((resolve, reject) => socket.once('connect', resolve).once('error', reject));
    socket.write(`${JSON.stringify(message)}\n`);
    let buffer = '';
    return await new Promise((resolve, reject) => {
      socket.setEncoding('utf8');
      socket.on('data', (chunk: string) => {
        buffer += chunk;
        const newline = buffer.indexOf('\n');
        if (newline >= 0) resolve(JSON.parse(buffer.slice(0, newline)) as Record<string, unknown>);
      });
      socket.once('close', () => reject(new Error('closed before an answer')));
    });
  } finally {
    socket.destroy();
  }
}

/** A real Workspace behind a running runtime server, in a checkout with one change. */
async function start(): Promise<{ readonly owner: WorkspaceRuntimeOwner }> {
  // A short root keeps the owner-private Unix socket inside the disposable fixture.
  root = await mkdtemp('/tmp/buildframe-public-workspace-');
  const checkout = path.join(root, 'checkout');
  await mkdir(checkout);
  process.env.XDG_STATE_HOME = path.join(root, 'state');
  process.env.XDG_RUNTIME_DIR = path.join(root, 'runtime');
  await mkdir(process.env.XDG_RUNTIME_DIR, { mode: 0o700 });
  const git = async (...args: string[]) => await execFileAsync('/usr/bin/git', ['-C', checkout, ...args]);
  await git('init', '-q');
  await git('config', 'user.name', 'BuildFrame Test');
  await git('config', 'user.email', 'neoflow@example.invalid');
  await writeFile(path.join(checkout, 'review.txt'), 'before\n');
  await git('add', 'review.txt');
  await git('commit', '-qm', 'basis');
  await writeFile(path.join(checkout, 'review.txt'), 'after\n');
  const opened = await openWorkspaceRuntimeOwner({ startPath: checkout });
  if (opened.status !== 'ready') throw new Error('Fixture runtime did not open');
  owner = opened.owner;
  server = await startLocalRuntimeServer({
    workspace: owner.workspace,
    runtimeGeneration: 'rtg_00000000-0000-4000-8000-000000000002' as RuntimeGeneration,
    runtimeCodeIdentity: `rtc_${'2'.repeat(64)}` as RuntimeCodeIdentity,
    harnessAdapters: owner.harnessAdapters,
  });
  return { owner };
}

const initialize = (workspace: string, canInterrupt = true, level: 'basic' | 'full' = 'full') => ({
  jsonrpc: '2.0',
  id: 1,
  method: 'buildframe/initialize',
  params: {
    protocolVersion: 1,
    workspace,
    manifest: { name: 'proto-harness', version: '0.0.1', level, canInterrupt },
  },
});

type Workspace = WorkspaceRuntimeOwner['workspace'];
type Interaction = Extract<Awaited<ReturnType<Workspace['read']>>, { kind: 'harness.review-interaction' }>;

/**
 * Attaches a minimal integration at `level` that accepts every Message (and,
 * at the full level, answers it at once), then sends each body in turn and
 * waits until every Message has settled. Returns each preview and the result.
 */
async function sendThrough(
  level: 'basic' | 'full',
  bodies: readonly string[],
): Promise<{ readonly previews: readonly unknown[]; readonly interaction: Interaction }> {
  const fixture = await start();
  const workspace = fixture.owner.workspace;
  const endpoint = publicIntegrationEndpoint(fixture.owner.workspaceIdentity);
  const socket = connect(endpoint.socket);
  await new Promise<void>((resolve, reject) => socket.once('connect', resolve).once('error', reject));
  const send = (message: object) => socket.write(`${JSON.stringify(message)}\n`);
  let buffer = '';
  const ready = new Promise<void>(resolve => {
    socket.setEncoding('utf8');
    socket.on('data', (chunk: string) => {
      buffer += chunk;
      for (let newline = buffer.indexOf('\n'); newline >= 0; newline = buffer.indexOf('\n')) {
        const message = JSON.parse(buffer.slice(0, newline)) as { id?: number; method?: string; params?: unknown };
        buffer = buffer.slice(newline + 1);
        if (message.id === 1) resolve();
        if (message.method !== 'message/deliver') continue;
        const { messageId } = message.params as { messageId: string };
        send({ jsonrpc: '2.0', id: message.id, result: { accepted: true } });
        if (level === 'basic') continue;
        send({ method: 'turn/started', params: { messageId } });
        send({ method: 'turn/ended', params: { messageId, stopReason: 'end_turn', answer: 'Done.' } });
      }
    });
  });
  try {
    send(initialize(endpoint.workspace, true, level));
    await ready;
    const home = await workspace.read({ kind: 'workspace.home', offset: 0, limit: 64 });
    const started = await workspace.execute({
      kind: 'review.current-changes.start',
      commandIdentity: 'public-review-start',
      expectedStateVersion: home.stateVersion,
    });
    if (started.kind !== 'review.current-changes.started' || started.status !== 'accepted')
      throw new Error('no Review');
    const reviewIdentity = started.reviewIdentity;
    const bases = await workspace.read({ kind: 'review.bases', reviewIdentity, offset: 0, limit: 8 });
    const live = bases.status === 'available' ? bases.bases.items.find(item => item.kind === 'live') : undefined;
    if (live === undefined) throw new Error('no live Basis');
    const interaction = async () =>
      await workspace.read({ kind: 'harness.review-interaction', reviewIdentity, offset: 0, limit: 8 });
    const previews: unknown[] = [];
    for (const [index, body] of bodies.entries()) {
      const message = {
        reviewIdentity,
        originReviewBasisIdentity: live.reviewBasisIdentity,
        location: { pathBytesBase64: Buffer.from('review.txt').toString('base64'), line: 1 },
        body,
      } as const;
      const inspection = await workspace.read({ kind: 'harness.review-message.inspect-default', ...message });
      if (inspection.status !== 'available') throw new Error(`no preview: ${inspection.reason}`);
      previews.push(inspection);
      const committed = await workspace.execute({
        kind: 'review.message.commit',
        commandIdentity: `public-message-commit-${index}`,
        expectedStateVersion: inspection.stateVersion,
        ...message,
        attachmentIdentity: inspection.destination.attachmentIdentity,
        inspectionIdentity: inspection.inspectionIdentity,
        acceptedAcknowledgementRequirementIdentities: [],
      });
      expect(committed).toMatchObject({ status: 'accepted' });
      const settled = () =>
        interaction().then(
          view =>
            view.invocations.length === index + 1 &&
            view.invocations.every(item => item.status !== 'awaiting-start' && item.status !== 'active'),
        );
      for (let attempt = 0; attempt < 200 && !(await settled()); attempt += 1) {
        await new Promise(resolve => setTimeout(resolve, 10));
      }
    }
    return { previews, interaction: (await interaction()) as Interaction };
  } finally {
    socket.destroy();
  }
}

it('attaches a public integration to a real Workspace, which validates its manifest', async () => {
  const fixture = await start();
  const endpoint = publicIntegrationEndpoint(fixture.owner.workspaceIdentity);
  for (const canInterrupt of [true, false]) {
    const answer = await exchange(endpoint.socket, initialize(endpoint.workspace, canInterrupt));
    expect(answer).toEqual({ jsonrpc: '2.0', id: 1, result: { protocolVersion: 1, trust: 'unverified' } });
  }
  // The Workspace records the trust, so every view of this agent can say so.
  const connection = await fixture.owner.workspace.read({ kind: 'harness.connection' });
  expect(connection.harnesses).toContainEqual(
    expect.objectContaining({ harnessLabel: 'proto-harness', trust: 'unverified' }),
  );
});

it('records the trust on each Message sent to it, so History keeps it', async () => {
  const { previews, interaction } = await sendThrough('full', ['Why?']);
  expect(previews[0]).toMatchObject({ destination: { harnessLabel: 'proto-harness', trust: 'unverified' } });
  expect(interaction.invocations.map(item => item.status)).toEqual(['ended-normally']);
  expect(interaction.handoffs).toEqual([expect.objectContaining({ trust: 'unverified' })]);
});

it('settles a basic integration’s Messages as not tracked, and never asks before the next', async () => {
  const { previews, interaction } = await sendThrough('basic', ['First?', 'Second?']);
  expect(previews[0]).toMatchObject({
    capability: { evidenceProfile: { start: 'unavailable' }, interruption: { route: 'unavailable' } },
  });
  // An untracked Message is not unresolved, so the second goes straight away.
  expect(previews[1]).toMatchObject({ commitment: { status: 'direct', requirements: [] } });
  expect(interaction.invocations.map(item => item.status)).toEqual(['untracked', 'untracked']);
});
