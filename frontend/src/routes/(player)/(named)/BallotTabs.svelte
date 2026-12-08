<script lang="ts">
	import type { Snippet } from 'svelte';
	import type { BallotRow, BallotTab } from './your-ballot.ts';

	/**
	 * The tabs of "Your ballot", each named with its count, the first open (spec rule 4.2.10; P6.4's choices). They
	 * follow the WAI-ARIA tabs pattern: arrow keys, Home and End move between the tabs and open the one they reach.
	 * A tab with rows shows them through `table`, the view's own; one without reads its `empty` line (rule 6.4.5).
	 */
	let { tabs, table }: { tabs: readonly BallotTab[]; table: Snippet<[readonly BallotRow[]]> } =
		$props();

	let open = $state(0);

	const uid = $props.id();
	const tabId = (index: number) => `${uid}-tab-${index}`;
	const panelId = (index: number) => `${uid}-panel-${index}`;

	function moveBetweenTabs(event: KeyboardEvent) {
		const to = {
			ArrowRight: (open + 1) % tabs.length,
			ArrowLeft: (open - 1 + tabs.length) % tabs.length,
			Home: 0,
			End: tabs.length - 1
		}[event.key];
		if (to === undefined) {
			return;
		}
		event.preventDefault();
		open = to;
		document.getElementById(tabId(open))?.focus();
	}
</script>

<div class="flex min-w-0 flex-col gap-6">
	<div role="tablist" aria-label="Your ballot" class="tabs-border tabs">
		{#each tabs as tab, index (tab.name)}
			<button
				type="button"
				role="tab"
				id={tabId(index)}
				class={['tab', open === index ? 'tab-active' : 'text-muted']}
				aria-selected={open === index}
				aria-controls={panelId(index)}
				tabindex={open === index ? 0 : -1}
				onclick={() => (open = index)}
				onkeydown={moveBetweenTabs}
			>
				{tab.name} ({tab.rows.length})
			</button>
		{/each}
	</div>
	{#each tabs as tab, index (tab.name)}
		<div
			role="tabpanel"
			id={panelId(index)}
			aria-labelledby={tabId(index)}
			tabindex="0"
			hidden={open !== index}
		>
			{#if tab.rows.length === 0}
				<p class="py-4 text-muted">{tab.empty}</p>
			{:else}
				{@render table(tab.rows)}
			{/if}
		</div>
	{/each}
</div>
