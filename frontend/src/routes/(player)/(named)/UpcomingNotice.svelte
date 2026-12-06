<script lang="ts">
	import { type Ceremony, ceremonyTitle } from '#lib/ui/ceremony.ts';
	import { lockDay, lockTime } from '#lib/ui/instant.ts';

	/**
	 * The Upcoming notice (spec rules 4.2.14, 4.8.3.1 and 4.8.3.2): the Page head, then the Dark banner with the lock
	 * time in the viewer's zone (spec rule 6.1.2). Nothing on it can be picked. The nominations date and the category
	 * names join with P5.3.
	 */
	let { season }: { season: Ceremony } = $props();
</script>

<main class="mx-auto flex w-full max-w-5xl flex-col gap-10 px-6 py-12">
	<div class="flex flex-col gap-2">
		<p class="text-xs font-medium tracking-[0.1em] text-muted uppercase">
			{ceremonyTitle(season.ceremony)} / Coming soon
		</p>
		<h1 class="font-display text-5xl">The nominees aren’t in yet.</h1>
		<p class="text-lg text-muted">The ballot opens as soon as they are announced.</p>
	</div>

	<div
		class="flex flex-col gap-6 bg-neutral p-6 text-neutral-content sm:flex-row sm:items-center sm:justify-between lg:p-9"
	>
		<div class="flex flex-col gap-2">
			<p class="text-xs font-medium tracking-[0.1em] text-primary uppercase">Mark your calendar</p>
			<p class="text-lg">Picks lock {lockTime(season.lock_at)}.</p>
		</div>
		<!-- The figure repeats the lock line's day, so a screen reader skips it. -->
		<p aria-hidden="true" class="font-display text-3xl whitespace-nowrap text-primary">
			{lockDay(season.lock_at)}
		</p>
	</div>
</main>
