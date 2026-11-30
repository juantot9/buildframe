import { describe, expect, it } from 'vitest';

import type {
  DefaultReviewMessageInspectionView,
  HarnessConnectionView,
} from '@buildframe/workspace/harness-interaction';
import type { ReviewMessageListItem } from '@buildframe/workspace/projection';

import {
  messageDestinationLabel,
  messagePreviewAssessment,
  messageTrustNote,
} from '../../src/reviewingMessageWords.js';
import type { ReviewingApplicationState } from '../../src/reviewingModel.js';
import { agentIndicator, headerNote } from '../../src/shellChrome.js';
import type { Look } from '../../src/shellLook.js';

/** An Unverified Integration is named as such once in each place, in the muted tone; a reviewed connector never is. */

const look = (ascii = false): Look => ({
  presentation: { ascii, noColor: false },
  reviewingTheme: { inherits: 'quiet-graphite', colors: {} },
  background: 'theme',
  terminalThemeMode: 'dark',
});

function connection(trust: 'unverified' | undefined, connected = true): HarnessConnectionView {
  return {
    kind: 'harness.connection',
    stateVersion: 1,
    harnesses: [
      {
        attachmentIdentity: 'att_a',
        harnessLabel: 'proto-harness',
        sessionLabel: 'Fix the parser',
        ...(trust === undefined ? {} : { trust }),
        connected,
        availability: { status: 'available' },
      },
    ],
  } as unknown as HarnessConnectionView;
}

type Preview = Extract<DefaultReviewMessageInspectionView, { readonly status: 'available' }>;

const preview = (trust: 'unverified' | undefined): Preview =>
  ({
    destination: {
      harnessLabel: 'proto-harness',
      sessionLabel: 'Fix the parser',
      ...(trust === undefined ? {} : { trust }),
    },
    capability: { authority: 'workspace-write' },
    commitment: { status: 'direct' },
  }) as unknown as Preview;

describe('an unverified integration', () => {
  it('reads as unverified beside its name in the header, connected or gone', () => {
    const agent = agentIndicator(look(), connection('unverified'))!;
    expect(agent.text).toBe('● proto-harness');
    expect(headerNote(look(), agent)).toBe(' · unverified');
    expect(headerNote(look(true), agentIndicator(look(true), connection('unverified', false))!)).toBe(' - unverified');
    expect(headerNote(look(), agentIndicator(look(), connection(undefined))!)).toBe('');
  });

  it('says so in the Message preview', () => {
    expect(messageDestinationLabel(preview('unverified').destination)).toBe(
      'proto-harness · unverified · Fix the parser',
    );
    expect(messagePreviewAssessment(preview('unverified'))).toBe(
      'Sends right away. proto-harness may edit your files. BuildFrame hasn’t reviewed it, so what it reports about each turn is its own claim.',
    );
    expect(messageDestinationLabel(preview(undefined).destination)).toBe('proto-harness · Fix the parser');
    expect(messagePreviewAssessment(preview(undefined))).toBe('Sends right away. proto-harness may edit your files.');
  });

  it('keeps it in History from the Handoff, after the agent is gone', () => {
    const item = { reviewMessageIdentity: 'rvm_a' } as unknown as ReviewMessageListItem;
    const state = (trust: 'unverified' | undefined) =>
      ({
        review: {
          harnessInteraction: {
            handoffs: [{ reviewMessageIdentity: 'rvm_a', ...(trust === undefined ? {} : { trust }) }],
            invocations: [],
          },
        },
      }) as unknown as ReviewingApplicationState;
    expect(messageTrustNote(state('unverified'), item)).toBe(
      'Sent to an unverified integration; how its turn went is its own report.',
    );
    expect(messageTrustNote(state(undefined), item)).toBeUndefined();
  });
});
