import { expect, it } from 'vitest';
import { type Ballot, readMyBallot, setPick } from './ballot.ts';
import { SERVER_FAILED } from './failure.ts';
import { answering } from './stub-fetch.ts';

const ballot: Ballot = {
	ceremony: 99,
	picks: [{ category: 'directing', will_win: 'ryan-coogler', should_win: null }]
};

it('reads the player’s ballot', async () => {
	const server = answering(200, ballot);

	expect(await readMyBallot(server.fetch)).toEqual({ kind: 'ballot', ballot });
	expect(server.sent).toEqual([{ method: 'GET', path: '/api/ballot', body: '' }]);
});

it('reads no ballot while no season is stored, tells an ended session, and throws on any other failure', async () => {
	const noSeason = answering(404, { code: 'no_season', message: 'No season has been set up yet.' });
	const ended = answering(401, { code: 'session_ended', message: 'You’ve been signed out.' });

	expect(await readMyBallot(noSeason.fetch)).toEqual({ kind: 'no-season' });
	expect(await readMyBallot(ended.fetch)).toEqual({ kind: 'signed-out', ended: true });
	await expect(
		readMyBallot(answering(500, { code: 'internal', message: SERVER_FAILED }).fetch)
	).rejects.toThrow();
});

it('sets a pick, and clears one with a null nominee', async () => {
	const server = answering(204);

	expect(await setPick('directing', 'will_win', 'ryan-coogler', server.fetch)).toEqual({
		kind: 'saved'
	});
	expect(await setPick('directing', 'should_win', null, server.fetch)).toEqual({ kind: 'saved' });
	expect(server.sent).toEqual([
		{
			method: 'PUT',
			path: '/api/ballot/directing/will_win',
			body: JSON.stringify({ nominee: 'ryan-coogler' })
		},
		{
			method: 'PUT',
			path: '/api/ballot/directing/should_win',
			body: JSON.stringify({ nominee: null })
		}
	]);
});

it('tells a locked ballot and an ended session from any other refusal', async () => {
	const locked = answering(409, {
		code: 'locked',
		message: 'Picks are locked: the ceremony has begun.'
	});
	const ended = answering(401, { code: 'session_ended', message: 'You’ve been signed out.' });
	const notOpen = answering(409, { code: 'not_open', message: 'The nominees aren’t in yet.' });
	const silent = answering(503);

	expect(await setPick('directing', 'will_win', 'x', locked.fetch)).toEqual({
		kind: 'locked',
		message: 'Picks are locked: the ceremony has begun.'
	});
	expect(await setPick('directing', 'will_win', 'x', ended.fetch)).toEqual({
		kind: 'signed-out',
		ended: true
	});
	expect(await setPick('directing', 'will_win', 'x', notOpen.fetch)).toEqual({
		kind: 'failed',
		message: 'The nominees aren’t in yet.'
	});
	expect(await setPick('directing', 'will_win', 'x', silent.fetch)).toEqual({
		kind: 'failed',
		message: SERVER_FAILED
	});
});
