<script lang="ts">
	import { afterNavigate } from '$app/navigation';
	import { page } from '$app/state';
	import { ServerClock } from '#lib/ui/server-clock.svelte.ts';
	import ApiStatus from './ApiStatus.svelte';
	import SealedBallot from './SealedBallot.svelte';
	import UpcomingNotice from './UpcomingNotice.svelte';
	import YourBallot from './YourBallot.svelte';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	// The server's clock, from the root layout's latest reading; "Your ballot" counts down from it (spec rule 4.2.8).
	const clock = new ServerClock(() => data.season?.server_time ?? null);

	// A save refused as locked brought the player here: its notice takes the focus, after SvelteKit's own reset,
	// as a notice already in the page when it arrives is not announced (review of P6.5).
	afterNavigate(() => {
		if (page.state.lockRefused === true) {
			document.getElementById('lock-refused')?.focus();
		}
	});
</script>

<svelte:head>
	<title>
		{data.kind === 'ballot' || data.kind === 'sealed'
			? 'Your ballot · The Gold Ballot'
			: 'The Gold Ballot'}
	</title>
</svelte:head>

{#if data.kind === 'upcoming'}
	<UpcomingNotice season={data.season} />
{:else if data.kind === 'ballot'}
	<YourBallot season={data.season} ballot={data.ballot} serverNow={clock.now} />
{:else if data.kind === 'sealed'}
	<!-- The page state says a save was just refused as locked; a reload drops it (P6.5's choices). -->
	<SealedBallot
		season={data.season}
		ballot={data.ballot}
		lockRefused={page.state.lockRefused === true}
	/>
{:else}
	<main class="hero flex-1">
		<div class="hero-content flex-col text-center">
			<h1 class="text-4xl font-semibold tracking-widest sm:text-6xl">THE GOLD BALLOT</h1>
			<p class="text-base-content/70">Guess the Oscars with Tommy</p>
			<ApiStatus status={data.liveness.status} />
		</div>
	</main>
{/if}
