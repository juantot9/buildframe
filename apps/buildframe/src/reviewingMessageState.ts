import type { HarnessInvocationView } from '@buildframe/workspace/harness-interaction';
import type { ReviewMessageListItem } from '@buildframe/workspace/projection';

import type { ReviewingApplicationState } from './reviewingModel.js';
import type { MessageState } from './reviewingStatus.js';

/** Where a sent Message stands, read from its Handoff and Invocation. */

export function messageInvocation(
  state: ReviewingApplicationState,
  item: ReviewMessageListItem,
): HarnessInvocationView | undefined {
  const interaction = state.review?.harnessInteraction;
  const handoff = interaction?.handoffs.find(
    candidate => candidate.reviewMessageIdentity === item.reviewMessageIdentity,
  );
  if (handoff === undefined) return undefined;
  return interaction?.invocations.find(candidate => candidate.handoffIdentity === handoff.handoffIdentity);
}

/** A running turn the user asked to stop and the Harness has not yet ended. */
export function messageInterrupting(invocation: HarnessInvocationView | undefined): boolean {
  return (
    (invocation?.status === 'awaiting-start' || invocation?.status === 'active') &&
    invocation.interruptionIntentIdentities.length > 0
  );
}

/** How a sent Message stands; the list, the card and the spinner all read this. */
export function messageState(state: ReviewingApplicationState, item: ReviewMessageListItem): MessageState {
  if (item.response !== undefined) return 'answered';
  const invocation = messageInvocation(state, item);
  // Without its Handoff on screen nothing is known about the turn; never claim one.
  if (invocation === undefined) return 'not-loaded';
  if (messageInterrupting(invocation)) return 'stopping';
  switch (invocation.status) {
    case 'awaiting-start':
      return 'waiting';
    case 'active':
      return 'working';
    case 'interrupted':
      return 'interrupted';
    case 'failed':
      return 'failed';
    case 'rejected':
      return 'not-sent';
    case 'unresolved':
      return 'unknown';
    case 'ended-normally':
      return 'no-answer';
    case 'untracked':
      return 'not-tracked';
  }
}
