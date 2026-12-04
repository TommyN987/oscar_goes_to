<script lang="ts">
	import type { AdminPlayer } from '#lib/api/admin.ts';
	import ConfirmDialog from '#lib/ui/ConfirmDialog.svelte';
	import Notice, { type NoticeContent } from '#lib/ui/Notice.svelte';

	/**
	 * The admin's players (spec rule 4.8.8): `players` as the server lists them, newest first, each with Name, Email,
	 * Joined and Remove, except the admin's own row, `ownId`, which says "You" (spec rules 4.8.8.1 and 4.8.8.3).
	 * Remove asks first, and `onremove` reports a confirmed removal (spec rule 4.8.8.2). `notice` shows a failed one,
	 * and `busy` disables Remove while a request runs.
	 */
	let {
		players,
		ownId,
		notice,
		busy,
		onremove
	}: {
		players: AdminPlayer[];
		ownId: number;
		notice: NoticeContent | null;
		busy: boolean;
		onremove: (playerId: number) => void;
	} = $props();

	/** A date such as "Mar 14, 2026", in the viewer's time zone. */
	const joinedFormat = new Intl.DateTimeFormat('en-US', { dateStyle: 'medium' });

	const counted = $derived(players.length === 1 ? '1 player' : `${players.length} players`);

	/** The player Remove was pressed for, whom the confirmation names. */
	let pending: AdminPlayer | null = $state(null);
	let confirmation: ConfirmDialog;

	/** A player who has not chosen a name yet goes by their email. */
	const nameOf = (player: AdminPlayer) => player.display_name ?? player.email;
</script>

<main class="mx-auto flex w-full max-w-5xl flex-col gap-10 px-6 py-12">
	<div class="flex flex-col gap-2">
		<p class="text-xs font-medium tracking-[0.1em] text-muted uppercase">Admin / Players</p>
		<h1 class="font-display text-5xl">Who’s in the room.</h1>
		<p class="text-lg text-muted">
			{counted}, newest first. Removing a player deletes their predictions and blocks their Google
			account.
		</p>
	</div>

	{#if notice}
		<Notice {notice} />
	{/if}

	<!-- At phone width the table scrolls inside its box, and the page keeps its width. -->
	<div class="overflow-x-auto">
		<table class="table">
			<thead>
				<tr>
					<th scope="col">Name</th>
					<th scope="col">Email</th>
					<th scope="col">Joined</th>
					<th scope="col"><span class="sr-only">Action</span></th>
				</tr>
			</thead>
			<tbody>
				{#each players as player (player.id)}
					<tr>
						<td>
							<span class="flex items-center gap-2">
								{#if player.display_name === null}
									<span class="text-muted">No name yet</span>
								{:else}
									<span class="font-medium">{player.display_name}</span>
								{/if}
								{#if player.id === ownId}
									<span class="badge badge-sm badge-neutral">You</span>
								{/if}
							</span>
						</td>
						<td class="text-muted">{player.email}</td>
						<td class="whitespace-nowrap text-muted">
							{joinedFormat.format(new Date(player.joined_at))}
						</td>
						<td>
							{#if player.id !== ownId}
								<button
									type="button"
									class="link"
									aria-label="Remove {nameOf(player)}"
									disabled={busy}
									onclick={() => {
										pending = player;
										confirmation.open();
									}}
								>
									Remove
								</button>
							{/if}
						</td>
					</tr>
				{/each}
			</tbody>
		</table>
	</div>
</main>

<ConfirmDialog
	bind:this={confirmation}
	eyebrow="Admin / Players"
	heading="Remove {pending === null ? 'this player' : nameOf(pending)}?"
	body="Their predictions are deleted and this Google account is blocked."
	confirmLabel="Remove player"
	onconfirm={() => {
		if (pending !== null) {
			onremove(pending.id);
		}
	}}
/>
