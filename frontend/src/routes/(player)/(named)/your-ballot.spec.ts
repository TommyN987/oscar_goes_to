import { expect, it } from 'vitest';
import { categories, eightAndThree } from './your-ballot.fixture.ts';
import { ballotSummary, splitByWillWin } from './your-ballot.ts';

it('rule 4.2.10: a category with only a should-win pick sits under Unpicked and shows its favorite', () => {
	const tabs = splitByWillWin(categories, {
		ceremony: 99,
		picks: [
			{ category: 'best-picture', will_win: 'one-battle', should_win: null },
			{ category: 'actor-supporting', will_win: null, should_win: 'delroy-lindo' }
		]
	});

	expect(tabs.yourPicks.map((row) => row.category.key)).toEqual(['best-picture']);
	expect(tabs.yourPicks[0].willWin?.headline).toBe('One Battle After Another');
	expect(tabs.unpicked).toHaveLength(23);
	const favoriteOnly = tabs.unpicked.find((row) => row.category.key === 'actor-supporting');
	expect(favoriteOnly?.willWin).toBeNull();
	expect(favoriteOnly?.shouldWin?.headline).toBe('Delroy Lindo');
});

it('rule 4.2.10: each tab keeps the season’s order, and every category sits in exactly one', () => {
	const tabs = splitByWillWin(categories, eightAndThree);

	expect(tabs.yourPicks.map((row) => row.category.key)).toEqual(
		categories.slice(0, 8).map((category) => category.key)
	);
	expect(tabs.unpicked.map((row) => row.category.key)).toEqual(
		categories.slice(8).map((category) => category.key)
	);
});

it('a pick naming no nominee of its category breaks the precondition, and says so', () => {
	expect(() =>
		splitByWillWin(categories, {
			ceremony: 99,
			picks: [{ category: 'best-picture', will_win: 'sean-penn', should_win: null }]
		})
	).toThrow('The ballot names "sean-penn", which is no nominee of best-picture.');
});

it('rule 4.2.11: the fixture reads "8 predictions saved · 3 favorites"', () => {
	expect(ballotSummary(splitByWillWin(categories, eightAndThree))).toBe(
		'8 predictions saved · 3 favorites'
	);
});

it.each([
	[
		[{ category: 'best-picture', will_win: 'one-battle', should_win: 'sinners' }],
		'1 prediction saved · 1 favorite'
	],
	[
		[{ category: 'best-picture', will_win: null, should_win: 'sinners' }],
		'No predictions yet · 1 favorite'
	],
	[[], 'No predictions yet · 0 favorites']
])('rule 4.2.11: %j reads "%s" (P6.4’s choices)', (picks, summary) => {
	expect(ballotSummary(splitByWillWin(categories, { ceremony: 99, picks }))).toBe(summary);
});

it('rule 4.2.11 sealed: with no prediction saved by the lock, the summary says so, without "yet" (P6.5’s choices)', () => {
	const favoriteOnly = {
		ceremony: 99,
		picks: [{ category: 'best-picture', will_win: null, should_win: 'sinners' }]
	};

	expect(ballotSummary(splitByWillWin(categories, favoriteOnly), { sealed: true })).toBe(
		'No predictions saved · 1 favorite'
	);
	expect(ballotSummary(splitByWillWin(categories, eightAndThree), { sealed: true })).toBe(
		'8 predictions saved · 3 favorites'
	);
});
