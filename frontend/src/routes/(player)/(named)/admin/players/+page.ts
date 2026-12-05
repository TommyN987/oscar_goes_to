import { redirect } from '@sveltejs/kit';
import { PLAYERS_DEPENDENCY, listBlockedAccounts, listPlayers } from '#lib/api/admin.ts';
import { signInPageFor } from '#lib/session/sign-in.ts';
import type { PageLoad } from './$types';

type Refused = { kind: 'not-admin' } | { kind: 'signed-out'; ended: boolean };

/**
 * The listed outcome of a list read on `url`. The server decides who the admin is (spec rule 3.3.3):
 * a player it refuses goes home, and a session it no longer knows ends on sign-in.
 */
function listedOrLeave<Listed extends { kind: 'listed' }>(
	outcome: Listed | Refused,
	url: URL
): Listed {
	if (outcome.kind === 'not-admin') {
		redirect(307, '/');
	}
	if (outcome.kind === 'signed-out') {
		redirect(307, signInPageFor(url, outcome.ended));
	}
	return outcome;
}

/** Reads every player and every blocked account for the admin (spec rules 4.8.8.1 and 4.8.8.4), at once. */
export const load: PageLoad = async ({ depends, fetch, url }) => {
	depends(PLAYERS_DEPENDENCY);
	const [players, blocked] = await Promise.all([listPlayers(fetch), listBlockedAccounts(fetch)]);
	return {
		players: listedOrLeave(players, url).players,
		blocked: listedOrLeave(blocked, url).accounts
	};
};
