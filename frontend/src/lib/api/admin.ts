import type { components } from './schema.d.ts';
import { client } from './client.ts';
import { SERVER_FAILED } from './failure.ts';

/** The key the players page's load depends on, so a removal can read the players again. */
export const PLAYERS_DEPENDENCY = 'app:admin-players';

/** A player as the admin's list shows them (spec rule 4.8.8.1). */
export type AdminPlayer = components['schemas']['AdminPlayer'];

/**
 * How a request for the players ended:
 * - `signed-out` means the request had no live session, and `ended` that it presented one the server no longer knows;
 * - `not-admin` means the player is not the admin (spec rule 3.3.3).
 */
export type PlayersOutcome =
	| { kind: 'listed'; players: AdminPlayer[] }
	| { kind: 'not-admin' }
	| { kind: 'signed-out'; ended: boolean };

/** Reads every player, newest first. Any other failure throws, for the error page to show. */
export async function listPlayers(
	fetch: typeof globalThis.fetch = globalThis.fetch
): Promise<PlayersOutcome> {
	const { data, error, response } = await client.GET('/api/admin/players', { fetch });
	if (data !== undefined) {
		return { kind: 'listed', players: data };
	}
	if (response.status === 401) {
		return { kind: 'signed-out', ended: error?.code === 'session_ended' };
	}
	if (error?.code === 'admin_only') {
		return { kind: 'not-admin' };
	}
	throw new Error(`the players could not be read: ${response.status}`);
}

/**
 * How a request to remove a player ended:
 * - `signed-out` means the request had no live session, and `ended` that it presented one the server no longer knows;
 * - `failed` carries the server's message for any other refusal, or `SERVER_FAILED` when the answer holds none.
 */
export type RemovalOutcome =
	| { kind: 'removed' }
	| { kind: 'failed'; message: string }
	| { kind: 'signed-out'; ended: boolean };

/**
 * Asks the server to remove the player with `playerId` and block their Google account (spec rule 1.6.7).
 * A request that never reaches the server throws.
 */
export async function removePlayer(
	playerId: number,
	fetch: typeof globalThis.fetch = globalThis.fetch
): Promise<RemovalOutcome> {
	const { error, response } = await client.DELETE('/api/admin/players/{player_id}', {
		params: { path: { player_id: playerId } },
		body: {},
		fetch
	});
	if (response.ok) {
		return { kind: 'removed' };
	}
	if (response.status === 401) {
		return { kind: 'signed-out', ended: error?.code === 'session_ended' };
	}
	return { kind: 'failed', message: error?.message ?? SERVER_FAILED };
}
