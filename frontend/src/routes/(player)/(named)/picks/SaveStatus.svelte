<script lang="ts">
	import type { SaveStatus } from './ballot-editor.svelte.ts';

	/**
	 * The ballot page's one save status (spec rule 4.2.5): saving, every change saved, or a failure with a retry
	 * (spec rule 6.4.2). The status is one live region whose words change, so a screen reader hears each change.
	 * A retry moves focus to it first, as the retry button goes once the save starts.
	 */
	let { status, onretry }: { status: SaveStatus; onretry: () => void } = $props();

	let statusElement: HTMLParagraphElement;

	function retry() {
		statusElement.focus();
		onretry();
	}
</script>

<div class="flex flex-wrap items-center gap-3 text-sm">
	<p
		bind:this={statusElement}
		role="status"
		tabindex="-1"
		class={[
			'flex items-center gap-2',
			{ saving: '', saved: 'text-success', failed: 'text-error' }[status]
		]}
	>
		{#if status === 'saving'}
			<span class="loading loading-xs loading-spinner" aria-hidden="true"></span>
			Saving…
		{:else}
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
				{#if status === 'saved'}
					<path d="m8 12.5 2.5 2.5L16 9.5" />
				{:else}
					<path d="M12 8v5M12 16.5v.01" />
				{/if}
			</svg>
			{status === 'saved' ? 'All changes saved' : 'Couldn’t save your pick.'}
		{/if}
	</p>
	{#if status === 'failed'}
		<button type="button" class="btn btn-sm" onclick={retry}>Try again</button>
	{/if}
</div>
