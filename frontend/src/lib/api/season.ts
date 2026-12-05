import { client } from './client.ts';
import type { components } from './schema.d.ts';

/** The current season: its categories and nominees, its phase, and when picks lock. */
export type Season = components['schemas']['Season'];

/**
 * Reads the current season, the one with the highest ceremony number (spec rule 1.1.4); anyone may read it
 * (spec rule 4.6.2). Null while no season is stored; any other failure throws.
 */
export async function readCurrentSeason(
	fetch: typeof globalThis.fetch = globalThis.fetch
): Promise<Season | null> {
	const { data, error, response } = await client.GET('/api/season', { fetch });
	if (data) {
		return data;
	}
	if (error?.code === 'no_season') {
		return null;
	}
	throw new Error(`The current season answered ${response.status}.`);
}
