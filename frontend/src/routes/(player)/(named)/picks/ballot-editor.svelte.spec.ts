import { page } from 'vitest/browser';
import { flushSync } from 'svelte';
import { expect, it } from 'vitest';
import { render } from 'vitest-browser-svelte';
import type { Ballot, PickKind, PickOutcome } from '#lib/api/ballot.ts';
import { BallotEditor, type SavePick } from './ballot-editor.svelte.ts';
import SaveStatus from './SaveStatus.svelte';
import '../../../layout.css';

const ballot: Ballot = {
	ceremony: 99,
	picks: [{ category: 'directing', will_win: 'ryan-coogler', should_win: null }]
};

it('shows the loaded picks, with every change saved', () => {
	const editor = new BallotEditor(ballot, {
		save: unanswered,
		onSignedOut: () => {},
		onLocked: () => {}
	});

	expect(editor.pickOf('directing', 'will_win')).toBe('ryan-coogler');
	expect(editor.pickOf('directing', 'should_win')).toBeNull();
	expect(editor.pickOf('editing', 'will_win')).toBeNull();
	expect(editor.status).toBe('saved');
});

it('tells a page each change of status and pick as it happens', async () => {
	const server = heldServer();
	const editor = new BallotEditor(ballot, {
		save: server.save,
		onSignedOut: () => {},
		onLocked: () => {}
	});
	const seen: string[] = [];
	const stop = $effect.root(() => {
		$effect(() => {
			seen.push(`${editor.status} ${editor.pickOf('editing', 'will_win')}`);
		});
	});
	flushSync();

	editor.choose('editing', 'will_win', 'sinners');
	flushSync();
	await server.answer(server.held[0], { kind: 'failed', message: 'Something went wrong.' });
	flushSync();
	stop();

	expect(seen).toEqual(['saved null', 'saving sinners', 'failed null']);
});

it('shows a choice at once, saving until the server accepts it', async () => {
	const server = heldServer();
	const editor = new BallotEditor(ballot, {
		save: server.save,
		onSignedOut: () => {},
		onLocked: () => {}
	});

	editor.choose('directing', 'will_win', 'chloe-zhao');

	expect(editor.pickOf('directing', 'will_win')).toBe('chloe-zhao');
	expect(editor.status).toBe('saving');
	expect(server.held).toMatchObject([
		{ category: 'directing', kind: 'will_win', nominee: 'chloe-zhao' }
	]);

	await server.answer(server.held[0]);

	expect(editor.status).toBe('saved');
	expect(server.stored).toEqual({ 'directing/will_win': 'chloe-zhao' });
});

it('rule 1.2.8 and rule 4.2.6: one write at a time per pick, and page and server end on the last press, with a server that answers newest first', async () => {
	const server = heldServer();
	const editor = new BallotEditor(ballot, {
		save: server.save,
		onSignedOut: () => {},
		onLocked: () => {}
	});

	editor.choose('directing', 'will_win', 'chloe-zhao');
	editor.choose('directing', 'will_win', 'paul-thomas-anderson');
	editor.choose('directing', 'will_win', 'greta-gerwig');

	expect(server.held).toHaveLength(1);
	expect(editor.pickOf('directing', 'will_win')).toBe('greta-gerwig');

	await server.answerNewestFirst();

	expect(server.received).toEqual(['chloe-zhao', 'greta-gerwig']);
	expect(server.stored['directing/will_win']).toBe('greta-gerwig');
	expect(editor.pickOf('directing', 'will_win')).toBe('greta-gerwig');
	expect(editor.status).toBe('saved');
});

it('saves different picks side by side, in a category the ballot had no pick in too', async () => {
	const server = heldServer();
	const editor = new BallotEditor(ballot, {
		save: server.save,
		onSignedOut: () => {},
		onLocked: () => {}
	});

	editor.choose('directing', 'will_win', 'chloe-zhao');
	editor.choose('directing', 'should_win', 'chloe-zhao');
	editor.choose('editing', 'will_win', 'sinners');
	editor.choose('editing', 'will_win', 'hamnet');

	expect(server.held).toMatchObject([
		{ category: 'directing', kind: 'will_win' },
		{ category: 'directing', kind: 'should_win' },
		{ category: 'editing', kind: 'will_win', nominee: 'sinners' }
	]);
	expect(editor.pickOf('editing', 'will_win')).toBe('hamnet');

	await server.answerNewestFirst();

	expect(server.stored).toEqual({
		'directing/will_win': 'chloe-zhao',
		'directing/should_win': 'chloe-zhao',
		'editing/will_win': 'hamnet'
	});
	expect(editor.status).toBe('saved');
});

