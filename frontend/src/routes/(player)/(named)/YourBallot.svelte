<script lang="ts">
	import { resolve } from '$app/paths';
	import type { Ballot } from '#lib/api/ballot.ts';
	import type { Season } from '#lib/api/season.ts';
	import { ceremonyTitle } from '#lib/ui/ceremony.ts';
	import { countdownToLock } from '#lib/ui/countdown.ts';
	import DarkBanner from '#lib/ui/DarkBanner.svelte';
	import HowItWorks from './HowItWorks.svelte';
	import { lockTime } from '#lib/ui/instant.ts';
	import { ballotSummary, splitByWillWin, type BallotRow } from './your-ballot.ts';

	/**
	 * "Your ballot" while the season is Open: the Page head with the Numeral block, will-win picks out of the
	 * categories and the summary (spec rule 4.2.11); the lock notice, counting down from the server's clock
	 * (spec rule 4.2.8); then the two tabs, split by will-win pick, each row with its
	 * category, will-win, should-win or a dash, and Edit (spec rule 4.2.10).
	 * The tabs follow the WAI-ARIA tabs pattern, "Your picks" open first (P6.4's choices). Beside them the Guidance
	 * panel leads to the first unpicked category while one remains (spec rule 4.2.12).
	 * A ballot without any pick, of either kind, is the invitation beside "How it works" instead (spec rule 4.2.13).
	 */
	let {
		season,
		ballot,
		serverNow
	}: {
		season: Pick<Season, 'ceremony' | 'lock_at' | 'categories'>;
		ballot: Ballot;
		serverNow: number;
	} = $props();

	const tabs = $derived(splitByWillWin(season.categories, ballot));
	const total = $derived(season.categories.length);
	const noPick = $derived(
		ballot.picks.every((picks) => picks.will_win === null && picks.should_win === null)
	);
	// "Finish my ballot" opens the first category in the season's order without a will-win pick (spec rule 4.2.12).
	const firstUnpicked = $derived(tabs.unpicked.at(0));

	type Tab = 'yourPicks' | 'unpicked';
	const TABS: readonly Tab[] = ['yourPicks', 'unpicked'];
	const TAB_NAMES: Record<Tab, string> = { yourPicks: 'Your picks', unpicked: 'Unpicked' };
	// What a tab without rows reads (rule 6.4.5; review of P6.4).
	const EMPTY_TABS: Record<Tab, string> = {
		yourPicks: 'No predictions yet. A category joins this tab once you pick who will win.',
		unpicked: 'Every category has a prediction.'
	};
	let open = $state<Tab>('yourPicks');

	const uid = $props.id();
	const tabId = (tab: Tab) => `${uid}-tab-${tab}`;
	const panelId = (tab: Tab) => `${uid}-panel-${tab}`;

	/** Arrow keys, Home and End move between the tabs and open the one they reach, as the pattern asks. */
	function moveBetweenTabs(event: KeyboardEvent) {
		const at = TABS.indexOf(open);
		const to = {
			ArrowRight: (at + 1) % TABS.length,
			ArrowLeft: (at - 1 + TABS.length) % TABS.length,
			Home: 0,
			End: TABS.length - 1
		}[event.key];
		if (to === undefined) {
			return;
		}
		event.preventDefault();
		open = TABS[to];
		document.getElementById(tabId(open))?.focus();
	}

	// The rows' columns at tablet width and up; on a phone each row stacks its cells, each with its column's label.
	const COLUMNS = 'sm:grid sm:grid-cols-[1.1fr_1.6fr_1.2fr_4rem] sm:items-center sm:gap-4';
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
			<span role="columnheader">Will win</span>
			<span role="columnheader">Should win · optional</span>
			<span role="columnheader"><span class="sr-only">Edit</span></span>
		</div>
		{#each tabRows as row (row.category.key)}
			<div role="row" class="flex flex-col gap-2 border-b border-line px-4 py-4 {COLUMNS}">
				<span role="cell" class="font-medium">{row.category.name}</span>
				<span role="cell" class="flex flex-col">
					<span aria-hidden="true" class="sm:hidden {LABEL}">Will win</span>
					{#if row.willWin === null}
						<span class="text-muted">—</span>
					{:else}
						<span class="text-lg font-medium">{row.willWin.headline}</span>
						{#if row.willWin.detail !== null}
							<span class="text-sm text-muted">{row.willWin.detail}</span>
						{/if}
					{/if}
				</span>
				<span role="cell" class="flex flex-col">
					<span aria-hidden="true" class="sm:hidden {LABEL}">Should win · optional</span>
					{#if row.shouldWin === null}
						<span class="text-muted">—</span>
					{:else}
						<span class="font-medium text-accent">{row.shouldWin.headline}</span>
					{/if}
				</span>
				<span role="cell">
					<a
						class="link"
						href={resolve('/(player)/(named)/picks/[category]', { category: row.category.key })}
						>Edit<span class="sr-only"> {row.category.name}</span></a
					>
				</span>
			</div>
		{/each}
	</div>
{/snippet}

<main class="mx-auto flex w-full max-w-6xl flex-col gap-10 px-6 py-12">
	<div class="flex flex-col gap-6 lg:flex-row lg:items-end lg:justify-between">
		<div class="flex flex-col gap-2">
			<p class="text-xs font-medium tracking-[0.1em] text-muted uppercase">
				{ceremonyTitle(season.ceremony)} / Your personal ballot
			</p>
			<h1 class="font-display text-5xl">Your night. Your predictions.</h1>
			<p class="text-lg text-muted">
				{noPick
					? 'Every great awards night starts with a hunch.'
					: 'Head or heart? Here’s where you landed. Every pick is saved automatically.'}
			</p>
		</div>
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
			<p class="text-sm text-muted">{ballotSummary(tabs)}</p>
		</div>
	</div>

	<DarkBanner
		eyebrow={noPick ? 'Your picks are open' : 'Your picks are still open'}
		sentence={noPick
			? `Picks lock ${lockTime(season.lock_at)}, when the ceremony begins.`
			: `Edit any prediction until ${lockTime(season.lock_at)}, when the ceremony begins.`}
		figure={countdownToLock(season.lock_at, serverNow)}
	/>

	<div class="grid gap-10 lg:grid-cols-[1fr_20rem] lg:items-start">
		{#if noPick}
			<div class="flex flex-col items-start gap-5 border border-line p-8">
				<p class="text-xs font-medium tracking-[0.1em] text-accent uppercase">
					The first pick is the fun part
				</p>
				<!-- The head's numeral says the same. -->
				<p aria-hidden="true" class="font-display text-6xl text-accent">00</p>
				<h2 class="font-display text-4xl">Your ballot is waiting.</h2>
				<p class="text-lg text-muted">
					You haven’t made any predictions yet. Start with {season.categories[0].name}, then work
					your way through all {total} categories.
				</p>
				<a class="btn btn-neutral btn-lg" href={resolve('/(player)/(named)/picks')}>
					Make my first pick
				</a>
				<p class="text-sm text-muted">Your picks appear here as you make them.</p>
			</div>
			<HowItWorks />
		{:else}
			<div class="flex min-w-0 flex-col gap-6">
				<div role="tablist" aria-label="Your ballot" class="tabs-border tabs">
					{#each TABS as tab (tab)}
						<button
							type="button"
							role="tab"
							id={tabId(tab)}
							class={['tab', open === tab ? 'tab-active' : 'text-muted']}
							aria-selected={open === tab}
							aria-controls={panelId(tab)}
							tabindex={open === tab ? 0 : -1}
							onclick={() => (open = tab)}
							onkeydown={moveBetweenTabs}
						>
							{TAB_NAMES[tab]} ({tabs[tab].length})
						</button>
					{/each}
				</div>
				{#each TABS as tab (tab)}
					<div
						role="tabpanel"
						id={panelId(tab)}
						aria-labelledby={tabId(tab)}
						tabindex="0"
						hidden={open !== tab}
					>
						{#if tabs[tab].length === 0}
							<p class="py-4 text-muted">{EMPTY_TABS[tab]}</p>
						{:else}
							{@render rows(tabs[tab])}
						{/if}
					</div>
				{/each}
			</div>
			<aside class="flex flex-col gap-5 bg-base-300 px-6 py-8">
				<p class="text-xs font-medium tracking-[0.1em] text-accent uppercase">
					Before the big night
				</p>
				<h2 class="font-display text-2xl">Still time to change your mind.</h2>
				<p class="text-lg text-muted">
					Your prediction is who you think will win. Your “should win” is who you’re rooting for.
					They don’t have to match.
				</p>
				{#if firstUnpicked !== undefined}
					<hr class="border-line" />
					<h3 class="text-xl font-medium">
						{tabs.unpicked.length}
						{tabs.unpicked.length === 1 ? 'category' : 'categories'} to go
					</h3>
					<p class="text-muted">
						There’s more gold to call. Fill the remaining categories before picks lock.
					</p>
					<a
						class="btn btn-block btn-neutral btn-lg"
						href={resolve('/(player)/(named)/picks/[category]', {
							category: firstUnpicked.category.key
						})}
					>
						Finish my ballot
					</a>
				{/if}
				<p class="text-sm text-muted">
					No final submission needed. Every pick saves automatically.
				</p>
			</aside>
		{/if}
	</div>
</main>
