import type {
  HarnessAttachmentIdentity,
  HarnessAvailability,
  HarnessInvocationIdentity,
  NormalizedReviewResponseResult,
} from './contracts.js';

/** What a connector reports, normalized; each kind moves one Attachment or Invocation. */
export type NormalizedHarnessEvidence =
  | {
      readonly kind: 'harness.availability.observed';
      readonly evidenceIdentity: string;
      readonly attachmentIdentity: HarnessAttachmentIdentity;
      readonly availability: HarnessAvailability;
    }
  | {
      readonly kind: 'harness.invocation.start-observed';
      readonly evidenceIdentity: string;
      readonly attachmentIdentity: HarnessAttachmentIdentity;
      readonly invocationIdentity: HarnessInvocationIdentity;
    }
  | {
      readonly kind: 'harness.invocation.terminal-observed';
      readonly evidenceIdentity: string;
      readonly attachmentIdentity: HarnessAttachmentIdentity;
      readonly invocationIdentity: HarnessInvocationIdentity;
      readonly outcome: 'ended-normally' | 'failed' | 'interrupted';
      readonly result?: NormalizedReviewResponseResult;
      readonly reason?: 'harness-failed' | 'effect-constraint-failed' | 'interruption-observed';
    }
  | {
      readonly kind: 'harness.invocation.rejected';
      readonly evidenceIdentity: string;
      readonly attachmentIdentity: HarnessAttachmentIdentity;
      readonly invocationIdentity: HarnessInvocationIdentity;
      readonly reason: 'harness-rejected' | 'host-unavailable' | 'capability-withdrawn';
    }
  | {
      readonly kind: 'harness.invocation.correlation-lost';
      readonly evidenceIdentity: string;
      readonly attachmentIdentity: HarnessAttachmentIdentity;
      readonly invocationIdentity: HarnessInvocationIdentity;
      readonly reason: 'attachment-lost' | 'correlation-lost' | 'terminal-evidence-lost';
    }
  | {
      /** An untracked connector took the Message; nothing more will be observed. */
      readonly kind: 'harness.invocation.handed-off';
      readonly evidenceIdentity: string;
      readonly attachmentIdentity: HarnessAttachmentIdentity;
      readonly invocationIdentity: HarnessInvocationIdentity;
    };
