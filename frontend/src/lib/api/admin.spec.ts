import { expect, it } from 'vitest';
import { listBlockedAccounts, listPlayers, removePlayer } from './admin.ts';
import { SERVER_FAILED } from './failure.ts';
import { answering } from './stub-fetch.ts';

const pat = {
	id: 7,
	display_name: 'Pat',
	email: 'pat@example.com',
	joined_at: '2026-03-14T12:00:00Z'
};

it('lists the players the server sends', async () => {
	const server = answering(200, [pat]);

	expect(await listPlayers(server.fetch)).toEqual({ kind: 'listed', players: [pat] });
	expect(server.sent).toEqual([{ method: 'GET', path: '/api/admin/players', body: '' }]);
});

it('reports a missing session, and a player who is not the admin', async () => {
	const ended = answering(401, { code: 'session_ended', message: 'Signed out.' });
	const player = answering(403, { code: 'admin_only', message: 'Only the admin can do that.' });

	expect(await listPlayers(ended.fetch)).toEqual({ kind: 'signed-out', ended: true });
	expect(await listPlayers(player.fetch)).toEqual({ kind: 'not-admin' });
});

it('throws on any other failure, for the error page to show', async () => {
	await expect(
		listPlayers(answering(500, { code: 'internal', message: SERVER_FAILED }).fetch)
	).rejects.toThrow();
});

it('removes a player by ID, with an empty body', async () => {
	const server = answering(204);

	expect(await removePlayer(7, server.fetch)).toEqual({ kind: 'removed' });
	expect(server.sent).toEqual([{ method: 'DELETE', path: '/api/admin/players/7', body: '{}' }]);
});

it('reports a refused removal with the server’s message, or a missing session', async () => {
	const gone = answering(404, {
		code: 'player_not_found',
		message: 'That player has already left the game.'
	});
	const empty = answering(502);
	const signedOut = answering(401, { code: 'not_signed_in', message: 'Sign in to continue.' });

	expect(await removePlayer(7, gone.fetch)).toEqual({
		kind: 'failed',
		message: 'That player has already left the game.'
	});
	expect(await removePlayer(7, empty.fetch)).toEqual({ kind: 'failed', message: SERVER_FAILED });
	expect(await removePlayer(7, signedOut.fetch)).toEqual({ kind: 'signed-out', ended: false });
});

it('lists the blocked accounts the server sends', async () => {
	const blocked = [{ email: 'pat@example.com', removed_at: '2026-03-14T12:00:00Z' }];
	const server = answering(200, blocked);

	expect(await listBlockedAccounts(server.fetch)).toEqual({ kind: 'listed', accounts: blocked });
	expect(server.sent).toEqual([{ method: 'GET', path: '/api/admin/blocked-accounts', body: '' }]);
});

it('reports a missing session or a player who is not the admin for the blocked accounts, and throws on the rest', async () => {
	const ended = answering(401, { code: 'session_ended', message: 'Signed out.' });
	const player = answering(403, { code: 'admin_only', message: 'Only the admin can do that.' });

	expect(await listBlockedAccounts(ended.fetch)).toEqual({ kind: 'signed-out', ended: true });
	expect(await listBlockedAccounts(player.fetch)).toEqual({ kind: 'not-admin' });
	await expect(
		listBlockedAccounts(answering(500, { code: 'internal', message: SERVER_FAILED }).fetch)
	).rejects.toThrow();
});
