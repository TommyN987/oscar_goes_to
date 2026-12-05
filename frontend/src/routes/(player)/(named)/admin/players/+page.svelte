<script lang="ts">
	import { goto, invalidate } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { PLAYERS_DEPENDENCY, removePlayer } from '#lib/api/admin.ts';
	import { SERVER_FAILED } from '#lib/api/failure.ts';
	import { signInPageFor } from '#lib/session/sign-in.ts';
	import type { NoticeContent } from '#lib/ui/Notice.svelte';
	import AdminPlayersScreen from './AdminPlayersScreen.svelte';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	let notice: NoticeContent | null = $state(null);
	let busy = $state(false);

	/** Removes the player, confirmed on the screen, and reads the list again (spec rule 4.8.8.2). */
	async function remove(playerId: number) {
		busy = true;
		notice = null;
		try {
			const outcome = await removePlayer(playerId);
			if (outcome.kind === 'signed-out') {
				await goto(resolve(signInPageFor(page.url, outcome.ended)));
				return;
			}
			if (outcome.kind === 'failed') {
				notice = { tone: 'error', text: outcome.message };
			}
			// A player another request removed first is gone as well, so the list is read again either way.
			await invalidate(PLAYERS_DEPENDENCY);
		} catch {
			notice = { tone: 'error', text: SERVER_FAILED };
		} finally {
			busy = false;
		}
	}
</script>

<svelte:head>
	<title>Players · The Gold Ballot</title>
</svelte:head>

<AdminPlayersScreen
	players={data.players}
	blocked={data.blocked}
	ownId={data.player.player_id}
	{notice}
	{busy}
	onremove={remove}
/>
