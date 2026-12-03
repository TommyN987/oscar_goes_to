import { client } from './client.ts';
import type { components } from './schema.d.ts';

export type Player = components['schemas']['WhoAmI'];

/**
 * Who a visit acts for. Signed out, `ended` says whether the browser presented a session the server
 * no longer knows (spec rule 4.8.10.4), or none at all.
 */
export type Session = { signedIn: true; player: Player } | { signedIn: false; ended: boolean };

/** Asks the server who is signed in, through the `fetch` a load function passes in. Any failure but 401 throws. */
export async function readSession(fetch: typeof globalThis.fetch): Promise<Session> {
	const { data, error, response } = await client.GET('/api/session', { fetch });
	if (data) {
		return { signedIn: true, player: data };
	}
	if (response.status === 401) {
		return { signedIn: false, ended: error?.code === 'session_ended' };
	}
	throw new Error(`Who am I answered ${response.status}.`);
}

/**
 * Ends the player's sessions on every device (spec rule 3.2.5). A 401 means no live session was left to end,
 * and under D28 its answer has cleared the cookie: either way the player is signed out (finding 7.1 of the P3.2
 * review). Any other failure throws.
 */
export async function signOut(fetch: typeof globalThis.fetch = globalThis.fetch): Promise<void> {
	const { response } = await client.POST('/api/session/sign-out', { body: {}, fetch });
	if (!response.ok && response.status !== 401) {
		throw new Error(`Sign out answered ${response.status}.`);
	}
}
