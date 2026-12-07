<script module lang="ts">
	import type { Season } from '#lib/api/season.ts';

	/** What the Upcoming notice shows of the current season. */
	export type UpcomingSeason = Pick<
		Season,
		'ceremony' | 'lock_at' | 'nominations_on' | 'categories'
	>;
</script>

<script lang="ts">
	import { calendarDay, calendarDayShort } from '#lib/ui/calendar-date.ts';
	import { ceremonyTitle } from '#lib/ui/ceremony.ts';
	import DarkBanner from '#lib/ui/DarkBanner.svelte';
	import HowItWorks from './HowItWorks.svelte';
	import { lockDay, lockTime } from '#lib/ui/instant.ts';

	/**
	 * The Upcoming notice (spec rules 4.2.14 and 4.8.3.1–4.8.3.3): the Page head; the Dark banner with the nominations
	 * date when the season file gives one (spec rule 4.1.11) and the lock time in the viewer's zone always (spec rule
	 * 6.1.2); then the category names in the season's order, each awaiting nominees, beside "How it works" (P6.4's
	 * choices). Nothing on it can be picked.
	 */
	let { season }: { season: UpcomingSeason } = $props();

	/** The banner's sentence and its figure: the nominations day when the file gives it, else the lock's day. */
	const banner = $derived.by(() => {
		const lockLine = `Picks lock ${lockTime(season.lock_at)}.`;
		if (season.nominations_on === null) {
			return { sentence: lockLine, figure: lockDay(season.lock_at) };
		}
		return {
			sentence: `Nominations: ${calendarDay(season.nominations_on)}. ${lockLine}`,
			figure: calendarDayShort(season.nominations_on)
		};
	});
</script>

<main class="mx-auto flex w-full max-w-5xl flex-col gap-10 px-6 py-12">
	<div class="flex flex-col gap-2">
		<p class="text-xs font-medium tracking-[0.1em] text-muted uppercase">
			{ceremonyTitle(season.ceremony)} / Coming soon
		</p>
		<h1 class="font-display text-5xl">The nominees aren’t in yet.</h1>
		<p class="text-lg text-muted">The ballot opens as soon as they are announced.</p>
	</div>

	<DarkBanner eyebrow="Mark your calendar" sentence={banner.sentence} figure={banner.figure} />

	<div class="grid gap-10 lg:grid-cols-[1fr_20rem]">
		<div class="flex flex-col gap-4">
			<p id="category-count" class="text-xs font-medium tracking-[0.1em] text-muted uppercase">
				{season.categories.length} categories
			</p>
			<!-- `role`: Tailwind's reset takes the markers off, and Safari then drops the list's role. -->
			<ol role="list" aria-labelledby="category-count" class="gap-10 xl:columns-2">
				{#each season.categories as category, index (category.key)}
					<li class="flex break-inside-avoid items-center gap-4 border-b border-line py-3">
						<span aria-hidden="true" class="w-6 text-xs text-muted">
							{String(index + 1).padStart(2, '0')}
						</span>
						<span class="flex-1 font-medium">{category.name}</span>
						<span class="text-sm text-muted">Awaiting nominees</span>
					</li>
				{/each}
			</ol>
		</div>
		<HowItWorks />
	</div>
</main>
