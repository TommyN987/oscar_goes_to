<script lang="ts">
	import type { Snippet } from 'svelte';

	/**
	 * The two-panel layout of sign-in and the name step (spec rules 4.5.1 and 4.5.2): the dark panel, and
	 * `children` in the form panel above the independence notice. The dark panel's season, numeral and date
	 * come with plan item P4.4.
	 */
	let { children }: { children: Snippet } = $props();
</script>

<main class="grid min-h-screen lg:grid-cols-[48.33%_minmax(0,1fr)]">
	<section class="bg-neutral p-4 text-neutral-content lg:p-7">
		<div class="flex h-full flex-col border border-neutral-line p-6 lg:p-9">
			<p class="font-display text-2xl text-primary">The Gold Ballot</p>
			<div class="mt-12 flex flex-col gap-5 lg:mt-22">
				<!-- Not a heading: the page's one heading is the form panel's. -->
				<p class="font-display text-5xl leading-tight lg:text-6xl">
					Great films.<br />Bold predictions.
				</p>
				<p class="max-w-80 text-lg text-neutral-muted">
					For the films you believe in. And the ones you just know will win.
				</p>
			</div>
			<div class="mt-auto flex flex-col gap-4 pt-14">
				<hr class="border-neutral-line" />
				<p class="text-xs font-medium tracking-[0.1em] text-primary uppercase">
					Guess the Oscars with Tommy
				</p>
			</div>
		</div>
	</section>

	<section class="flex items-center justify-center px-6 py-12">
		<div class="flex w-full max-w-md flex-col gap-8">
			{@render children()}

			<hr class="border-line" />
			<p class="text-sm text-muted">
				An independent celebration of cinema. Not affiliated with the Academy.
			</p>
		</div>
	</section>
</main>
