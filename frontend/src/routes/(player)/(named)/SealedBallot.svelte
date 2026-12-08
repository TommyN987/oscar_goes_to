<script lang="ts">
	import type { Ballot } from '#lib/api/ballot.ts';
	import type { Season } from '#lib/api/season.ts';
	import { ceremonyTitle } from '#lib/ui/ceremony.ts';
	import DarkBanner from '#lib/ui/DarkBanner.svelte';
	import { lockTime } from '#lib/ui/instant.ts';
	import Notice from '#lib/ui/Notice.svelte';
	import BallotTabs from './BallotTabs.svelte';
	import PicksNumeral from './PicksNumeral.svelte';
	import { splitByWillWin, type BallotRow } from './your-ballot.ts';

	/**
	 * "Your ballot" from the lock: the sealed, read-only view, with no Edit link and no toggle (spec rule 4.2.15).
	 * The head and the "Picks locked" banner are the prototype's sealed frame; the Numeral block keeps the picks and
	 * favorites until results bring points, and each row shows its category and the prediction, with the favorite
	 * under it. "Winner" and "Result" arrive with spec rule 4.2.16 at P8.3 (P6.5's choices).
	 * `lockRefused` says the player came here because a save was refused as locked: a notice then says their last
	 * change was not saved (spec rules 4.2.17 and 6.4.3).
	 */
	let {
		season,
		ballot,
		lockRefused
	}: {
		season: Pick<Season, 'ceremony' | 'lock_at' | 'categories'>;
		ballot: Ballot;
		lockRefused: boolean;
	} = $props();

	const tabs = $derived(splitByWillWin(season.categories, ballot));
	const noPick = $derived(
		ballot.picks.every((picks) => picks.will_win === null && picks.should_win === null)
	);
	// What a tab without rows reads (rule 6.4.5; P6.5's choices).
	const tabList = $derived([
		{
			name: 'Saved picks',
			rows: tabs.yourPicks,
			empty: 'You saved no predictions before picks locked.'
		},
		{ name: 'No prediction', rows: tabs.unpicked, empty: 'Every category has a prediction.' }
	]);

	// The rows' columns at tablet width and up; on a phone each row stacks its cells, each with its column's label.
	const COLUMNS = 'sm:grid sm:grid-cols-[1.1fr_2fr] sm:items-center sm:gap-4';
	const LABEL = 'text-xs font-medium tracking-[0.1em] text-muted uppercase';
</script>

{#snippet rows(tabRows: readonly BallotRow[])}
	<!--
		An ARIA table of rows, not a native one: on a phone each row stacks its cells (P6.4's choices), and a table
		whose display changes loses its semantics in Safari.
	-->
	<div role="table" class="flex flex-col">
		<div role="row" class="sr-only bg-base-300 px-4 py-3 sm:not-sr-only {COLUMNS} {LABEL}">
			<span role="columnheader">Category</span>
			<span role="columnheader">Your prediction</span>
		</div>
		{#each tabRows as row (row.category.key)}
			<div role="row" class="flex flex-col gap-2 border-b border-line px-4 py-4 {COLUMNS}">
				<span role="cell" class="font-medium">{row.category.name}</span>
				<span role="cell" class="flex flex-col">
					<span aria-hidden="true" class="sm:hidden {LABEL}">Your prediction</span>
					{#if row.willWin === null}
						<span class="text-muted">—</span>
					{:else}
						<span class="text-lg font-medium">{row.willWin.headline}</span>
						{#if row.willWin.detail !== null}
							<span class="text-sm text-muted">{row.willWin.detail}</span>
						{/if}
					{/if}
					{#if row.shouldWin !== null}
						<span class="text-sm text-accent">Should win: {row.shouldWin.headline}</span>
					{/if}
				</span>
			</div>
		{/each}
	</div>
{/snippet}

<main class="mx-auto flex w-full max-w-6xl flex-col gap-10 px-6 py-12">
	{#if lockRefused}
		<!-- Home moves the focus here after the navigation, so a screen reader hears it (review of P6.5). -->
		<Notice
			id="lock-refused"
			notice={{
				tone: 'info',
				text: `Picks locked at ${lockTime(season.lock_at)}. Your last change came after the lock, so it wasn’t saved.`
			}}
		/>
	{/if}
	<div class="flex flex-col gap-6 lg:flex-row lg:items-end lg:justify-between">
		<div class="flex flex-col gap-2">
			<p class="text-xs font-medium tracking-[0.1em] text-muted uppercase">
				{ceremonyTitle(season.ceremony)} / Picks locked
			</p>
			<h1 class="font-display text-5xl">The ballot is sealed.</h1>
			<p class="text-lg text-muted">The guessing is over. Now let the movies do the talking.</p>
		</div>
		<PicksNumeral {tabs} {noPick} sealed />
	</div>

	<DarkBanner
		eyebrow="Picks locked"
		sentence={`${lockTime(season.lock_at)}. Your predictions can no longer be changed.`}
		figure="READ ONLY"
	/>

	<BallotTabs tabs={tabList} table={rows} />
</main>
