import type { DefaultReviewMessageInspectionView } from '@buildframe/workspace/harness-interaction';
import type { ReviewMessageListItem, ReviewProjectedQuestionItem } from '@buildframe/workspace/projection';

import { agentName } from './reviewingAgent.js';
import { headMoveNote } from './reviewingHeadMoves.js';
import { messageState, type ReviewingApplicationState } from './reviewingModel.js';
import { messageBadge, type StatusBadge } from './reviewingStatus.js';

/** The words Reviewing uses for where a Message or Question stands. */

export function invocationLifecycleLabel(status: string): string {
  switch (status) {
    case 'awaiting-start':
      return 'Waiting to start';
    case 'active':
      return 'Active';
    case 'rejected':
      return 'Did not start';
    case 'ended-normally':
      return 'Turn ended—no complete Response captured';
    case 'failed':
      return 'Failed';
    case 'interrupted':
      return 'Interrupted';
    case 'unresolved':
      return 'Outcome unknown';
    default:
      return 'Not sent yet';
  }
}

export function stateBadge(state: ReviewingApplicationState, item: ReviewMessageListItem): StatusBadge {
  return messageBadge(messageState(state, item), state.animationFrame, state.presentation.ascii);
}

/** One sentence for a Message without a Response: what is happening and, if stuck, what to do. */
export function messageOutcomeLabel(state: ReviewingApplicationState, item: ReviewMessageListItem): string {
  const agent = agentName(state);
  const lowerAgent = agent === 'The agent' ? 'the agent' : agent;
  const badge = stateBadge(state, item);
  switch (messageState(state, item)) {
    case 'answered':
      return `${badge.glyph} Answered.`;
    case 'working':
      return `${badge.glyph} ${agent} is working on it. Press x to interrupt.`;
    case 'stopping':
      return `${badge.glyph} Asked ${lowerAgent} to stop; waiting for it.`;
    case 'waiting':
      return `${badge.glyph} Waiting for ${lowerAgent} to start.`;
    case 'interrupted':
      return `${badge.glyph} Interrupted before it finished. Press r to send it again.`;
    case 'failed':
      return `${badge.glyph} ${agent} reported an error; its window has the details. Press r to send it again.`;
    case 'not-sent':
      return `${badge.glyph} ${agent} didn’t take this Message. Press r to send it again.`;
    case 'unknown':
      return `${badge.glyph} BuildFrame never heard back about this Message. Check ${lowerAgent}, or press r to send it again.`;
    case 'no-answer':
      return `${badge.glyph} The turn ended without a reply. Press r to send it again.`;
    case 'not-loaded':
      return `${badge.glyph} BuildFrame hasn’t loaded what happened to this Message.`;
    case 'not-tracked':
      return `${badge.glyph} ${agent} took it. It doesn’t report its turns, so check its window for what happened.`;
  }
}

export function questionStateLabel(state: ReviewingApplicationState, item: ReviewProjectedQuestionItem): string {
  if (item.kind === 'question-draft') return `historical draft r${item.revision}`;
  if (item.response !== undefined) return 'Response captured';
  if (item.historicalDisposition !== undefined) return `historical ${item.historicalDisposition}`;
  if (state.review === undefined) return 'Not sent to the agent';
  const handoff = state.review.harnessInteraction.handoffs.find(
    candidate => candidate.reviewBatchIdentity === item.reviewBatchIdentity,
  );
  if (handoff === undefined) return 'Not sent to the agent';
  const invocation = state.review.harnessInteraction.invocations.find(
    candidate => candidate.handoffIdentity === handoff.handoffIdentity,
  );
  if (invocation === undefined) return 'Not sent to the agent';
  return invocationLifecycleLabel(invocation.status);
}

export function responseSize(item: ReviewProjectedQuestionItem): string | undefined {
  if (item.kind !== 'question' || item.response === undefined) return undefined;
  const bytes = item.response.body.totalByteLength;
  return bytes < 1024 ? `${bytes} B` : `${(bytes / 1024).toFixed(1)} KiB`;
}

/** Where a Message goes: the agent, `unverified` for an Unverified Integration, and its session. */
export function messageDestinationLabel(
  destination: Extract<DefaultReviewMessageInspectionView, { readonly status: 'available' }>['destination'],
): string {
  const trust = destination.trust === undefined ? '' : ` · ${destination.trust}`;
  return `${destination.harnessLabel}${trust} · ${destination.sessionLabel}`;
}

export function messagePreviewAssessment(
  preview: Extract<DefaultReviewMessageInspectionView, { readonly status: 'available' }>,
): string {
  // What the agent may do with the Message is shown on every preview; it is the fact the owner acts on.
  const agent = preview.destination.harnessLabel;
  const authorityNote =
    preview.capability.authority === 'workspace-write' ? `${agent} may edit your files` : `${agent} can only read`;
  // A fact about the connection, not a warning: it reads in the same tone.
  const trustNote =
    preview.capability.evidenceProfile.start === 'unavailable'
      ? ' It reports no turns, so History will show this Message as not tracked.'
      : preview.destination.trust === 'unverified'
        ? ' BuildFrame hasn’t reviewed it, so what it reports about each turn is its own claim.'
        : '';
  const assessment = preview.commitment;
  if (assessment.status === 'direct') return `Sends right away. ${authorityNote}.${trustNote}`;
  return `Asks first: an earlier Message here never reported back. ${authorityNote}.${trustNote}`;
}

/** Said under a Message sent to an Unverified Integration, so History keeps who reported its turn. */
export function messageTrustNote(state: ReviewingApplicationState, item: ReviewMessageListItem): string | undefined {
  const handoff = state.review?.harnessInteraction?.handoffs.find(
    candidate => candidate.reviewMessageIdentity === item.reviewMessageIdentity,
  );
  return handoff?.trust === 'unverified'
    ? 'Sent to an unverified integration; how its turn went is its own report.'
    : undefined;
}

/** What changed in the code while a Message was answered, if BuildFrame watched. */
export function codeChangeNote(
  state: ReviewingApplicationState,
  item: ReviewMessageListItem,
): { readonly text: string; readonly glyph: string; readonly changed: boolean } | undefined {
  if (item.changeObservation === undefined) return undefined;
  const glyph = state.presentation.ascii ? '*' : '✎';
  const step = state.review?.history?.steps.find(
    candidate => candidate.to.kind === 'answered' && candidate.to.reviewMessageIdentity === item.reviewMessageIdentity,
  );
  const separator = state.presentation.ascii ? '-' : '·';
  const moved = step?.headMove === undefined ? '' : ` ${separator} ${headMoveNote(step.headMove)}`;
  // Moving HEAD alone forks the observation; when the code is the same, say that first.
  if (step?.headMove !== undefined && step.changes.status === 'unchanged') {
    return { text: `No code changes${moved}`, glyph, changed: false };
  }
  return item.changeObservation.outcome === 'forked'
    ? { text: `${glyph} Code changed while answering${moved}`, glyph, changed: true }
    : { text: 'No code changes', glyph, changed: false };
}
