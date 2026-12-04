<script lang="ts">
	import { goto, invalidate } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { deleteAccount, setDisplayName } from '#lib/api/account.ts';
	import { SERVER_FAILED } from '#lib/api/failure.ts';
	import { signOut } from '#lib/api/session.ts';
	import { SESSION_DEPENDENCY } from '#lib/session/name-step.ts';
	import { SIGN_IN_AFTER_DELETION, signInPageFor } from '#lib/session/sign-in.ts';
	import type { NoticeContent } from '#lib/ui/Notice.svelte';
	import SettingsScreen from './SettingsScreen.svelte';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	let fieldError: string | null = $state(null);
	let nameNotice: NoticeContent | null = $state(null);
	let signOutNotice: NoticeContent | null = $state(null);
	let deletionNotice: NoticeContent | null = $state(null);
	let saved = $state(false);
	let busy = $state(false);

	/** Clears what the last request said, and marks a request as running. */
	function startRequest() {
		busy = true;
		fieldError = null;
		nameNotice = null;
		signOutNotice = null;
		deletionNotice = null;
		saved = false;
	}

	/**
	 * Saves the name with the name step's rules and errors (spec rule 4.8.9.1). Once it is stored, the signed-in layout
	 * reads the player again, and then the page says so, beside the field that now holds the name as stored.
	 */
	async function saveName(displayName: string) {
		startRequest();
		try {
			const outcome = await setDisplayName(displayName);
			if (outcome.kind === 'saved') {
				await invalidate(SESSION_DEPENDENCY);
				saved = true;
			} else if (outcome.kind === 'signed-out') {
				// The answer has cleared the cookie, so the session's end travels in the address (spec rule 6.4.4).
				await goto(resolve(signInPageFor(page.url, outcome.ended)));
			} else if (outcome.kind === 'failed') {
				nameNotice = { tone: 'error', text: outcome.message };
			} else {
				fieldError = outcome.message;
			}
		} catch {
			nameNotice = { tone: 'error', text: SERVER_FAILED };
		} finally {
			busy = false;
		}
	}

	/** Ends the session and returns to sign-in (spec rule 4.8.9.2). */
	async function signOutAndLeave() {
		startRequest();
		try {
			await signOut();
			await goto(resolve('/sign-in'));
		} catch {
			signOutNotice = { tone: 'error', text: SERVER_FAILED };
		} finally {
			busy = false;
		}
	}

	/** Deletes the account, confirmed on the screen, and ends on sign-in, which says so (spec rule 4.8.9.4). */
	async function deleteAndLeave() {
		startRequest();
		try {
			const outcome = await deleteAccount();
			if (outcome.kind === 'deleted') {
				await goto(resolve(SIGN_IN_AFTER_DELETION));
			} else if (outcome.kind === 'signed-out') {
				await goto(resolve(signInPageFor(page.url, outcome.ended)));
			} else {
				deletionNotice = { tone: 'error', text: outcome.message };
			}
		} catch {
			deletionNotice = { tone: 'error', text: SERVER_FAILED };
		} finally {
			busy = false;
		}
	}
</script>

<svelte:head>
	<title>Settings · The Gold Ballot</title>
</svelte:head>

<SettingsScreen
	email={data.player.email}
	displayName={data.player.display_name ?? ''}
	{fieldError}
	{nameNotice}
	{signOutNotice}
	{deletionNotice}
	{saved}
	{busy}
	onsave={saveName}
	onsignout={signOutAndLeave}
	ondelete={deleteAndLeave}
/>
