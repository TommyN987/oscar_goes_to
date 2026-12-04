<script lang="ts">
	/**
	 * A confirmation before an action that cannot be undone, such as deleting an account (spec rule 4.8.9.4)
	 * or removing a player (spec rule 4.8.8.2). `open()` shows it as a modal; Back and Escape close it,
	 * and only the confirm button reports, through `onconfirm`, after closing it.
	 * The heading names the dialog and the body describes it.
	 */
	let {
		eyebrow,
		heading,
		body,
		confirmLabel,
		onconfirm
	}: {
		eyebrow: string;
		heading: string;
		body: string;
		confirmLabel: string;
		onconfirm: () => void;
	} = $props();

	let dialog: HTMLDialogElement;
	const id = $props.id();
	const headingId = `${id}-heading`;
	const bodyId = `${id}-body`;

	export function open() {
		dialog.showModal();
	}
</script>

<!-- Escape closes it as Back does. -->
<dialog bind:this={dialog} class="modal" aria-labelledby={headingId} aria-describedby={bodyId}>
	<div class="modal-box flex flex-col gap-4">
		<p class="text-xs font-medium tracking-[0.1em] text-accent uppercase">{eyebrow}</p>
		<h2 id={headingId} class="font-display text-2xl">{heading}</h2>
		<p id={bodyId} class="text-lg">{body}</p>
		<form method="dialog" class="modal-action">
			<button class="btn">Back</button>
			<button
				type="button"
				class="btn btn-outline btn-error"
				onclick={() => {
					dialog.close();
					onconfirm();
				}}
			>
				{confirmLabel}
			</button>
		</form>
	</div>
</dialog>
