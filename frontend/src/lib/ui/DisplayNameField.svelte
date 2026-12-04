<script lang="ts">
	/**
	 * The display-name field of the name step and of settings, with the rules and errors of spec rule 4.8.2.3.
	 * `value` is bound: the screen that holds it decides what fills it first. `fieldError` sits beside the field,
	 * describes it, and takes focus back to it, so a refused name is read out. `hint` states the rules under the field.
	 */
	let {
		value = $bindable(),
		fieldError,
		hint = '1–40 characters, must be unique'
	}: { value: string; fieldError: string | null; hint?: string } = $props();

	const id = $props.id();
	const errorId = `${id}-error`;
	const ruleId = `${id}-rule`;
</script>

<div class="fieldset">
	<label class="fieldset-legend" for={id}>Display name</label>
	<input
		{id}
		class={['input w-full', fieldError !== null && 'input-error']}
		autocomplete="nickname"
		required
		bind:value
		{@attach (input) => {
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
	<p id={ruleId} class="label whitespace-normal">{hint}</p>
</div>
