<script lang="ts">
	/**
	 * "How it works", a Guidance panel: the game in four steps, the last stating how a prediction scores (spec rule
	 * 1.4.1) and what other players see (spec rule 1.2.6), as rule 4.5.5 asks. The empty ballot (spec rule 4.2.13)
	 * and the Upcoming notice show it (P6.4's choices).
	 */
	const STEPS: readonly (readonly [string, string])[] = [
		['Call the winner', 'Choose who you think will win in each category.'],
		['Follow your heart', 'Add an optional “should win” favorite. It can be a different nominee.'],
		['Change your mind', 'Picks save automatically. Edit them until the ceremony begins.'],
		[
			'Keep score',
			'Every correct prediction scores one point. Other players see your score, never your picks.'
		]
	];
</script>

<aside class="flex flex-col gap-5 bg-base-300 px-6 py-8">
	<p class="text-xs font-medium tracking-[0.1em] text-accent uppercase">How it works</p>
	<!-- `role`: Tailwind's reset takes the markers off, and Safari then drops the list's role. -->
	<ol role="list" class="flex flex-col gap-5">
		{#each STEPS as [title, text], index (title)}
			<li class="grid grid-cols-[2rem_1fr] gap-x-2">
				<span aria-hidden="true" class="row-span-2 font-display text-xl text-accent">
					{String(index + 1).padStart(2, '0')}
				</span>
				<span class="text-lg font-medium">{title}</span>
				<span class="text-muted">{text}</span>
			</li>
		{/each}
	</ol>
</aside>
