import type { HarnessEvidenceRefusalReason, HarnessInvocationStatus, NormalizedHarnessEvidence } from './contracts.js';
import type { HarnessInvocationIndexEntry } from './internalTypes.js';
import { MAX_EVIDENCE_PER_INVOCATION } from './limits.js';

/** How one piece of turn evidence moves an Invocation, or why it can't. */
export function applyInvocationEvidence(
  invocation: HarnessInvocationIndexEntry,
  evidence: Exclude<NormalizedHarnessEvidence, { readonly kind: 'harness.availability.observed' }>,
): HarnessInvocationIndexEntry | HarnessEvidenceRefusalReason {
  if (invocation.evidenceIdentities.length >= MAX_EVIDENCE_PER_INVOCATION) {
    return 'state-conflict';
  }
  const terminal = new Set<HarnessInvocationStatus>([
    'rejected',
    'ended-normally',
    'failed',
    'interrupted',
    'unresolved',
    'untracked',
  ]);
  if (evidence.kind === 'harness.invocation.start-observed' || evidence.kind === 'harness.invocation.handed-off') {
    if (invocation.status !== 'awaiting-start') return 'illegal-evidence-order';
    return {
      ...invocation,
      status: evidence.kind === 'harness.invocation.handed-off' ? 'untracked' : 'active',
      evidenceIdentities: [...invocation.evidenceIdentities, evidence.evidenceIdentity],
    };
  }
  if (evidence.kind === 'harness.invocation.rejected') {
    if (invocation.status !== 'awaiting-start') return 'illegal-evidence-order';
    return {
      ...invocation,
      status: 'rejected',
      evidenceIdentities: [...invocation.evidenceIdentities, evidence.evidenceIdentity],
      terminalReason: evidence.reason,
    };
  }
  if (evidence.kind === 'harness.invocation.correlation-lost') {
    if (terminal.has(invocation.status)) return 'conflicting-terminal-evidence';
    return {
      ...invocation,
      status: 'unresolved',
      evidenceIdentities: [...invocation.evidenceIdentities, evidence.evidenceIdentity],
      terminalReason: evidence.reason,
    };
  }
  if (invocation.status !== 'active') {
    return terminal.has(invocation.status) ? 'conflicting-terminal-evidence' : 'illegal-evidence-order';
  }
  return {
    ...invocation,
    status: evidence.outcome,
    evidenceIdentities: [...invocation.evidenceIdentities, evidence.evidenceIdentity],
    ...(evidence.reason === undefined ? {} : { terminalReason: evidence.reason }),
  };
}
