import type { ReviewBatchIdentity, ReviewIdentity, ReviewMessageIdentity } from '../reviewing/index.js';
import type {
  HarnessAttachmentIdentity,
  HarnessCommandRejectionReason,
  HarnessConnectionView,
  HarnessHandoffView,
  HarnessInteractionCommand,
  HarnessInteractionCommandRejected,
  HarnessInvocationView,
} from './contracts.js';
import type {
  HarnessAttachmentIndexEntry,
  HarnessHandoffIndexEntry,
  HarnessInvocationIndexEntry,
  PreparedInspection,
} from './internalTypes.js';
import { trustOf } from './destination.js';
import { MAX_PROJECTED_EVIDENCE_IDENTITIES } from './limits.js';
import { cloneFrozen } from './utils.js';

export function rejected(
  command: HarnessInteractionCommand,
  stateVersion: number,
  reason: HarnessCommandRejectionReason,
  blockerIdentities?: readonly string[],
): HarnessInteractionCommandRejected {
  return cloneFrozen({
    kind: 'harness.command.rejected',
    status: 'rejected',
    commandIdentity: command.commandIdentity,
    stateVersion,
    reason,
    ...(blockerIdentities === undefined ? {} : { blockerIdentities: [...blockerIdentities] }),
  });
}

export function unavailableInspection(
  stateVersion: number,
  reviewIdentity: ReviewIdentity,
  reviewBatchIdentity: ReviewBatchIdentity,
  attachmentIdentity: HarnessAttachmentIdentity,
  reason: HarnessCommandRejectionReason,
  blockerIdentities?: readonly string[],
): PreparedInspection {
  return {
    view: cloneFrozen({
      kind: 'harness.review-handoff.inspection',
      status: 'unavailable',
      stateVersion,
      reviewIdentity,
      reviewBatchIdentity,
      attachmentIdentity,
      reason,
      ...(blockerIdentities === undefined ? {} : { blockerIdentities: [...blockerIdentities] }),
    }),
  };
}

export function projectionInvocation(entry: HarnessInvocationIndexEntry): HarnessInvocationView {
  return cloneFrozen({
    invocationIdentity: entry.invocationIdentity,
    handoffIdentity: entry.handoffIdentity,
    attachmentIdentity: entry.attachmentIdentity,
    status: entry.status,
    missingStartEvidence: entry.status === 'awaiting-start',
    missingTerminalEvidence: entry.status === 'awaiting-start' || entry.status === 'active',
    totalEvidence: entry.evidenceIdentities.length,
    evidenceIdentities: entry.evidenceIdentities.slice(-MAX_PROJECTED_EVIDENCE_IDENTITIES),
    interruptionIntentIdentities: [...entry.interruptionIntentIdentities],
    ...(entry.startObservationDeadline === undefined
      ? {}
      : { startObservationDeadline: entry.startObservationDeadline }),
    ...(entry.terminalReason === undefined ? {} : { terminalReason: entry.terminalReason }),
    ...(entry.responseIdentity === undefined ? {} : { responseIdentity: entry.responseIdentity }),
  });
}

export function projectionHandoff(
  entry: HarnessHandoffIndexEntry,
  reviewMessageIdentity: ReviewMessageIdentity | undefined,
): HarnessHandoffView {
  return cloneFrozen({
    handoffIdentity: entry.handoffIdentity,
    reviewBatchIdentity: entry.reviewBatchIdentity,
    ...(reviewMessageIdentity === undefined ? {} : { reviewMessageIdentity }),
    attachmentIdentity: entry.attachmentIdentity,
    commitmentReceiptIdentity: entry.commitmentReceiptIdentity,
    capabilitySnapshotIdentity: entry.capabilitySnapshotIdentity,
    disclosure: entry.disclosure,
    ...trustOf(entry),
  });
}

/** Every known agent with its trust; connected ones first, then by label. */
export function projectionConnections(
  stateVersion: number,
  attachments: readonly HarnessAttachmentIndexEntry[],
  connected: ReadonlySet<HarnessAttachmentIdentity>,
): HarnessConnectionView {
  const harnesses = attachments
    .map(attachment => ({
      attachmentIdentity: attachment.attachmentIdentity,
      harnessLabel: attachment.destination.harnessLabel,
      sessionLabel: attachment.destination.sessionLabel,
      ...trustOf(attachment.destination),
      connected: connected.has(attachment.attachmentIdentity),
      availability: attachment.availability,
    }))
    .sort(
      (left, right) =>
        Number(right.connected) - Number(left.connected) ||
        left.harnessLabel.localeCompare(right.harnessLabel) ||
        left.sessionLabel.localeCompare(right.sessionLabel),
    );
  return cloneFrozen({ kind: 'harness.connection', stateVersion, harnesses });
}
