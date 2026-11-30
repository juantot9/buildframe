import { commitName } from './reviewingHeadMoves.js';
import { historyStepWords, latestHeadMoveStep } from './reviewingHistorySteps.js';
import type { ReviewingApplicationState } from './reviewingModel.js';

/**
 * What an empty comparison says. After HEAD moved during the Review, Live
 * changes compare against the new commit, so the sentence names it, and the
 * way on gets its own line. A move that isn't a commit on top is a caution.
 */
export function emptyChangesSentence(state: ReviewingApplicationState): {
  readonly text: string;
  readonly caution: boolean;
} {
  if (state.review?.source.kind !== 'live')
    return { text: 'No changed files here. [f] shows all files.', caution: false };
  const step = latestHeadMoveStep(state);
  const move = step?.headMove;
  if (step === undefined || move === undefined) {
    return { text: 'No changes since your last commit. [f] shows all files.', caution: false };
  }
  const { label } = historyStepWords(step, state.review.history?.messages ?? []);
  const way =
    step.changes.status === 'changed' ? '[ and ] history shows what changed · [f] all files.' : '[f] shows all files.';
  if (move.kind === 'moved') {
    return {
      text: `No changes since ${commitName(move.to)}. HEAD moved there ${label}, so Live changes compare against it.\n${way}`,
      caution: true,
    };
  }
  const how = move.count === 1 ? 'committed' : `the newest of ${move.count} commits made`;
  return { text: `No changes since ${commitName(move.to)}, ${how} ${label}.\n${way}`, caution: false };
}
