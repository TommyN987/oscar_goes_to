import { expect, it, vi } from 'vitest';
import type { SaveStatus } from './ballot-editor.svelte.ts';
import { holdUntilSaved } from './leaving.ts';

const home = new URL('https://gold-ballot.test/');

/** A navigation leaving the ballot for home, and an editor whose saves settle on `settledAs`. */
function leaving(status: SaveStatus, settledAs: SaveStatus = status) {
	const navigation = { to: { url: home }, cancel: vi.fn() };
	const editor = { status, settled: async () => settledAs };
	const go = vi.fn(async () => {});
	return { navigation, editor, go };
}

it('lets the player leave at once when every pick is saved', async () => {
	const { navigation, editor, go } = leaving('saved');

	await holdUntilSaved(navigation, editor, go);

	expect(navigation.cancel).not.toHaveBeenCalled();
	expect(go).not.toHaveBeenCalled();
});

it('rule 6.4.2: holds the player while a save is in flight, and goes on once it is saved', async () => {
	const { navigation, editor, go } = leaving('saving', 'saved');

	await holdUntilSaved(navigation, editor, go);

	expect(navigation.cancel).toHaveBeenCalledOnce();
	expect(go).toHaveBeenCalledWith(home);
});

it.each([
	['a save in flight fails', 'saving', 'failed'],
	['a pick has failed already', 'failed', 'failed']
] as const)(
	'rule 6.4.2: keeps the player on the ballot when %s, so the failure shows',
	async (_, status, settledAs) => {
		const { navigation, editor, go } = leaving(status, settledAs);

		await holdUntilSaved(navigation, editor, go);

		expect(navigation.cancel).toHaveBeenCalledOnce();
		expect(go).not.toHaveBeenCalled();
	}
);
