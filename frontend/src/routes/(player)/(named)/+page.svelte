<script lang="ts">
	import { ServerClock } from '#lib/ui/server-clock.svelte.ts';
	import ApiStatus from './ApiStatus.svelte';
	import UpcomingNotice from './UpcomingNotice.svelte';
	import YourBallot from './YourBallot.svelte';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	// The server's clock, from the root layout's latest reading; "Your ballot" counts down from it (spec rule 4.2.8).
	const clock = new ServerClock(() => data.season?.server_time ?? null);
</script>

<svelte:head>
	<title>{data.kind === 'ballot' ? 'Your ballot · The Gold Ballot' : 'The Gold Ballot'}</title>
</svelte:head>

{#if data.kind === 'upcoming'}
	<UpcomingNotice season={data.season} />
{:else if data.kind === 'ballot'}
	<YourBallot season={data.season} ballot={data.ballot} serverNow={clock.now} />
{:else}
	<main class="hero flex-1">
		<div class="hero-content flex-col text-center">
			<h1 class="text-4xl font-semibold tracking-widest sm:text-6xl">THE GOLD BALLOT</h1>
			<p class="text-base-content/70">Guess the Oscars with Tommy</p>
			<ApiStatus status={data.liveness.status} />
		</div>
	</main>
{/if}
