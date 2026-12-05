<script lang="ts">
	import { untrack } from 'svelte';
	import DisplayNameField from '#lib/ui/DisplayNameField.svelte';
	import Notice, { type NoticeContent } from '#lib/ui/Notice.svelte';
	import TwoPanel from '#lib/ui/TwoPanel.svelte';
	import type { Ceremony } from '#lib/ui/ceremony.ts';

	/**
	 * The name step of a first sign-in, in the two-panel layout of sign-in (spec rules 3.1.3 and 4.5.2).
	 * `fieldError` sits beside the field (spec rule 4.8.2.3); `notice` is any other failure. `onsubmit` reports the
	 * typed name, and `onsignout` a press of "Sign out" (spec rule 4.8.2.5). `ceremony` is the current season the
	 * dark panel shows, if any.
	 */
	let {
		email,
		prefill,
		fieldError,
		notice,
		saving,
		ceremony,
		onsubmit,
		onsignout
	}: {
		email: string;
		prefill: string;
		fieldError: string | null;
		notice: NoticeContent | null;
		saving: boolean;
		ceremony: Ceremony | null;
		onsubmit: (displayName: string) => void;
		onsignout: () => void;
	} = $props();

	/**
	 * The field's value. `prefill` sets it once; from then on it is the player's, so a refusal keeps what they typed
	 * whatever else the page passes in.
	 */
	let displayName = $state(untrack(() => prefill));
</script>

<TwoPanel {ceremony}>
	<div class="flex flex-col gap-3">
		<p class="text-xs font-medium tracking-[0.1em] text-muted uppercase">One last thing</p>
		<h1 class="font-display text-5xl">What should we call you?</h1>
		<p class="text-lg text-muted">This is the name other players see.</p>
	</div>

	<!-- `novalidate`: an empty name goes to the server too, so every refusal shows its bounds beside the field. -->
	<form
		class="flex flex-col gap-4"
		novalidate
		onsubmit={(event) => {
			event.preventDefault();
			onsubmit(displayName);
		}}
	>
		<DisplayNameField bind:value={displayName} {fieldError} />
		{#if notice}
			<Notice {notice} />
		{/if}
		<button type="submit" class="btn btn-block btn-neutral btn-lg" disabled={saving}>
			Take my seat
		</button>
		<p class="text-sm text-muted">
			Signed in as {email}. Not you?
			<button type="button" class="link" onclick={onsignout}>Sign out</button>
		</p>
	</form>
</TwoPanel>
