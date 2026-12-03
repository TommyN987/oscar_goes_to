<script lang="ts">
	import type { Notice } from '#lib/session/sign-in.ts';

	/**
	 * The sign-in page's two panels. `notice`, if any, sits above the button (spec rule 4.8.10.2);
	 * `oncontinue` reports a press, after which the button stays disabled until Back restores the page (spec rule 4.8.1.4).
	 */
	let { notice, oncontinue }: { notice: Notice | null; oncontinue: () => void } = $props();

	/** Set by a press, so a second press finds the button disabled; cleared when Back restores the page. */
	let opening = $state(false);

	function continueWithGoogle() {
		opening = true;
		oncontinue();
	}
</script>

<!-- Back from Google's consent page may restore this page as it was left, from the back/forward cache. -->
<svelte:window
	onpageshow={(event) => {
		if (event.persisted) {
			opening = false;
		}
	}}
/>

<!-- The two-panel layout (spec rule 4.5.1). The dark panel's season, numeral and date come with plan item P4.4. -->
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
			<div class="flex flex-col gap-3">
				<p class="text-xs font-medium tracking-[0.1em] text-muted uppercase">
					Your seat at awards night
				</p>
				<h1 class="font-display text-5xl">The ballot is yours.</h1>
				<p class="text-lg text-muted">Make your predictions. Follow your favorites.</p>
			</div>

			<div class="flex flex-col gap-4">
				{#if notice}
					<!-- The spec's Notice pattern: an outlined message with an icon; the icon only decorates. -->
					<div
						role={notice.tone === 'error' ? 'alert' : 'status'}
						class={[
							'alert items-start alert-outline',
							notice.tone === 'error' ? 'alert-error' : 'alert-info'
						]}
					>
						<svg
							class="mt-0.5 size-4 shrink-0"
							viewBox="0 0 24 24"
							fill="none"
							stroke="currentColor"
							stroke-width="1.5"
							stroke-linecap="round"
							aria-hidden="true"
						>
							<circle cx="12" cy="12" r="9" />
							{#if notice.tone === 'error'}
								<path d="M12 8v5M12 16.5v.01" />
							{:else}
								<path d="M12 11v5M12 7.5v.01" />
							{/if}
						</svg>
						<span>{notice.text}</span>
					</div>
				{/if}
				<button
					type="button"
					class="btn btn-block btn-neutral btn-lg"
					disabled={opening}
					onclick={continueWithGoogle}
				>
					{opening ? 'Opening Google…' : 'Continue with Google'}
				</button>
				<div class="flex flex-col gap-1 text-sm text-muted">
					<p>We use your Google account only to confirm your email.</p>
					<p>
						<!-- `resolve` is typed by the app's routes, and `/privacy` arrives with plan item P3.11, which switches to it. -->
						<!-- eslint-disable-next-line svelte/no-navigation-without-resolve -->
						<a class="link" href="/privacy">Read the privacy note</a>
					</p>
				</div>
			</div>

			<hr class="border-line" />
			<p class="text-sm text-muted">
				An independent celebration of cinema. Not affiliated with the Academy.
			</p>
		</div>
	</section>
</main>
