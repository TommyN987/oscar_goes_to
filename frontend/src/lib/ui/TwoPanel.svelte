<script lang="ts">
	import type { Snippet } from 'svelte';
	import { resolve } from '$app/paths';
	import { type Ceremony, ceremonyTitle } from './ceremony.ts';
	import { ceremonyStart } from './instant.ts';

	/**
	 * The two-panel layout of sign-in and the name step (spec rules 4.5.1 and 4.5.2): the dark panel, and
	 * `children` in the form panel above its closing line, which is these pages' footer: the independence notice and
	 * the privacy-note link (spec rules 4.5.6 and 3.5.4; P5.1's choices). The dark panel shows the current season's title,
	 * numeral and date, from `ceremony` (spec rule 4.8.1.1); without a season it shows none of them.
	 */
	let { ceremony, children }: { ceremony: Ceremony | null; children: Snippet } = $props();
</script>

<main class="grid min-h-screen lg:grid-cols-[48.33%_minmax(0,1fr)]">
	<section class="bg-neutral p-4 text-neutral-content lg:p-7">
		<div class="flex h-full flex-col border border-neutral-line p-6 lg:p-9">
			<p class="font-display text-2xl text-primary">The Gold Ballot</p>
			<div class="mt-12 flex flex-col gap-5 lg:mt-22">
				{#if ceremony}
					<p class="text-xs font-medium tracking-[0.1em] text-primary uppercase">
						{ceremonyTitle(ceremony.ceremony)}
					</p>
				{/if}
				<!-- Not a heading: the page's one heading is the form panel's. -->
				<p class="font-display text-5xl leading-tight lg:text-6xl">
					Great films.<br />Bold predictions.
				</p>
				<p class="max-w-80 text-lg text-neutral-muted">
					For the films you believe in. And the ones you just know will win.
				</p>
			</div>
			<!-- With a season the numeral fills the space under the rule; without one the rule keeps to the foot. -->
			<hr class={['mt-14 border-neutral-line', !ceremony && 'lg:mt-auto']} />
			<!-- The numerals only repeat the title above, so a screen reader skips them. -->
			{#if ceremony}
				<p
					aria-hidden="true"
					class="hidden flex-1 items-center justify-center font-display text-[240px] leading-[240px] text-primary lg:flex"
				>
					{ceremony.ceremony}
				</p>
			{/if}
			<div class="mt-6 flex items-center gap-5">
				{#if ceremony}
					<p aria-hidden="true" class="font-display text-7xl leading-none text-primary lg:hidden">
						{ceremony.ceremony}
					</p>
				{/if}
				<div class="flex flex-col gap-4">
					<p class="text-xs font-medium tracking-[0.1em] text-primary uppercase">
						Guess the Oscars with Tommy
					</p>
					{#if ceremony}
						<p class="text-xs font-medium tracking-[0.1em] text-neutral-muted uppercase">
							{ceremonyStart(ceremony.lock_at)}
						</p>
					{/if}
				</div>
			</div>
		</div>
	</section>

	<section class="flex items-center justify-center px-6 py-12">
		<div class="flex w-full max-w-md flex-col gap-8">
			{@render children()}

			<hr class="border-line" />
			<p class="flex flex-col gap-1 text-sm text-muted">
				<span>An independent celebration of cinema. Not affiliated with the Academy.</span>
				<a class="link" href={resolve('/privacy')}>Privacy note</a>
			</p>
		</div>
	</section>
</main>
