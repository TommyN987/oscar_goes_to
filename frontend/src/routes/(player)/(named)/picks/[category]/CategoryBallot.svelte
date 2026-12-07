<script lang="ts">
	import { resolve } from '$app/paths';
	import type { PickKind } from '#lib/api/ballot.ts';
	import type { Season, SeasonCategory } from '#lib/api/season.ts';
	import { ceremonyTitle } from '#lib/ui/ceremony.ts';
	import { countdownToLock } from '#lib/ui/countdown.ts';
	import DarkBanner from '#lib/ui/DarkBanner.svelte';
	import { ceremonyDay, lockTime } from '#lib/ui/instant.ts';
	import type { SaveStatus as Status } from '../ballot-editor.svelte.ts';
	import SaveStatus from '../SaveStatus.svelte';
	import { PICK_LABELS, toggleName } from './toggle-name.ts';

	/**
	 * One category of "Make your picks" (spec rule 4.2.1): the lock notice with its countdown from the server's time
	 * (spec rule 4.2.8), the category as a labeled group of toggle rows (spec rules 4.2.3 and 6.3.1), the page's one
	 * save status (spec rule 4.2.5), and the way to the neighbouring categories and the review (spec rule 4.2.9).
	 * Pressing a toggle chooses its nominee, and pressing a pressed one clears that pick (spec rule 4.2.4).
	 * `previous` and `next` are the neighbouring categories' keys; `null` for none, and Next then opens "Your ballot".
	 */
	let {
		season,
		serverNow,
		category,
		position,
		total,
		previous,
		next,
		pickOf,
		status,
		onchoose,
		onretry
	}: {
		season: Pick<Season, 'ceremony' | 'lock_at'>;
		serverNow: number;
		category: SeasonCategory;
		position: number;
		total: number;
		previous: string | null;
		next: string | null;
		pickOf: (category: string, kind: PickKind) => string | null;
		status: Status;
		onchoose: (kind: PickKind, nominee: string | null) => void;
		onretry: () => void;
	} = $props();

	const KINDS: readonly PickKind[] = ['will_win', 'should_win'];

	function press(kind: PickKind, nominee: string) {
		onchoose(kind, pickOf(category.key, kind) === nominee ? null : nominee);
	}
</script>

<main class="flex min-w-0 flex-1 flex-col gap-8 px-6 py-10 lg:px-12">
	<p class="text-xs font-medium tracking-[0.1em] text-muted uppercase">
		{ceremonyTitle(season.ceremony)} / {ceremonyDay(season.lock_at)}
	</p>
	<DarkBanner
		eyebrow="The red carpet is almost ready"
		sentence={`Picks lock ${lockTime(season.lock_at)}, when the ceremony begins.`}
		figure={countdownToLock(season.lock_at, serverNow)}
	/>
	<div class="flex flex-col gap-2">
		<p class="text-xs font-medium tracking-[0.1em] text-muted uppercase">
			Category {String(position).padStart(2, '0')} / {total}
		</p>
		<!-- `tabindex`: the page moves the focus here between categories. -->
		<h1 id="category-name" tabindex="-1" class="font-display text-4xl lg:text-5xl">
			{category.name}
		</h1>
		<p class="text-lg text-muted">
			Pick who will take home the gold. Add a personal favorite if you like.
		</p>
	</div>

	<div role="group" aria-labelledby="category-name" class="flex flex-col">
		<div
			aria-hidden="true"
			class="hidden justify-end gap-2 pb-2 text-xs font-medium tracking-[0.1em] text-muted uppercase sm:flex"
		>
			<span class="w-40 text-center">One prediction</span>
			<span class="w-40 text-center">Optional favorite</span>
		</div>
		{#each category.nominees as nominee (nominee.key)}
			<div
				class={[
					'flex flex-col gap-3 border-b border-line bg-base-100 p-4 sm:flex-row sm:items-center',
					pickOf(category.key, 'will_win') === nominee.key && 'bg-selected'
				]}
			>
				<div class="flex min-w-0 flex-1 flex-col gap-1">
					<span class="text-lg font-medium">{nominee.headline}</span>
					{#if nominee.detail !== null}
						<span class="text-sm text-muted">{nominee.detail}</span>
					{/if}
				</div>
				<div class="flex gap-2">
					{#each KINDS as kind (kind)}
						{@const pressed = pickOf(category.key, kind) === nominee.key}
						<button
							type="button"
							aria-pressed={pressed}
							aria-label={toggleName(kind, nominee, category.nominees)}
							class={[
								'btn flex-1 border-line-control font-medium sm:w-40 sm:flex-none',
								pressed && kind === 'will_win' && 'btn-neutral',
								pressed && kind === 'should_win' && 'border-accent bg-selected'
							]}
							onclick={() => press(kind, nominee.key)}
						>
							<svg
								class="size-4 shrink-0"
								viewBox="0 0 24 24"
								fill="none"
								stroke="currentColor"
								stroke-width="1.5"
								stroke-linecap="round"
								aria-hidden="true"
							>
								{#if kind === 'will_win'}
									<circle cx="12" cy="12" r="8" />
									{#if pressed}<circle cx="12" cy="12" r="4" fill="currentColor" />{/if}
								{:else if pressed}
									<path d="m6 12.5 4 4L18 8.5" />
								{/if}
							</svg>
							{PICK_LABELS[kind]}
						</button>
					{/each}
				</div>
			</div>
		{/each}
	</div>

	<div class="flex flex-wrap items-center justify-between gap-3">
		<SaveStatus {status} {onretry} />
		<p class="text-xs text-muted">One prediction and one optional favorite per category.</p>
	</div>
	<hr class="border-line" />
	<div class="flex flex-wrap items-center justify-between gap-3">
		{#if previous !== null}
			<a class="btn" href={resolve('/(player)/(named)/picks/[category]', { category: previous })}>
				Previous category
			</a>
		{/if}
		<div class="ml-auto flex flex-wrap gap-3">
			<a class="btn" href={resolve('/(player)/(named)')}>Review my ballot</a>
			<a
				class="btn btn-neutral"
				href={next === null
					? resolve('/(player)/(named)')
					: resolve('/(player)/(named)/picks/[category]', { category: next })}
			>
				Next category
			</a>
		</div>
	</div>
</main>
