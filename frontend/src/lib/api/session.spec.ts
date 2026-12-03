import { expect, it } from 'vitest';
import { signOut } from './session.ts';
import { answering } from './stub-fetch.ts';

it('signs out with an empty JSON body', async () => {
	const server = answering(204);

	await signOut(server.fetch);

	expect(server.sent).toEqual([{ method: 'POST', path: '/api/session/sign-out', body: '{}' }]);
});

/** Finding 7.1 of the P3.2 review: under D28 a 401 has already cleared the cookie, so the player is signed out. */
it('takes a 401 for signed out', async () => {
	const ended = answering(401, {
		code: 'session_ended',
		message: "You've been signed out. Sign in to pick up where you left off."
	});

	await expect(signOut(ended.fetch)).resolves.toBeUndefined();
});

it('throws on any other failure', async () => {
	const failed = answering(500, {
		code: 'internal',
		message: 'Something went wrong on our side. Try again.'
	});

	await expect(signOut(failed.fetch)).rejects.toThrow('500');
});
