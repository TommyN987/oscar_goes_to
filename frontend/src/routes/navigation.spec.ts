import { expect, it } from 'vitest';
import { gameLinks } from './navigation.ts';

/**
 * Rule 4.5.3 in part: the links follow the phase. Only the pages that exist are linked (P5.1's choices):
 * "Leaderboard" and "Statistics" join at P9.1 and P9.2. The journeys of `e2e/shell.spec.ts` close the rule.
 */
it.each([
	['open', ['Make your picks', 'Your ballot']],
	['locked', ['Your ballot']],
	['complete', ['Your ballot']]
] as const)('a season %s links %j', (phase, labels) => {
	expect(gameLinks(phase).map((link) => link.label)).toEqual(labels);
});

it('rule 4.8.3.4: an upcoming season links no game page', () => {
	expect(gameLinks('upcoming')).toEqual([]);
});

it('"Make your picks" opens the ballot\'s first category, and "Your ballot" is home', () => {
	expect(gameLinks('open')).toEqual([
		{ label: 'Make your picks', route: '/(player)/(named)/picks' },
		{ label: 'Your ballot', route: '/(player)/(named)' }
	]);
});
