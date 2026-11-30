import { hasOnlyKeys, isRecord, safeVersion } from '../recordCodec.js';
import type { ReviewBatchIdentity, ReviewIdentity } from '../reviewing/index.js';
import type {
  HarnessAttachmentIdentity,
  HarnessCapabilitySnapshotIdentity,
  HarnessCommitmentReceiptIdentity,
  HarnessHandoffIdentity,
  HarnessInvocationIdentity,
} from './contracts.js';
import { trustOf } from './destination.js';
import { HarnessStateProblem, type HarnessHandoffIndexEntry } from './internalTypes.js';
import {
  ATTACHMENT_PATTERN,
  BATCH_PATTERN,
  HANDOFF_PATTERN,
  INVOCATION_PATTERN,
  RECEIPT_PATTERN,
  REVIEW_PATTERN,
  SHA256_PATTERN,
  SNAPSHOT_PATTERN,
} from './limits.js';

/** One Handoff in the harness index; `trust` is absent for Handoffs to a reviewed connector. */
export function parseHandoffEntry(item: unknown): HarnessHandoffIndexEntry {
  if (
    !isRecord(item) ||
    !hasOnlyKeys(
      item,
      [
        'handoffIdentity',
        'reviewIdentity',
        'reviewBatchIdentity',
        'attachmentIdentity',
        'commitmentReceiptIdentity',
        'capabilitySnapshotIdentity',
        'disclosure',
      ],
      ['invocationIdentity', 'trust'],
    ) ||
    (item.trust !== undefined && item.trust !== 'unverified') ||
    typeof item.handoffIdentity !== 'string' ||
    !HANDOFF_PATTERN.test(item.handoffIdentity) ||
    typeof item.reviewIdentity !== 'string' ||
    !REVIEW_PATTERN.test(item.reviewIdentity) ||
    typeof item.reviewBatchIdentity !== 'string' ||
    !BATCH_PATTERN.test(item.reviewBatchIdentity) ||
    typeof item.attachmentIdentity !== 'string' ||
    !ATTACHMENT_PATTERN.test(item.attachmentIdentity) ||
    typeof item.commitmentReceiptIdentity !== 'string' ||
    !RECEIPT_PATTERN.test(item.commitmentReceiptIdentity) ||
    typeof item.capabilitySnapshotIdentity !== 'string' ||
    !SNAPSHOT_PATTERN.test(item.capabilitySnapshotIdentity) ||
    (item.invocationIdentity !== undefined &&
      (typeof item.invocationIdentity !== 'string' || !INVOCATION_PATTERN.test(item.invocationIdentity))) ||
    !isRecord(item.disclosure) ||
    !hasOnlyKeys(item.disclosure, ['fileCount', 'questionCount', 'byteLength', 'sha256'], ['messageCount']) ||
    !safeVersion(item.disclosure.fileCount) ||
    !safeVersion(item.disclosure.questionCount) ||
    (item.disclosure.messageCount === undefined
      ? item.disclosure.questionCount < 1
      : item.disclosure.messageCount !== 1 || item.disclosure.questionCount !== 0 || item.disclosure.fileCount !== 0) ||
    !safeVersion(item.disclosure.byteLength) ||
    typeof item.disclosure.sha256 !== 'string' ||
    !SHA256_PATTERN.test(item.disclosure.sha256)
  ) {
    throw new HarnessStateProblem();
  }
  return {
    handoffIdentity: item.handoffIdentity as HarnessHandoffIdentity,
    reviewIdentity: item.reviewIdentity as ReviewIdentity,
    reviewBatchIdentity: item.reviewBatchIdentity as ReviewBatchIdentity,
    attachmentIdentity: item.attachmentIdentity as HarnessAttachmentIdentity,
    commitmentReceiptIdentity: item.commitmentReceiptIdentity as HarnessCommitmentReceiptIdentity,
    capabilitySnapshotIdentity: item.capabilitySnapshotIdentity as HarnessCapabilitySnapshotIdentity,
    ...trustOf(item as { readonly trust?: 'unverified' }),
    ...(item.invocationIdentity === undefined
      ? {}
      : { invocationIdentity: item.invocationIdentity as HarnessInvocationIdentity }),
    disclosure: {
      fileCount: item.disclosure.fileCount,
      questionCount: item.disclosure.questionCount,
      ...(item.disclosure.messageCount === undefined ? {} : { messageCount: 1 as const }),
      byteLength: item.disclosure.byteLength,
      sha256: item.disclosure.sha256,
    },
  } satisfies HarnessHandoffIndexEntry;
}
