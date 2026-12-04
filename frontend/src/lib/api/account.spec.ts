import { expect, it } from 'vitest';
import { deleteAccount, setDisplayName } from './account.ts';
import { SERVER_FAILED } from './failure.ts';
import { answering } from './stub-fetch.ts';

it('sends the name and reports it saved', async () => {
	const server = answering(204);

	expect(await setDisplayName('Pat', server.fetch)).toEqual({ kind: 'saved' });
	expect(server.sent).toEqual([
		{
			method: 'PUT',
			path: '/api/account/display-name',
			body: JSON.stringify({ display_name: 'Pat' })
		}
	]);
});

it('reports a taken or an invalid name with the message the name step shows beside the field', async () => {
	const taken = answering(409, {
		code: 'display_name_taken',
		message: 'That name is taken. Try another.'
	});
	const invalid = answering(400, { code: 'display_name_invalid', message: 'Use 1–40 characters.' });

	expect(await setDisplayName('PAT', taken.fetch)).toEqual({
		kind: 'taken',
		message: 'That name is taken. Try another.'
	});
	expect(await setDisplayName('', invalid.fetch)).toEqual({
		kind: 'invalid',
		message: 'Use 1–40 characters.'
	});
});

it('reports any other refusal as a failure, with the server’s message', async () => {
	const failed = answering(500, { code: 'internal', message: SERVER_FAILED });

	expect(await setDisplayName('Pat', failed.fetch)).toEqual({
		kind: 'failed',
		message: SERVER_FAILED
	});
});

it('takes a failed answer without the server’s error, such as an empty 503 or a proxy’s page, for a failure', async () => {
	const empty = answering(503);
	const proxyPage = async () =>
		new Response('<h1>Bad gateway</h1>', { status: 502, headers: { 'content-type': 'text/html' } });

	expect(await setDisplayName('Pat', empty.fetch)).toEqual({
		kind: 'failed',
		message: SERVER_FAILED
	});
	expect(await setDisplayName('Pat', proxyPage)).toEqual({
		kind: 'failed',
		message: SERVER_FAILED
	});
});

/** Spec rule 6.4.4: a player signed out meanwhile goes to sign-in, which says whether the session ended. */
it('reports a 401 as signed out, and whether the session had ended', async () => {
	const ended = answering(401, {
		code: 'session_ended',
		message: 'You’ve been signed out. Sign in to pick up where you left off.'
	});
	const none = answering(401, { code: 'not_signed_in', message: 'Sign in to continue.' });

	expect(await setDisplayName('Pat', ended.fetch)).toEqual({ kind: 'signed-out', ended: true });
	expect(await setDisplayName('Pat', none.fetch)).toEqual({ kind: 'signed-out', ended: false });
});

it('deletes the account with an empty body and reports it deleted', async () => {
	const server = answering(204);

	expect(await deleteAccount(server.fetch)).toEqual({ kind: 'deleted' });
	expect(server.sent).toEqual([{ method: 'DELETE', path: '/api/account', body: '{}' }]);
});

it('reports a deletion refused for want of a session as signed out, and whether the session had ended', async () => {
	const ended = answering(401, { code: 'session_ended', message: 'You’ve been signed out.' });
	const none = answering(401, { code: 'not_signed_in', message: 'Sign in to continue.' });

	expect(await deleteAccount(ended.fetch)).toEqual({ kind: 'signed-out', ended: true });
	expect(await deleteAccount(none.fetch)).toEqual({ kind: 'signed-out', ended: false });
});

it('reports any other refusal of a deletion as a failure, with the server’s message or the general one', async () => {
	const failed = answering(500, { code: 'internal', message: 'The server failed.' });
	const empty = answering(503);

	expect(await deleteAccount(failed.fetch)).toEqual({
		kind: 'failed',
		message: 'The server failed.'
	});
	expect(await deleteAccount(empty.fetch)).toEqual({ kind: 'failed', message: SERVER_FAILED });
});
