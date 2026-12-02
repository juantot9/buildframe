import { hasOnlyKeys, isRecord } from '../recordCodec.js';
import type { HarnessAttachmentDestination, HarnessTrust } from './contracts.js';
import { HarnessStateProblem } from './internalTypes.js';
import { boundedLabel } from './utils.js';

export function normalizeDestination(value: unknown): HarnessAttachmentDestination {
  if (
    !isRecord(value) ||
    !hasOnlyKeys(value, ['harnessLabel', 'sessionLabel', 'repositoryLabel', 'canonicalCheckout'], ['trust']) ||
    !boundedLabel(value.harnessLabel) ||
    !boundedLabel(value.sessionLabel) ||
    !boundedLabel(value.repositoryLabel) ||
    !boundedLabel(value.canonicalCheckout) ||
    (value.trust !== undefined && value.trust !== 'unverified')
  ) {
    throw new TypeError('Invalid normalized Harness destination');
  }
  return {
    harnessLabel: value.harnessLabel,
    sessionLabel: value.sessionLabel,
    repositoryLabel: value.repositoryLabel,
    canonicalCheckout: value.canonicalCheckout,
    ...trustOf(value as { readonly trust?: HarnessTrust }),
  };
}

/** The trust a record carries, ready to spread; absent stays absent so older records are unchanged. */
export function trustOf(value: { readonly trust?: HarnessTrust }): { readonly trust?: HarnessTrust } {
  return value.trust === undefined ? {} : { trust: value.trust };
}

/** A stored destination; a bad one is a state problem, not a caller's mistake. */
export function parseDestination(value: unknown): HarnessAttachmentDestination {
  try {
    return normalizeDestination(value);
  } catch {
    throw new HarnessStateProblem();
  }
}
