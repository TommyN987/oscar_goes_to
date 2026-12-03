<script lang="ts">
	import Notice, { type NoticeContent } from '#lib/ui/Notice.svelte';
	import TwoPanel from '#lib/ui/TwoPanel.svelte';

	/**
	 * The sign-in page's two panels. `notice`, if any, sits above the button (spec rule 4.8.10.2);
	 * `oncontinue` reports a press, after which the button stays disabled until Back restores the page (spec rule 4.8.1.4).
	 */
	let { notice, oncontinue }: { notice: NoticeContent | null; oncontinue: () => void } = $props();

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

<TwoPanel>
	<div class="flex flex-col gap-3">
		<p class="text-xs font-medium tracking-[0.1em] text-muted uppercase">
			Your seat at awards night
		</p>
		<h1 class="font-display text-5xl">The ballot is yours.</h1>
		<p class="text-lg text-muted">Make your predictions. Follow your favorites.</p>
	</div>

	<div class="flex flex-col gap-4">
		{#if notice}
			<Notice {notice} />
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
</TwoPanel>
