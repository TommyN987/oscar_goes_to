import { error, redirect } from '@sveltejs/kit';
import { resolve } from '$app/paths';
import { readMyBallot } from '#lib/api/ballot.ts';
import { signInPageFor } from '#lib/session/sign-in.ts';
import type { LayoutLoad } from './$types';

/**
 * "Make your picks" needs an Open season: in any other phase the player goes home, which shows the Upcoming
 * notice, or, from the lock on, the sealed view P6.5 brings (P6.3's and P6.4's choices). A season that could not
 * be read is a server failure, shown as the error page (spec rule 4.8.10.5); a session that ended leads to sign-in
 * and back (spec rule 6.4.4).
 * The ballot read here seeds the editor once; the layout reads it again at each navigation, which the editor ignores.
 */
export const load: LayoutLoad = async ({ fetch, parent, url }) => {
	const { season, seasonFailed } = await parent();
	if (seasonFailed) {
		error(500, 'The current season could not be read.');
	}
	if (season?.phase !== 'open') {
		redirect(307, resolve('/(player)/(named)'));
	}
	const outcome = await readMyBallot(fetch);
	if (outcome.kind === 'signed-out') {
		redirect(307, signInPageFor(url, outcome.ended));
	}
	if (outcome.kind === 'no-season') {
		redirect(307, resolve('/(player)/(named)'));
	}
	return { season, ballot: outcome.ballot };
};
