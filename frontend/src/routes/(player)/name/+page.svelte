<script lang="ts">
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { setDisplayName } from '#lib/api/account.ts';
	import { signOut } from '#lib/api/session.ts';
	import { SESSION_DEPENDENCY } from '#lib/session/name-step.ts';
	import { SERVER_FAILED } from '#lib/api/failure.ts';
	import { signInPageFor } from '#lib/session/sign-in.ts';
	import type { NoticeContent } from '#lib/ui/Notice.svelte';
	import NameScreen from './NameScreen.svelte';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	let fieldError: string | null = $state(null);
	let notice: NoticeContent | null = $state(null);
	let saving = $state(false);

	/**
	 * Saves the name. Once it is the player's, the signed-in layout reads the player again, so the guard of the
	 * named pages lets them through (plan item P6.3 makes this open the ballot, spec rule 4.8.2.2).
	 */
	async function takeSeat(displayName: string) {
		saving = true;
		fieldError = null;
		notice = null;
		try {
			const outcome = await setDisplayName(displayName);
			if (outcome.kind === 'saved') {
				// `/(player)/(named)` is the route ID of home, `/`.
				await goto(resolve('/(player)/(named)'), { invalidate: [SESSION_DEPENDENCY] });
			} else if (outcome.kind === 'signed-out') {
				// The answer has cleared the cookie, so the session's end travels in the address (spec rule 6.4.4).
				await goto(resolve(signInPageFor(page.url, outcome.ended)));
			} else if (outcome.kind === 'failed') {
				notice = { tone: 'error', text: outcome.message };
			} else {
				fieldError = outcome.message;
			}
		} catch {
			notice = { tone: 'error', text: SERVER_FAILED };
		} finally {
			saving = false;
		}
	}

	/** "Not you? Sign out" ends the session and returns to sign-in (spec rule 4.8.2.5). */
	async function signOutAndLeave() {
		try {
			await signOut();
			await goto(resolve('/sign-in'));
		} catch {
			notice = { tone: 'error', text: SERVER_FAILED };
		}
	}
</script>

<svelte:head>
	<title>Your name · The Gold Ballot</title>
</svelte:head>

<NameScreen
	email={data.player.email}
	prefill={data.player.display_name ?? data.player.suggested_name ?? ''}
	{fieldError}
	{notice}
	{saving}
	ceremony={data.season}
	onsubmit={takeSeat}
	onsignout={signOutAndLeave}
/>
