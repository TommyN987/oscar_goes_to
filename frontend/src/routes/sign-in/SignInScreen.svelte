<script lang="ts">
	import { resolve } from '$app/paths';
	import Notice, { type NoticeContent } from '#lib/ui/Notice.svelte';
	import TwoPanel from '#lib/ui/TwoPanel.svelte';
	import type { Ceremony } from '#lib/ui/ceremony.ts';

	/**
	 * The sign-in page's two panels. `notice`, if any, sits above the button (spec rule 4.8.10.2);
	 * `oncontinue` reports a press, after which the button stays disabled until Back restores the page (spec rule 4.8.1.4).
	 * `blocked` shows the refusal of an account the admin removed instead, whose button reports through `oncontinue`
	 * too (spec rule 4.8.10.3). `ceremony` is the current season the dark panel shows, if any (spec rule 4.8.1.1).
	 */
	let {
		notice,
		blocked,
		ceremony,
		oncontinue
	}: {
		notice: NoticeContent | null;
		blocked: boolean;
		ceremony: Ceremony | null;
		oncontinue: () => void;
	} = $props();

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

<TwoPanel {ceremony}>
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
			<!-- Google's button until pressed, then a plain one: "Opening Google…" is not one of Google's texts. -->
			<button
				type="button"
				class={[
					'btn btn-block btn-lg',
					opening
						? 'btn-neutral'
						: 'gap-2.5 border-google-stroke bg-google-fill px-3 font-google text-sm font-medium text-google-text'
				]}
				disabled={opening}
				onclick={continueWithGoogle}
			>
				{#if opening}
					Opening Google…
				{:else}
					<!-- Google's G, unaltered (spec rule 4.8.1.5). -->
					<svg class="size-5 shrink-0" viewBox="0 0 48 48" aria-hidden="true">
						<path
							class="fill-google-red"
							d="M24 9.5c3.54 0 6.71 1.22 9.21 3.6l6.85-6.85C35.9 2.38 30.47 0 24 0 14.62 0 6.51 5.38 2.56 13.22l7.98 6.19C12.43 13.72 17.74 9.5 24 9.5z"
						/>
						<path
							class="fill-google-blue"
							d="M46.98 24.55c0-1.57-.15-3.09-.38-4.55H24v9.02h12.94c-.58 2.96-2.26 5.48-4.78 7.18l7.73 6c4.51-4.18 7.09-10.36 7.09-17.65z"
						/>
						<path
							class="fill-google-yellow"
							d="M10.53 28.59c-.48-1.45-.76-2.99-.76-4.59s.27-3.14.76-4.59l-7.98-6.19C.92 16.46 0 20.12 0 24c0 3.88.92 7.54 2.56 10.78l7.97-6.19z"
						/>
						<path
							class="fill-google-green"
							d="M24 48c6.48 0 11.93-2.13 15.89-5.81l-7.73-6c-2.15 1.45-4.92 2.3-8.16 2.3-6.26 0-11.57-4.22-13.47-9.91l-7.98 6.19C6.51 42.62 14.62 48 24 48z"
						/>
					</svg>
					Continue with Google
				{/if}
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
