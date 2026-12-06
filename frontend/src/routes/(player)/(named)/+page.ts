import { error } from '@sveltejs/kit';
import { readLiveness } from '#lib/api/health.ts';
import type { PageLoad } from './$types';

/**
 * Home. While the season is Upcoming it is the notice (spec rule 4.2.14), which needs nothing but the season the
 * root layout read; otherwise, until "Your ballot" arrives with P6.4, it shows the API's status, read once the root
 * layout's requests are back.
 * A season that could not be read is a server failure, shown as the error page (spec rule 4.8.10.5).
 */
export const load: PageLoad = async ({ fetch, parent }) => {
	const { season, seasonFailed } = await parent();
	if (seasonFailed) {
		error(500, 'The current season could not be read.');
	}
	if (season?.phase === 'upcoming') {
		return { kind: 'upcoming' as const, season };
	}
	return { kind: 'status' as const, liveness: await readLiveness(fetch) };
};
