import { readCurrentSeason } from '#lib/api/season.ts';
import type { PageLoad } from './$types';

/** The current season for the dark panel, which the name step shares with sign-in (spec rule 4.5.2). */
export const load: PageLoad = async ({ fetch }) => ({
	season: await readCurrentSeason(fetch).catch(() => null)
});
