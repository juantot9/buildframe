import type { ReviewedCapabilityManifest } from '@buildframe/workspace/harness-interaction';

import type { PublicIntegrationManifest } from './wire.js';

/** The longest answer kept, the Workspace's one bound for every connector; a longer one is cut to fit. */
export const PUBLIC_ANSWER_MAXIMUM_BYTES: number = 16 * 1024;

/**
 * How long an accepted Message may wait for its turn to start. Accepted means
 * the harness runs it as its own turn once it is free, so this is longer than
 * a reviewed connector's; past it the outcome is unknown, never refused.
 */
export const PUBLIC_NO_START_TIMEOUT_MS: number = 120_000;

/** Ends an answer History keeps only the start of. */
export const CUT_ANSWER_NOTE: string = '\n\n[BuildFrame kept only the start of this answer.]';

/**
 * The answer as History keeps it: whole when it fits and the integration sent
 * all of it; otherwise its start, on a character boundary, and a note that it
 * was cut. A cut answer is still the turn's answer, never dropped.
 */
export function keptAnswer(answer: unknown, truncated: boolean, maximumBytes: number): string | undefined {
  if (typeof answer !== 'string') return undefined;
  if (!truncated && Buffer.byteLength(answer, 'utf8') <= maximumBytes) return answer;
  const room = maximumBytes - Buffer.byteLength(CUT_ANSWER_NOTE, 'utf8');
  let used = 0;
  let end = 0;
  for (const character of answer) {
    const size = Buffer.byteLength(character, 'utf8');
    if (used + size > room) break;
    used += size;
    end += character.length;
  }
  return `${answer.slice(0, end).trimEnd()}${CUT_ANSWER_NOTE}`;
}

/** Every Unverified Integration's implementation identity starts with this. */
export const UNVERIFIED_IMPLEMENTATION_PREFIX: string = 'unverified:';

const UNVERIFIED_LIMITATION =
  'This integration is unverified: BuildFrame has not reviewed it, so what it reports about each turn is its own claim.';
const WRITE_LIMITATION =
  'The harness may modify the workspace with whatever tools its session has; BuildFrame communicates the authority and bounds nothing.';
const DELIVERY_LIMITATION = 'Each Review Message is accepted for the harness to run as its own turn once it is free.';

const TRACKED = {
  evidenceProfile: {
    dispatchRejection: 'correlated',
    start: 'correlated',
    normalEnd: 'correlated',
    failure: 'correlated',
    interruption: 'correlated',
    replay: 'unavailable',
  },
  interruption: { route: 'direct-request' },
} as const;

const UNTRACKED = {
  evidenceProfile: {
    dispatchRejection: 'correlated',
    start: 'unavailable',
    normalEnd: 'unavailable',
    failure: 'unavailable',
    interruption: 'unavailable',
    replay: 'unavailable',
  },
  interruption: { route: 'unavailable' },
} as const;

/**
 * The internal Capability Manifest for a public one. Unverified integrations
 * get the same authority choice a reviewed connector without enforcement has:
 * workspace-write, communicated. Only Review Messages are delivered; a Review
 * of Questions goes to connectors that render it. A basic integration only
 * takes Messages, so its Messages settle as not tracked.
 */
export function unverifiedCapabilityManifest(manifest: PublicIntegrationManifest): ReviewedCapabilityManifest {
  const basic = manifest.level === 'basic';
  return Object.freeze<ReviewedCapabilityManifest>({
    schema: 'neoflow.harness-capabilities/1',
    adapterImplementationIdentity: `${UNVERIFIED_IMPLEMENTATION_PREFIX}${manifest.name}`,
    adapterDisplayName: manifest.name,
    reviewedHostVersions: Object.freeze([manifest.version]),
    capabilities: Object.freeze([
      {
        contractVersion: 1,
        capabilityIdentity: basic
          ? 'unverified-direct-workspace-write-review-basic-v1'
          : 'unverified-direct-workspace-write-review-v1',
        handoffKind: 'submit-review-batch',
        route: 'direct',
        authority: 'workspace-write',
        effectConstraint: { strength: 'communicated', scope: 'harness-tools', limitation: WRITE_LIMITATION },
        ...(basic ? UNTRACKED : TRACKED),
        artifactResultContract: {
          contractVersion: 1,
          contractIdentity: 'unverified-final-answer-v1',
          artifactKind: 'review-response',
          source: 'settled-final-assistant-text',
          completeness: 'all-final-text-blocks-after-correlated-user-message',
          maximumBytes: PUBLIC_ANSWER_MAXIMUM_BYTES,
        },
        noStartTimeoutMs: PUBLIC_NO_START_TIMEOUT_MS,
        knownLimitations: [
          UNVERIFIED_LIMITATION,
          WRITE_LIMITATION,
          DELIVERY_LIMITATION,
          ...(basic
            ? ['This integration reports no turns: BuildFrame can’t tell whether a Message was worked on, or how.']
            : [
                ...(manifest.canInterrupt ? [] : ['This integration cannot interrupt a running turn.']),
                'Normal settlement proves only the turn lifecycle the integration reported, not that the Message was understood or applied.',
              ]),
        ],
      },
    ]),
  });
}
