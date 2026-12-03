<script lang="ts">
	import { untrack } from 'svelte';
	import Notice, { type NoticeContent } from '#lib/ui/Notice.svelte';
	import TwoPanel from '#lib/ui/TwoPanel.svelte';

	/**
	 * The name step of a first sign-in, in the two-panel layout of sign-in (spec rules 3.1.3 and 4.5.2).
	 * `fieldError` sits beside the field (spec rule 4.8.2.3); `notice` is any other failure. `onsubmit` reports the
	 * typed name, and `onsignout` a press of "Sign out" (spec rule 4.8.2.5).
	 */
	let {
		email,
		prefill,
		fieldError,
		notice,
		saving,
		onsubmit,
		onsignout
	}: {
		email: string;
		prefill: string;
		fieldError: string | null;
		notice: NoticeContent | null;
		saving: boolean;
		onsubmit: (displayName: string) => void;
		onsignout: () => void;
	} = $props();

	/**
	 * The field's value. `prefill` sets it once; from then on it is the player's, so a refusal keeps what they typed
	 * whatever else the page passes in.
	 */
	let displayName = $state(untrack(() => prefill));

	const id = $props.id();
	const errorId = `${id}-error`;
	const ruleId = `${id}-rule`;
</script>

<TwoPanel>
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
		<div class="fieldset">
			<label class="fieldset-legend" for={id}>Display name</label>
			<input
				{id}
				class={['input w-full', fieldError !== null && 'input-error']}
				autocomplete="nickname"
				required
				bind:value={displayName}
				{@attach (input) => {
					// A refused name is read out: focus returns to the field, which the message describes.
					// The pressed button was disabled while saving, so focus had nowhere else to go.
					if (fieldError !== null) {
						input.focus();
					}
				}}
				aria-invalid={fieldError !== null}
				aria-describedby={fieldError === null ? ruleId : `${errorId} ${ruleId}`}
			/>
			{#if fieldError !== null}
				<p id={errorId} class="flex items-center gap-2 text-error">
					<svg
						class="size-4 shrink-0"
						viewBox="0 0 24 24"
						fill="none"
						stroke="currentColor"
						stroke-width="1.5"
						stroke-linecap="round"
						aria-hidden="true"
					>
						<circle cx="12" cy="12" r="9" />
						<path d="M12 8v5M12 16.5v.01" />
					</svg>
					<span>{fieldError}</span>
				</p>
			{/if}
			<p id={ruleId} class="label">1–40 characters, must be unique</p>
		</div>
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
