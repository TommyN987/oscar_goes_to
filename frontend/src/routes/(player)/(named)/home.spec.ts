import { isHttpError, isRedirect } from '@sveltejs/kit';
import { beforeEach, expect, it, vi } from 'vitest';
import type { BallotOutcome } from '#lib/api/ballot.ts';
import type { Season } from '#lib/api/season.ts';
import { load } from './+page.ts';

// Home's own requests, the ballot and the API status, stand in here: this project runs without a browser, where the
// client's relative paths do not resolve.
const ballotRead = vi.hoisted(() => ({ outcome: undefined as unknown }));
vi.mock('#lib/api/ballot.ts', () => ({ readMyBallot: async () => ballotRead.outcome }));
vi.mock('#lib/api/health.ts', () => ({ readLiveness: async () => ({ status: 'ok' }) }));

const ballot = { ceremony: 99, picks: [] };

beforeEach(() => {
	ballotRead.outcome = { kind: 'ballot', ballot } satisfies BallotOutcome;
});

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
		parent: async () => (seasonFailed ? { season: null, seasonFailed } : { season, seasonFailed }),
		url: new URL('https://gold-ballot.test/'),
		fetch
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

it('rule 4.2.10: an Open season is "Your ballot", with the caller’s picks (P6.4’s choices)', async () => {
	expect(await loadHome(the99th('open'), false)).toEqual({
		kind: 'ballot',
		season: the99th('open'),
		ballot
	});
});

it('rule 6.4.4: while Open, a session that ended leads to sign-in, which ends at home', async () => {
	ballotRead.outcome = { kind: 'signed-out', ended: true } satisfies BallotOutcome;

	const thrown = await loadHome(the99th('open'), false);

	expect(isRedirect(thrown) && thrown.location).toBe('/sign-in?session=ended');
});

it('an Open season whose ballot answers "no season" is a server failure', async () => {
	ballotRead.outcome = { kind: 'no-season' } satisfies BallotOutcome;

	const thrown = await loadHome(the99th('open'), false);

	expect(isHttpError(thrown) && thrown.status).toBe(500);
});

it.each([
	['a locked season', the99th('locked')],
	['a complete season, until P8.3 brings the results', the99th('complete')]
])(
	'rule 4.2.15: with %s, home is the sealed "Your ballot", with the caller’s picks (P6.5’s choices)',
	async (_, season) => {
		expect(await loadHome(season, false)).toEqual({ kind: 'sealed', season, ballot });
	}
);

it('rule 6.4.4: from the lock, a session that ended leads to sign-in, which ends at home', async () => {
	ballotRead.outcome = { kind: 'signed-out', ended: true } satisfies BallotOutcome;

	const thrown = await loadHome(the99th('locked'), false);

	expect(isRedirect(thrown) && thrown.location).toBe('/sign-in?session=ended');
});

it('with no season stored, home shows the API status', async () => {
	expect(await loadHome(null, false)).toEqual({ kind: 'status', liveness: { status: 'ok' } });
});
