import { isHttpError, isRedirect } from '@sveltejs/kit';
import { beforeEach, expect, it, vi } from 'vitest';
import type { BallotOutcome } from '#lib/api/ballot.ts';
import type { Season } from '#lib/api/season.ts';
import { load } from './+layout.ts';

// The layout's own request, the ballot, stands in here: this project runs without a browser, where the client's
// relative paths do not resolve.
const ballotRead = vi.hoisted(() => ({ outcome: undefined as unknown }));
vi.mock('#lib/api/ballot.ts', () => ({ readMyBallot: async () => ballotRead.outcome }));

type LoadEvent = Parameters<typeof load>[0];

const ballot = { ceremony: 99, picks: [] };
const the99th = (phase: Season['phase']): Season => ({
	ceremony: 99,
	lock_at: '2027-03-14T23:00:00Z',
	server_time: '2026-12-07T01:00:00Z',
	nominations_on: null,
	phase,
	categories: [{ key: 'best-picture', name: 'Best Picture', nominees: [] }]
});

beforeEach(() => {
	ballotRead.outcome = { kind: 'ballot', ballot } satisfies BallotOutcome;
});

/** What the picks layout's load gives under the root layout's `season` and `seasonFailed`: its data, or what it threw. */
async function loadPicks(season: Season | null, seasonFailed = false): Promise<unknown> {
	const event = {
		parent: async () => ({ season, seasonFailed }),
		url: new URL('https://gold-ballot.test/picks/best-picture'),
		fetch
	} as unknown as LoadEvent;
	try {
		return await load(event);
	} catch (thrown) {
		return thrown;
	}
}

it('rule 4.8.10.5: a season that could not be read is a server failure', async () => {
	const thrown = await loadPicks(null, true);

	expect(isHttpError(thrown) && thrown.status).toBe(500);
});

it.each([
	['no season', null],
	['an Upcoming season', the99th('upcoming')],
	['a locked season', the99th('locked')],
	['a complete season', the99th('complete')]
])('with %s, the ballot sends the player home', async (_, season) => {
	const thrown = await loadPicks(season);

	expect(isRedirect(thrown) && thrown.location).toBe('/');
});

it('rule 6.4.4: a session that ended leads to sign-in, which returns to the category', async () => {
	ballotRead.outcome = { kind: 'signed-out', ended: true } satisfies BallotOutcome;

	const thrown = await loadPicks(the99th('open'));

	expect(isRedirect(thrown) && thrown.location).toBe(
		'/sign-in?return_to=%2Fpicks%2Fbest-picture&session=ended'
	);
});

it('an Open season gives the ballot with the season', async () => {
	expect(await loadPicks(the99th('open'))).toEqual({ season: the99th('open'), ballot });
});
