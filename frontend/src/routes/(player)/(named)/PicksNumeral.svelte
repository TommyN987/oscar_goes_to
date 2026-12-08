<script lang="ts">
	import { ballotSummary, type BallotTabs } from './your-ballot.ts';

	/**
	 * The Numeral block of "Your ballot": will-win picks out of the categories, and the summary (spec rule 4.2.11).
	 * It draws a bar under picks, and a rule while the ballot holds none of either kind, as the prototype does.
	 */
	let {
		tabs,
		noPick,
		sealed = false
	}: { tabs: BallotTabs; noPick: boolean; sealed?: boolean } = $props();

	const total = $derived(tabs.yourPicks.length + tabs.unpicked.length);
</script>

<div class="flex flex-col gap-2 lg:w-64">
	<p class="flex items-baseline gap-2">
		<span class="font-display text-5xl">{String(tabs.yourPicks.length).padStart(2, '0')}</span>
		<span class="text-lg text-muted">/ {total} categories</span>
	</p>
	{#if noPick}
		<hr class="border-line" />
	{:else}
		<!-- The figure above says what the bar shows. -->
		<progress
			aria-hidden="true"
			class="progress h-1 progress-primary"
			value={tabs.yourPicks.length}
			max={total}
		></progress>
	{/if}
	<p class="text-sm text-muted">{ballotSummary(tabs, { sealed })}</p>
</div>
