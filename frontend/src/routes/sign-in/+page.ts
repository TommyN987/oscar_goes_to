import { readCurrentSeason } from '#lib/api/season.ts';
import { readSignInQuery } from '#lib/session/sign-in.ts';
import type { PageLoad } from './$types';

/**
 * The query's message, and the current season for the dark panel (spec rule 4.8.1.1). A season that cannot be read
 * leaves the panel without one: the page must still render, with its message, while the server fails.
 */
export const load: PageLoad = async ({ fetch, url }) => ({
	...readSignInQuery(url.searchParams),
	season: await readCurrentSeason(fetch).catch(() => null)
});
