import { describe, expect, it } from 'vitest';

import { displayCells } from '../../src/displayCells.js';
import { fitPaneDetail } from '../../src/reviewingPathText.js';

describe('fitting a pane detail', () => {
  it('keeps the file name however narrow the pane, never dropping every word', () => {
    for (const detail of ['since last commit · main.ts', 'PAST · since last commit · src/review.ts', 'a · b · c']) {
      for (let width = 1; width <= displayCells(detail) + 1; width += 1) {
        const fitted = fitPaneDetail(detail, width, '…');
        expect(fitted.length).toBeGreaterThan(0);
        expect(displayCells(fitted)).toBeLessThanOrEqual(width);
      }
    }
    expect(fitPaneDetail('since last commit · main.ts', 10, '…')).toBe('main.ts');
  });
});
