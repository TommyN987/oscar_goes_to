<script lang="ts">
	import { resolve } from '$app/paths';
	import Notice, { type NoticeContent } from '#lib/ui/Notice.svelte';
	import TwoPanel from '#lib/ui/TwoPanel.svelte';

	/**
	 * The sign-in page's two panels. `notice`, if any, sits above the button (spec rule 4.8.10.2);
	 * `oncontinue` reports a press, after which the button stays disabled until Back restores the page (spec rule 4.8.1.4).
	 * `blocked` shows the refusal of an account the admin removed instead, whose button reports through `oncontinue`
	 * too (spec rule 4.8.10.3).
	 */
	let {
		notice,
		blocked,
		oncontinue
	}: { notice: NoticeContent | null; blocked: boolean; oncontinue: () => void } = $props();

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
	{#if blocked}
		<div class="flex flex-col gap-3">
			<p class="text-xs font-medium tracking-[0.1em] text-muted uppercase">Sign-in</p>
			<h1 class="font-display text-5xl">This account can’t join.</h1>
			<p class="text-lg text-muted">This Google account was removed from the game by the admin.</p>
		</div>
		<button
			type="button"
			class="btn btn-block btn-lg"
			disabled={opening}
			onclick={continueWithGoogle}
		>
			Use a different Google account
		</button>
	{:else}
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
					<a class="link" href={resolve('/privacy')}>Read the privacy note</a>
				</p>
			</div>
		</div>
	{/if}
</TwoPanel>
