import type { Ballot } from '#lib/api/ballot.ts';
import type { SeasonCategory, SeasonNominee } from '#lib/api/season.ts';

/** The 24 categories in the season's order, as `seasons/99.toml` gives them. */
const CATEGORIES: readonly (readonly [string, string])[] = [
	['best-picture', 'Best Picture'],
	['directing', 'Directing'],
	['actor-leading', 'Actor in a Leading Role'],
	['actress-leading', 'Actress in a Leading Role'],
	['actor-supporting', 'Actor in a Supporting Role'],
	['actress-supporting', 'Actress in a Supporting Role'],
	['original-screenplay', 'Writing (Original Screenplay)'],
	['adapted-screenplay', 'Writing (Adapted Screenplay)'],
	['casting', 'Casting'],
	['cinematography', 'Cinematography'],
	['costume-design', 'Costume Design'],
	['film-editing', 'Film Editing'],
	['makeup-hairstyling', 'Makeup and Hairstyling'],
	['production-design', 'Production Design'],
	['original-score', 'Music (Original Score)'],
	['original-song', 'Music (Original Song)'],
	['sound', 'Sound'],
	['visual-effects', 'Visual Effects'],
	['animated-feature', 'Animated Feature Film'],
	['international-feature', 'International Feature Film'],
	['documentary-feature', 'Documentary Feature Film'],
	['animated-short', 'Animated Short Film'],
	['live-action-short', 'Live Action Short Film'],
	['documentary-short', 'Documentary Short Film']
];

/** Nominees the fixture's ballot names, by category; every other category holds two plain ones. */
const NAMED: Readonly<Record<string, readonly SeasonNominee[]>> = {
	'best-picture': [
		{ key: 'one-battle', headline: 'One Battle After Another', detail: null },
		{ key: 'sinners', headline: 'Sinners', detail: null }
	],
	'actor-supporting': [
		{ key: 'sean-penn', headline: 'Sean Penn', detail: 'One Battle After Another' },
		{ key: 'delroy-lindo', headline: 'Delroy Lindo', detail: 'Sinners' }
	]
};

function nomineesOf(key: string): SeasonNominee[] {
	return [
		...(NAMED[key] ?? [
			{ key: `${key}-first`, headline: `First of ${key}`, detail: 'A Film' },
			{ key: `${key}-second`, headline: `Second of ${key}`, detail: null }
		])
	];
}

/** The 24 categories of an Open season, each with its nominees. */
export const categories: SeasonCategory[] = CATEGORIES.map(([key, name]) => ({
	key,
	name,
	nominees: nomineesOf(key)
}));

/**
 * The prototype's ballot: a will-win pick in each of the first 8 categories, and 3 favorites among them
 * (spec rule 4.2.11's "8 predictions saved · 3 favorites").
 */
export const eightAndThree: Ballot = {
	ceremony: 99,
	picks: categories.slice(0, 8).map((category) => ({
		category: category.key,
		will_win: category.nominees[0].key,
		should_win: ['best-picture', 'actor-supporting', 'original-screenplay'].includes(category.key)
			? category.nominees[1].key
			: null
	}))
};

/** A ballot with a will-win pick in every category, and no favorite. */
export const complete: Ballot = {
	ceremony: 99,
	picks: categories.map((category) => ({
		category: category.key,
		will_win: category.nominees[0].key,
		should_win: null
	}))
};

/** A ballot with no pick of either kind. */
export const empty: Ballot = { ceremony: 99, picks: [] };