const failures: [string, PickOutcome | Error][] = [
	['a refusal', { kind: 'failed', message: 'That nominee is not in this category.' }],
	['a request that never reached the server', new TypeError('Failed to fetch')]
];

it.each(failures)(
	'rules 4.2.5 and 6.4.2: after %s, the pick reverts to the saved one, the press queued meanwhile is dropped, and the status reads failed',
	async (_, failure) => {
		const server = heldServer();
		const editor = new BallotEditor(ballot, {
			save: server.save,
			onSignedOut: () => {},
			onLocked: () => {}
		});

		editor.choose('directing', 'will_win', 'chloe-zhao');
		editor.choose('directing', 'will_win', 'greta-gerwig');
		await server.answer(server.held[0], failure);

		expect(editor.pickOf('directing', 'will_win')).toBe('ryan-coogler');
		expect(editor.status).toBe('failed');
		expect(server.held).toEqual([]);

		editor.retry();

		expect(server.held).toMatchObject([{ nominee: 'greta-gerwig' }]);
	}
);

it('rule 6.4.2: a failing save shows the failure, and the pick reverts', async () => {
	const server = heldServer();
	const editor = new BallotEditor(ballot, {
		save: server.save,
		onSignedOut: () => {},
		onLocked: () => {}
	});

	editor.choose('directing', 'will_win', 'chloe-zhao');
	await server.answer(server.held[0], { kind: 'failed', message: 'Something went wrong.' });
	await render(SaveStatus, { status: editor.status, onretry: () => editor.retry() });

	await expect.element(page.getByRole('status')).toHaveTextContent('Couldn’t save your pick.');
	expect(editor.pickOf('directing', 'will_win')).toBe('ryan-coogler');
});

it('reads failed while another pick is still saving', async () => {
	const server = heldServer();
	const editor = new BallotEditor(ballot, {
		save: server.save,
		onSignedOut: () => {},
		onLocked: () => {}
	});

	editor.choose('directing', 'will_win', 'chloe-zhao');
	editor.choose('editing', 'will_win', 'sinners');
	await server.answer(server.held[0], { kind: 'failed', message: 'Something went wrong.' });

	expect(server.held).toHaveLength(1);
	expect(editor.status).toBe('failed');
});

it('rule 4.2.5: a retry resends the latest press of every failed pick, a clear included', async () => {
	const server = heldServer();
	const editor = new BallotEditor(ballot, {
		save: server.save,
		onSignedOut: () => {},
		onLocked: () => {}
	});
	const refusal: PickOutcome = { kind: 'failed', message: 'Something went wrong.' };

	editor.choose('directing', 'will_win', 'chloe-zhao');
	editor.choose('directing', 'will_win', null);
	editor.choose('editing', 'will_win', 'sinners');
	await server.answer(server.held[0], refusal);
	await server.answer(server.held[0], refusal);

	editor.retry();

	expect(editor.status).toBe('saving');
	expect(editor.pickOf('directing', 'will_win')).toBeNull();
	expect(editor.pickOf('editing', 'will_win')).toBe('sinners');
	await server.answerNewestFirst();

	expect(server.stored).toEqual({ 'directing/will_win': null, 'editing/will_win': 'sinners' });
	expect(editor.status).toBe('saved');
});

it('lets a new press of a failed pick replace its failure', async () => {
	const server = heldServer();
	const editor = new BallotEditor(ballot, {
		save: server.save,
		onSignedOut: () => {},
		onLocked: () => {}
	});

	editor.choose('directing', 'will_win', 'chloe-zhao');
	await server.answer(server.held[0], { kind: 'failed', message: 'Something went wrong.' });
	editor.choose('directing', 'will_win', 'greta-gerwig');
	await server.answerNewestFirst();
	editor.retry();

	expect(editor.status).toBe('saved');
	expect(server.received).toEqual(['chloe-zhao', 'greta-gerwig']);
});

