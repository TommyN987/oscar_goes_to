import { expect, it } from 'vitest';
import { gameLinks } from './navigation.ts';

/**
 * Rule 4.5.3 in part: the links follow the phase. Only the pages that exist are linked (P5.1's choices); "Make your
 * picks" joins at P6.3, which closes the rule, and "Leaderboard" and "Statistics" at P9.1 and P9.2.
 */
it.each([
	['open', ['Your ballot']],
	['locked', ['Your ballot']],
	['complete', ['Your ballot']]
] as const)('a season %s links %j', (phase, labels) => {
	expect(gameLinks(phase).map((link) => link.label)).toEqual(labels);
});

it('rule 4.8.3.4: an upcoming season links no game page', () => {
	expect(gameLinks('upcoming')).toEqual([]);
});

it('"Your ballot" is home', () => {
	expect(gameLinks('open')).toEqual([{ label: 'Your ballot', route: '/(player)/(named)' }]);
});
