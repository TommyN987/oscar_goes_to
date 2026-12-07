import { expect, it } from 'vitest';
import { readCurrentSeason, readCurrentSeasonSettled, type Season } from './season.ts';
import { answering } from './stub-fetch.ts';

const the99th: Season = {
	ceremony: 99,
	lock_at: '2027-03-14T23:00:00Z',
	server_time: '2026-12-07T01:00:00Z',
	nominations_on: null,
	phase: 'upcoming',
	categories: [{ key: 'best-picture', name: 'Best Picture', nominees: [] }]
};

it('reads the current season', async () => {
	const server = answering(200, the99th);

	expect(await readCurrentSeason(server.fetch)).toEqual(the99th);
	expect(server.sent).toEqual([{ method: 'GET', path: '/api/season', body: '' }]);
});

it('reads no season while none is stored', async () => {
	const server = answering(404, { code: 'no_season', message: 'No season has been set up yet.' });

	expect(await readCurrentSeason(server.fetch)).toBeNull();
});

it('throws on any other failure', async () => {
	await expect(
		readCurrentSeason(answering(500, { code: 'internal', message: 'The server failed.' }).fetch)
	).rejects.toThrow();
	await expect(
		readCurrentSeason(answering(404, { code: 'not_found', message: 'No such operation.' }).fetch)
	).rejects.toThrow();
});

it('settled: a season, no season and a failure are told apart, and none throws', async () => {
	expect(await readCurrentSeasonSettled(answering(200, the99th).fetch)).toEqual({
		season: the99th,
		seasonFailed: false
	});
	expect(
		await readCurrentSeasonSettled(
			answering(404, { code: 'no_season', message: 'No season has been set up yet.' }).fetch
		)
	).toEqual({ season: null, seasonFailed: false });
	expect(
		await readCurrentSeasonSettled(
			answering(500, { code: 'internal', message: 'The server failed.' }).fetch
		)
	).toEqual({ season: null, seasonFailed: true });
});
