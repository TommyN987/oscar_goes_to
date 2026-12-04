import { redirect } from '@sveltejs/kit';
import { PLAYERS_DEPENDENCY, listPlayers } from '#lib/api/admin.ts';
import { signInPageFor } from '#lib/session/sign-in.ts';
import type { PageLoad } from './$types';

/**
 * Reads every player for the admin (spec rule 4.8.8.1). The server decides who the admin is (spec rule 3.3.3):
 * a player it refuses goes home, and a session it no longer knows ends on sign-in. Any other failure throws.
 */
export const load: PageLoad = async ({ depends, fetch, url }) => {
	depends(PLAYERS_DEPENDENCY);
	const outcome = await listPlayers(fetch);
	if (outcome.kind === 'not-admin') {
		redirect(307, '/');
	}
	if (outcome.kind === 'signed-out') {
		redirect(307, signInPageFor(url, outcome.ended));
	}
	return { players: outcome.players };
};
