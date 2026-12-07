import { isHttpError } from '@sveltejs/kit';
import { expect, it, vi } from 'vitest';
import type { Season } from '#lib/api/season.ts';
import { load } from './+page.ts';

// Home's own request, the API status, stands in here: this project runs without a browser, where the client's
// relative paths do not resolve.
vi.mock('#lib/api/health.ts', () => ({ readLiveness: async () => ({ status: 'ok' }) }));

type LoadEvent = Parameters<typeof load>[0];

const the99th = (phase: Season['phase']): Season => ({
	ceremony: 99,
	lock_at: '2027-03-14T23:00:00Z',
	server_time: '2026-12-07T01:00:00Z',
	nominations_on: null,
	phase,
	categories: []
});

/** What home's load gives under the root layout's `season` and `seasonFailed`: its data, or what it threw. */
async function loadHome(season: Season | null, seasonFailed: boolean): Promise<unknown> {
	const event = {
		parent: async () => (seasonFailed ? { season: null, seasonFailed } : { season, seasonFailed })
	} as unknown as LoadEvent;
	try {
		return await load(event);
	} catch (thrown) {
		return thrown;
	}
}

it('rule 4.8.10.5: a season that could not be read is a server failure, not "no season" (finding 2.3 of the P5.1 review)', async () => {
	const thrown = await loadHome(null, true);

	expect(isHttpError(thrown) && thrown.status).toBe(500);
});

it('rule 4.2.14: an Upcoming season is the notice’s', async () => {
	expect(await loadHome(the99th('upcoming'), false)).toEqual({
		kind: 'upcoming',
		season: the99th('upcoming')
	});
});

it.each([
	['no season', null],
	['an open season', the99th('open')]
])('with %s, home shows the API status until "Your ballot" arrives', async (_, season) => {
	expect(await loadHome(season, false)).toEqual({ kind: 'status', liveness: { status: 'ok' } });
});
