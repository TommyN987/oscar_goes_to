import { client } from './client.ts';
import { SERVER_FAILED } from './failure.ts';

/**
 * How a request to set the display name ended:
 * - `taken` and `invalid` carry the message the name step shows beside the field (spec rule 4.8.2.3);
 * - `signed-out` means the request had no live session, and `ended` that it presented one the server no longer knows;
 * - `failed` carries the server's message for any other refusal, or `SERVER_FAILED` when the answer holds none.
 */
export type DisplayNameOutcome =
	| { kind: 'saved' }
	| { kind: 'taken' | 'invalid' | 'failed'; message: string }
	| { kind: 'signed-out'; ended: boolean };

/** Asks the server to give the signed-in player `displayName`. A request that never reaches the server throws. */
export async function setDisplayName(
	displayName: string,
	fetch: typeof globalThis.fetch = globalThis.fetch
): Promise<DisplayNameOutcome> {
	const { error, response } = await client.PUT('/api/account/display-name', {
		body: { display_name: displayName },
		fetch
	});
	if (response.ok) {
		return { kind: 'saved' };
	}
	// An answer from something other than the API, such as an empty 503 or a proxy's page, holds no `ApiError`:
	// openapi-fetch then gives `undefined` or the body's text, whose `code` and `message` read as `undefined`.
	if (response.status === 401) {
		return { kind: 'signed-out', ended: error?.code === 'session_ended' };
	}
	if (error?.code === 'display_name_taken') {
		return { kind: 'taken', message: error.message };
	}
	if (error?.code === 'display_name_invalid') {
		return { kind: 'invalid', message: error.message };
	}
	return { kind: 'failed', message: error?.message ?? SERVER_FAILED };
}

/**
 * How a request to delete the account ended:
 * - `signed-out` means the request had no live session, and `ended` that it presented one the server no longer knows;
 * - `failed` carries the server's message for any other refusal, or `SERVER_FAILED` when the answer holds none.
 */
export type DeletionOutcome =
	| { kind: 'deleted' }
	| { kind: 'failed'; message: string }
	| { kind: 'signed-out'; ended: boolean };

/**
 * Asks the server to delete the signed-in player's account, which also clears the session cookie (spec rule 1.6.6).
 * A request that never reaches the server throws.
 */
export async function deleteAccount(
	fetch: typeof globalThis.fetch = globalThis.fetch
): Promise<DeletionOutcome> {
	const { error, response } = await client.DELETE('/api/account', { body: {}, fetch });
	if (response.ok) {
		return { kind: 'deleted' };
	}
	if (response.status === 401) {
		return { kind: 'signed-out', ended: error?.code === 'session_ended' };
	}
	return { kind: 'failed', message: error?.message ?? SERVER_FAILED };
}
