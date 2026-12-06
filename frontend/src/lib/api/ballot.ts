import { client } from './client.ts';
import { SERVER_FAILED } from './failure.ts';
import type { components, operations } from './schema.d.ts';

/** The signed-in player's picks in the current season, by the keys the current season gives. */
export type Ballot = components['schemas']['Ballot'];

/** The two questions a player answers per category. */
export type PickKind = operations['set_or_clear_pick']['parameters']['path']['kind'];

/**
 * How a read of the ballot ended:
 * - `no-season` while no season is stored;
 * - `signed-out` means the request had no live session, and `ended` that it presented one the server no longer knows,
 *   so the page can send the player to sign in again (spec rule 6.4.4).
 */
export type BallotOutcome =
	| { kind: 'ballot'; ballot: Ballot }
	| { kind: 'no-season' }
	| { kind: 'signed-out'; ended: boolean };

/** Reads the signed-in player's picks in the current season (spec rule 1.2.6). Any other failure throws. */
export async function readMyBallot(
	fetch: typeof globalThis.fetch = globalThis.fetch
): Promise<BallotOutcome> {
	const { data, error, response } = await client.GET('/api/ballot', { fetch });
	if (data) {
		return { kind: 'ballot', ballot: data };
	}
	if (response.status === 401) {
		return { kind: 'signed-out', ended: error?.code === 'session_ended' };
	}
	if (error?.code === 'no_season') {
		return { kind: 'no-season' };
	}
	throw new Error(`Get my ballot answered ${response.status}.`);
}

/**
 * How a pick write ended (spec rule 4.2.18):
 * - `locked` means the lock has passed, so the ballot turns read-only (spec rule 6.4.3);
 * - `signed-out` means the request had no live session, and `ended` that it presented one the server no longer knows;
 * - `failed` carries the server's message for any other refusal, or `SERVER_FAILED` when the answer holds none.
 */
export type PickOutcome =
	| { kind: 'saved' }
	| { kind: 'locked' | 'failed'; message: string }
	| { kind: 'signed-out'; ended: boolean };

/**
 * Sets the signed-in player's pick of `kind` in `category` to `nominee`, or clears it with `null`.
 * A request that never reaches the server throws.
 */
export async function setPick(
	category: string,
	kind: PickKind,
	nominee: string | null,
	fetch: typeof globalThis.fetch = globalThis.fetch
): Promise<PickOutcome> {
	const { error, response } = await client.PUT('/api/ballot/{category}/{kind}', {
		params: { path: { category, kind } },
		body: { nominee },
		fetch
	});
	if (response.ok) {
		return { kind: 'saved' };
	}
	if (response.status === 401) {
		return { kind: 'signed-out', ended: error?.code === 'session_ended' };
	}
	if (error?.code === 'locked') {
		return { kind: 'locked', message: error.message };
	}
	return { kind: 'failed', message: error?.message ?? SERVER_FAILED };
}