it('reverts a pick the server refused for want of a session, and hands the page whether the session ended', async () => {
	const server = heldServer();
	const signedOut: boolean[] = [];
	const editor = new BallotEditor(ballot, {
		save: server.save,
		onSignedOut: (ended) => signedOut.push(ended),
		onLocked: () => {}
	});

	editor.choose('directing', 'will_win', 'chloe-zhao');
	await server.answer(server.held[0], { kind: 'signed-out', ended: true });

	expect(editor.pickOf('directing', 'will_win')).toBe('ryan-coogler');
	expect(editor.status).toBe('failed');
	expect(signedOut).toEqual([true]);
});

it('settles once no write is in flight, with the status then', async () => {
	const server = heldServer();
	const editor = new BallotEditor(ballot, {
		save: server.save,
		onSignedOut: () => {},
		onLocked: () => {}
	});

	expect(await editor.settled()).toBe('saved');
	editor.choose('directing', 'will_win', 'chloe-zhao');
	editor.choose('editing', 'will_win', 'sinners');
	const settling = editor.settled();
	await server.answer(server.held[0]);
	await server.answer(server.held[0], { kind: 'failed', message: 'Something went wrong.' });

	expect(await settling).toBe('failed');
});

/** A pick write the stand-in server holds until the test answers it. */
type HeldWrite = {
	category: string;
	kind: PickKind;
	nominee: string | null;
	resolve: (outcome: PickOutcome) => void;
	reject: (error: Error) => void;
};

/** A stand-in server that holds every write until the test answers it, and stores the picks it saves. */
function heldServer() {
	const held: HeldWrite[] = [];
	const received: (string | null)[] = [];
	const stored: Record<string, string | null> = {};
	const save: SavePick = (category, kind, nominee) =>
		new Promise((resolve, reject) => {
			received.push(nominee);
			held.push({ category, kind, nominee, resolve, reject });
		});

	/**
	 * Answers one held write with `outcome`, `saved` unless told otherwise, or fails it with an error,
	 * and lets the editor react.
	 */
	async function answer(write: HeldWrite, outcome: PickOutcome | Error = { kind: 'saved' }) {
		held.splice(held.indexOf(write), 1);
		if (outcome instanceof Error) {
			write.reject(outcome);
		} else {
			if (outcome.kind === 'saved') {
				stored[`${write.category}/${write.kind}`] = write.nominee;
			}
			write.resolve(outcome);
		}
		await settled();
	}

	/** Saves every held write, the newest first, until the editor sends no more: the order a network may give. */
	async function answerNewestFirst() {
		for (let newest = held.at(-1); newest; newest = held.at(-1)) {
			await answer(newest);
		}
	}

	return { held, received, stored, save, answer, answerNewestFirst };
}

/** Waits until the editor has handled every answer given so far. */
function settled(): Promise<void> {
	return new Promise((resolve) => setTimeout(resolve, 0));
}

/** A save the server never answers. */
function unanswered(): Promise<never> {
	return new Promise(() => {});
}

it('rules 4.2.17 and 6.4.3: a lock refusal reverts the pick as a failure, and goes to the page once, however many writes are refused (review of P6.5)', async () => {
	const server = heldServer();
	let lockRefusals = 0;
	const editor = new BallotEditor(ballot, {
		save: server.save,
		onSignedOut: () => {},
		onLocked: () => lockRefusals++
	});

	editor.choose('directing', 'will_win', 'chloe-zhao');
	editor.choose('editing', 'will_win', 'hamnet');
	await server.answer(server.held[0], { kind: 'locked', message: 'Picks are locked.' });
	await server.answer(server.held[0], { kind: 'locked', message: 'Picks are locked.' });

	expect(editor.pickOf('directing', 'will_win')).toBe('ryan-coogler');
	expect(editor.pickOf('editing', 'will_win')).toBeNull();
	expect(editor.status).toBe('failed');
	expect(lockRefusals).toBe(1);
});
