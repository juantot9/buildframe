import { hasOnlyKeys, isRecord } from '../recordCodec.js';

/** A connector that sees each turn: its start, its end, and how it ended. */
export interface TrackedEvidenceProfile {
  readonly dispatchRejection: 'correlated';
  readonly start: 'correlated';
  readonly normalEnd: 'correlated';
  readonly failure: 'correlated';
  readonly interruption: 'correlated';
  readonly replay: 'unavailable';
}

/**
 * A connector that can only say it took a Message, such as a basic Unverified
 * Integration. Nothing after that is observed, so its Messages settle as
 * `untracked`: no outcome is claimed, and none is unresolved.
 */
export interface UntrackedEvidenceProfile {
  readonly dispatchRejection: 'correlated';
  readonly start: 'unavailable';
  readonly normalEnd: 'unavailable';
  readonly failure: 'unavailable';
  readonly interruption: 'unavailable';
  readonly replay: 'unavailable';
}

export type DirectEvidenceProfile = TrackedEvidenceProfile | UntrackedEvidenceProfile;

/** Interrupting needs a turn to interrupt, so an untracked connector has no route. */
export type DirectInterruption = { readonly route: 'direct-request' } | { readonly route: 'unavailable' };

const PROFILE_KEYS = ['dispatchRejection', 'start', 'normalEnd', 'failure', 'interruption', 'replay'];

/** The evidence profile and interruption route, in their stored key order; undefined when they disagree. */
export function normalizeDirectEvidence(
  profile: unknown,
  interruption: unknown,
): { readonly evidenceProfile: DirectEvidenceProfile; readonly interruption: DirectInterruption } | undefined {
  if (!isRecord(profile) || !hasOnlyKeys(profile, PROFILE_KEYS) || !isRecord(interruption)) return undefined;
  if (!hasOnlyKeys(interruption, ['route']) || profile.dispatchRejection !== 'correlated') return undefined;
  if (profile.replay !== 'unavailable') return undefined;
  const seen = [profile.start, profile.normalEnd, profile.failure, profile.interruption];
  if (seen.every(value => value === 'correlated') && interruption.route === 'direct-request') {
    return {
      evidenceProfile: {
        dispatchRejection: 'correlated',
        start: 'correlated',
        normalEnd: 'correlated',
        failure: 'correlated',
        interruption: 'correlated',
        replay: 'unavailable',
      },
      interruption: { route: 'direct-request' },
    };
  }
  if (seen.every(value => value === 'unavailable') && interruption.route === 'unavailable') {
    return {
      evidenceProfile: {
        dispatchRejection: 'correlated',
        start: 'unavailable',
        normalEnd: 'unavailable',
        failure: 'unavailable',
        interruption: 'unavailable',
        replay: 'unavailable',
      },
      interruption: { route: 'unavailable' },
    };
  }
  return undefined;
}

/** Whether a capability's Messages settle as untracked once taken. */
export function isUntrackedCapability(capability: { readonly evidenceProfile: unknown }): boolean {
  return isRecord(capability.evidenceProfile) && capability.evidenceProfile.start === 'unavailable';
}
