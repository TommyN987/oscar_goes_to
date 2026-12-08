import type { Ballot } from '#lib/api/ballot.ts';
import type { SeasonCategory, SeasonNominee } from '#lib/api/season.ts';

/** One row of "Your ballot": a category with its picks, `null` where it has none of a kind (spec rule 4.2.10). */
export type BallotRow = {
	category: Pick<SeasonCategory, 'key' | 'name'>;
	willWin: SeasonNominee | null;
	shouldWin: SeasonNominee | null;
};

/** One tab of "Your ballot": its name, its rows, and what it reads without any (rule 6.4.5). */
export type BallotTab = { name: string; rows: readonly BallotRow[]; empty: string };

/** The two tabs of "Your ballot", split by will-win pick, each in the season's order (spec rule 4.2.10). */
export type BallotTabs = { yourPicks: BallotRow[]; unpicked: BallotRow[] };

/**
 * Splits the season's categories by whether the ballot holds a will-win pick in each; a favorite alone leaves its
 * category under Unpicked (spec rule 4.2.10). Every category lands in exactly one tab.
 * Precondition: every pick names a nominee of its category, as the server's ballot does.
 */
export function splitByWillWin(categories: readonly SeasonCategory[], ballot: Ballot): BallotTabs {
	const tabs: BallotTabs = { yourPicks: [], unpicked: [] };
	for (const category of categories) {
		const picks = ballot.picks.find((entry) => entry.category === category.key);
		const row: BallotRow = {
			category: { key: category.key, name: category.name },
			willWin: nomineeOf(category, picks?.will_win ?? null),
			shouldWin: nomineeOf(category, picks?.should_win ?? null)
		};
		(row.willWin === null ? tabs.unpicked : tabs.yourPicks).push(row);
	}
	return tabs;
}

function nomineeOf(category: SeasonCategory, key: string | null): SeasonNominee | null {
	if (key === null) {
		return null;
	}
	const nominee = category.nominees.find((candidate) => candidate.key === key);
	if (nominee === undefined) {
		throw new Error(`The ballot names "${key}", which is no nominee of ${category.key}.`);
	}
	return nominee;
}

/**
 * The summary under the numeral: will-win picks, then favorites, across both tabs (spec rule 4.2.11);
 * "No predictions yet" while no category has a will-win pick (P6.4's choices), and "No predictions saved" once the
 * ballot is sealed, when no more can come (P6.5's choices).
 */
export function ballotSummary(
	tabs: BallotTabs,
	{ sealed = false }: { sealed?: boolean } = {}
): string {
	const predictions = tabs.yourPicks.length;
	const favorites = [...tabs.yourPicks, ...tabs.unpicked].filter(
		(row) => row.shouldWin !== null
	).length;
	const saved =
		predictions === 0
			? sealed
				? 'No predictions saved'
				: 'No predictions yet'
			: `${predictions} ${predictions === 1 ? 'prediction' : 'predictions'} saved`;
	return `${saved} · ${favorites} ${favorites === 1 ? 'favorite' : 'favorites'}`;
}
