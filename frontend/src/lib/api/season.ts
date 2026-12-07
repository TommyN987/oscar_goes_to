import { client } from './client.ts';
import type { components } from './schema.d.ts';

/** The current season: its categories and nominees, its phase, and when picks lock. */
export type Season = components['schemas']['Season'];

/** One category of the season, with its nominees in the season's order. */
export type SeasonCategory = components['schemas']['SeasonCategory'];

/** A nominee as a row shows it, in two lines (spec rule 4.1.12). */
export type SeasonNominee = components['schemas']['SeasonNominee'];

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

/** The current season as the root layout holds it: `seasonFailed` tells a failed read from no season stored. */
export type CurrentSeasonRead =
	{ season: Season | null; seasonFailed: false } | { season: null; seasonFailed: true };

/**
 * Reads the current season and never throws: a failure is `seasonFailed`, so a page that needs the season shows the
 * error page (spec rule 4.8.10.5), while one that only decorates with it, such as sign-in, renders without it.
 */
export async function readCurrentSeasonSettled(
	fetch: typeof globalThis.fetch = globalThis.fetch
): Promise<CurrentSeasonRead> {
	try {
		return { season: await readCurrentSeason(fetch), seasonFailed: false };
	} catch {
		return { season: null, seasonFailed: true };
	}
}
