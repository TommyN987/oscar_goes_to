<script lang="ts">
	import { resolve } from '$app/paths';
	import type { PickKind } from '#lib/api/ballot.ts';
	import type { SeasonCategory } from '#lib/api/season.ts';

	/**
	 * The ballot's category list (spec rule 4.2.2) under its progress (spec rule 4.2.7): every category in the
	 * season's order, each ticked once it has a will-win pick, the open one marked current. It is a sidebar at
	 * desktop width; on a phone the list folds away under the progress until opened.
	 * `pickOf` is the editor's, so a tick follows a pick as soon as it is pressed.
	 */
	let {
		categories,
		pickOf,
		current
	}: {
		categories: readonly Pick<SeasonCategory, 'key' | 'name'>[];
		pickOf: (category: string, kind: PickKind) => string | null;
		current: string;
	} = $props();

	// On a phone the list is open on the category it was opened on, so choosing another folds it again.
	let openedOn = $state<string | null>(null);
	const expanded = $derived(openedOn === current);

	const picked = $derived(
		categories.filter((category) => pickOf(category.key, 'will_win') !== null).length
	);
</script>

<nav aria-label="Categories" class="flex flex-col gap-4 bg-base-300 p-6 lg:w-80 lg:shrink-0 lg:p-8">
	<div class="flex flex-col gap-2">
		<p class="text-xs font-medium tracking-[0.1em] text-muted uppercase">Your ballot</p>
		<p class="font-display text-2xl">{picked} of {categories.length} picked</p>
		<!-- The sentence above says what the bar shows. -->
		<progress
			aria-hidden="true"
			class="progress h-1 progress-primary"
			value={picked}
			max={categories.length}
		></progress>
	</div>
	<button
		type="button"
		class="btn self-start btn-sm lg:hidden"
		aria-expanded={expanded}
		aria-controls="category-list"
		onclick={() => (openedOn = expanded ? null : current)}
	>
		All categories
	</button>
	<!-- `role`: Tailwind's reset takes the markers off, and Safari then drops the list's role. -->
	<ol id="category-list" role="list" class={[expanded ? 'flex' : 'hidden', 'flex-col lg:flex']}>
		{#each categories as category, index (category.key)}
			<li>
				<a
					href={resolve('/(player)/(named)/picks/[category]', { category: category.key })}
					aria-current={category.key === current ? 'page' : undefined}
					aria-label={pickOf(category.key, 'will_win') === null
						? undefined
						: `${category.name}, picked`}
					class={[
						'flex items-center gap-3 border-b border-line py-2 text-sm',
						category.key === current ? 'font-semibold' : 'text-muted'
					]}
				>
					<span aria-hidden="true" class="w-6 text-xs">{String(index + 1).padStart(2, '0')}</span>
					<span class="flex-1">{category.name}</span>
					{#if pickOf(category.key, 'will_win') !== null}
						<!-- The link's label says "picked", so the tick is not shown by its colour alone. -->
						<svg
							class="size-4 shrink-0 text-success"
							viewBox="0 0 24 24"
							fill="none"
							stroke="currentColor"
							stroke-width="1.5"
							stroke-linecap="round"
							aria-hidden="true"
						>
							<path d="m6 12.5 4 4L18 8.5" />
						</svg>
					{/if}
				</a>
			</li>
		{/each}
	</ol>
</nav>
