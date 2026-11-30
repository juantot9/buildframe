import type { HarnessAttachmentIdentity, HarnessAvailability } from './contracts.js';

/**
 * Who stands behind what a Harness reports. Absent means a connector BuildFrame
 * reviewed; `unverified` means an Unverified Integration, whose reports are its
 * own claim. Records written before this field read as reviewed.
 */
export type HarnessTrust = 'unverified';

export interface HarnessConnectionEntry {
  readonly attachmentIdentity: HarnessAttachmentIdentity;
  readonly harnessLabel: string;
  readonly sessionLabel: string;
  readonly trust?: HarnessTrust;
  /**
   * True when the agent's bridge is live in this runtime and can take a
   * direct Message; false for an agent seen before that is gone now.
   */
  readonly connected: boolean;
  readonly availability: HarnessAvailability;
}

export interface HarnessConnectionView {
  readonly kind: 'harness.connection';
  readonly stateVersion: number;
  /** Connected agents first, then by label. */
  readonly harnesses: readonly HarnessConnectionEntry[];
}
