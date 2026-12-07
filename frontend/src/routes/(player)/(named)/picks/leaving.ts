import type { BallotEditor } from './ballot-editor.svelte.ts';

/** The part of a SvelteKit navigation that leaving the ballot needs. */
export type Leaving = { to: { url: URL } | null; cancel(): void };

/**
 * What leaving the ballot does with its saves, so no failure goes unseen (spec rule 6.4.2; P6.3's choices):
 * with every pick saved the player goes at once; otherwise the navigation is held, and goes on through `go`
 * once the saves in flight have settled saved. A failure keeps the player on the ballot, where it shows.
 */
export async function holdUntilSaved(
	navigation: Leaving,
	editor: Pick<BallotEditor, 'status' | 'settled'>,
	go: (url: URL) => Promise<void>
): Promise<void> {
	if (editor.status === 'saved') {
		return;
	}
	navigation.cancel();
	const destination = navigation.to?.url;
	if ((await editor.settled()) === 'saved' && destination !== undefined) {
		await go(destination);
	}
}
