import type { PickKind } from '#lib/api/ballot.ts';
import type { SeasonNominee } from '#lib/api/season.ts';

/** What a toggle of each kind reads. */
export const PICK_LABELS: Record<PickKind, string> = {
	will_win: 'Will win',
	should_win: 'Should win'
};

/**
 * A toggle's accessible name: its kind and the nominee's headline, as "Will win: Sean Penn" (spec rule 6.3.1),
 * since a place that names a nominee on one line uses the headline (spec rule 4.1.12). Where another nominee of
 * `category` shares the headline, the second line follows, so no two toggles of a kind share a name.
 * Precondition: two nominees of one category that share a headline differ in their second line, as their rows
 * on screen could not be told apart otherwise; the season file's author keeps it so.
 */
export function toggleName(
	kind: PickKind,
	nominee: SeasonNominee,
	category: readonly SeasonNominee[]
): string {
	const shared = category.some(
		(other) => other.key !== nominee.key && other.headline === nominee.headline
	);
	const detail = shared && nominee.detail !== null ? `, ${nominee.detail}` : '';
	return `${PICK_LABELS[kind]}: ${nominee.headline}${detail}`;
}
