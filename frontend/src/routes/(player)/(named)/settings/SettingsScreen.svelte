<script lang="ts">
	import DisplayNameField from '#lib/ui/DisplayNameField.svelte';
	import Notice, { type NoticeContent } from '#lib/ui/Notice.svelte';

	/**
	 * Settings (spec rule 4.8.9): the display name, the Google account, and deletion behind a confirmation.
	 * `fieldError` sits beside the field, as on the name step (spec rule 4.8.9.1). Any other failure shows beside the
	 * action that failed: `nameNotice`, `signOutNotice` or `deletionNotice`. `saved` says the last save stored the name;
	 * the page sets it once `displayName` is the stored one. `busy` disables the buttons while a request runs.
	 * `onsave` reports the typed name, `onsignout` a press of "Sign out", and `ondelete` a confirmed deletion.
	 */
	let {
		email,
		displayName,
		fieldError,
		nameNotice,
		signOutNotice,
		deletionNotice,
		saved,
		busy,
		onsave,
		onsignout,
		ondelete
	}: {
		email: string;
		displayName: string;
		fieldError: string | null;
		nameNotice: NoticeContent | null;
		signOutNotice: NoticeContent | null;
		deletionNotice: NoticeContent | null;
		saved: boolean;
		busy: boolean;
		onsave: (displayName: string) => void;
		onsignout: () => void;
		ondelete: () => void;
	} = $props();

	/** The stored name. A derived tells its readers only when its value changes, not at every update of the props. */
	const storedName = $derived(displayName);

	/**
	 * The field's value. It is the stored name until the player types, and again once a save changes the stored name;
	 * a refusal leaves the stored name as it was, so the field keeps what they typed.
	 */
	let typedName = $derived(storedName);

	let confirmation: HTMLDialogElement;
	const id = $props.id();
	const confirmationHeadingId = `${id}-confirmation`;
	const confirmationBodyId = `${id}-confirmation-body`;
</script>

<main class="mx-auto flex w-full max-w-5xl flex-col gap-10 px-6 py-12">
	<div class="flex flex-col gap-2">
		<p class="text-xs font-medium tracking-[0.1em] text-muted uppercase">Account / Settings</p>
		<h1 class="font-display text-5xl">Settings</h1>
		<p class="text-lg text-muted">Change your name, sign out, or leave the game.</p>
	</div>

	<div class="grid items-start gap-10 lg:grid-cols-[minmax(0,1fr)_21.5rem]">
		<div class="flex flex-col gap-10">
			<!-- `novalidate`: an empty name goes to the server too, so every refusal shows its bounds beside the field. -->
			<form
				class="flex max-w-md flex-col gap-4"
				novalidate
				onsubmit={(event) => {
					event.preventDefault();
					onsave(typedName);
				}}
			>
				<DisplayNameField
					bind:value={typedName}
					{fieldError}
					hint="1–40 characters, must be unique. This is the name other players see."
				/>
				<div class="flex items-center gap-4">
					<button type="submit" class="btn btn-neutral" disabled={busy}>Save</button>
					<!-- Always present, so a screen reader announces the text when it appears. -->
					<!-- "Saved." goes once the field holds anything but the stored name. -->
					<p role="status" class="text-success">
						{saved && typedName === storedName ? 'Saved.' : ''}
					</p>
				</div>
				{#if nameNotice}
					<Notice notice={nameNotice} />
				{/if}
			</form>

			<hr class="border-line" />

			<section class="flex flex-col gap-4">
				<div class="flex flex-wrap items-center justify-between gap-4">
					<div class="flex flex-col gap-1">
						<p class="font-medium">Signed in with Google as {email}</p>
						<p class="text-sm text-muted">
							Your email comes from Google and can’t be changed here.
						</p>
					</div>
					<button type="button" class="btn" disabled={busy} onclick={onsignout}>Sign out</button>
				</div>
				{#if signOutNotice}
					<Notice notice={signOutNotice} />
				{/if}
			</section>
		</div>

		<!-- Not named through `aria-labelledby`, which crashed Firefox under the accessibility scan. -->
		<aside class="flex flex-col gap-5 bg-base-300 px-6 py-8">
			<p class="text-xs font-medium tracking-[0.1em] text-accent uppercase">Leaving the game</p>
			<h2 class="font-display text-2xl">Delete your account</h2>
			<p class="text-lg text-muted">
				Your account, your predictions and your favorites are removed. This cannot be undone.
			</p>
			<button
				type="button"
				class="btn btn-block btn-outline btn-error btn-lg"
				disabled={busy}
				onclick={() => confirmation.showModal()}
				{@attach (button) => {
					// The confirmation returned focus here, and then the request disabled the button; focus went nowhere.
					if (deletionNotice !== null && !busy) {
						button.focus();
					}
				}}
			>
				Delete my account
			</button>
			{#if deletionNotice}
				<Notice notice={deletionNotice} />
			{/if}
		</aside>
	</div>
</main>

<!-- Escape closes it as Back does. -->
<dialog
	bind:this={confirmation}
	class="modal"
	aria-labelledby={confirmationHeadingId}
	aria-describedby={confirmationBodyId}
>
	<div class="modal-box flex flex-col gap-4">
		<p class="text-xs font-medium tracking-[0.1em] text-accent uppercase">Leaving the game</p>
		<h2 id={confirmationHeadingId} class="font-display text-2xl">Delete your account?</h2>
		<p id={confirmationBodyId} class="text-lg">
			Your account, your predictions and your favorites are removed. This cannot be undone.
		</p>
		<form method="dialog" class="modal-action">
			<button class="btn">Back</button>
			<button
				type="button"
				class="btn btn-outline btn-error"
				onclick={() => {
					confirmation.close();
					ondelete();
				}}
			>
				Yes, delete everything
			</button>
		</form>
	</div>
</dialog>
