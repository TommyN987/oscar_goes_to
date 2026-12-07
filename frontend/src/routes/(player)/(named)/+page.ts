import { error, redirect } from '@sveltejs/kit';
import { readMyBallot } from '#lib/api/ballot.ts';
import { readLiveness } from '#lib/api/health.ts';
import { signInPageFor } from '#lib/session/sign-in.ts';
import type { PageLoad } from './$types';

/**
 * Home. While the season is Upcoming it is the notice (spec rule 4.2.14), which needs nothing but the season the
 * root layout read; while Open it is "Your ballot" (spec rule 4.2.10), with the caller's picks. Otherwise, until
 * P6.5 brings the sealed view, it shows the API's status, read once the root layout's requests are back.
 * A season that could not be read is a server failure, shown as the error page (spec rule 4.8.10.5), as is a ballot
 * that finds no season the root layout found; a session that ended leads to sign-in and back (spec rule 6.4.4).
 */
export const load: PageLoad = async ({ fetch, parent, url }) => {
	const { season, seasonFailed } = await parent();
	if (seasonFailed) {
		error(500, 'The current season could not be read.');
	}
	if (season?.phase === 'upcoming') {
		return { kind: 'upcoming' as const, season };
	}
	if (season?.phase === 'open') {
		const outcome = await readMyBallot(fetch);
		if (outcome.kind === 'signed-out') {
			redirect(307, signInPageFor(url, outcome.ended));
		}
		if (outcome.kind === 'no-season') {
			error(500, 'The ballot found no current season.');
		}
		return { kind: 'ballot' as const, season, ballot: outcome.ballot };
	}
	return { kind: 'status' as const, liveness: await readLiveness(fetch) };
};
