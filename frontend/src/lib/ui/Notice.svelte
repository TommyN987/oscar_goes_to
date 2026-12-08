<script module lang="ts">
	/**
	 * What a notice says: `info` for what the player chose or what happened to them, `success` for something
	 * they asked for that is now done, `error` for a failure.
	 */
	export type NoticeContent = { tone: 'info' | 'success' | 'error'; text: string };
</script>

<script lang="ts">
	/**
	 * The spec's Notice pattern: an outlined message with an icon, which only decorates.
	 * A page may move the focus to a notice, by its `id`, to make sure a screen reader hears it; it is never a Tab stop.
	 */
	let { notice, id }: { notice: NoticeContent; id?: string } = $props();
</script>

<div
	{id}
	tabindex="-1"
	role={notice.tone === 'error' ? 'alert' : 'status'}
	class={[
		'alert items-start alert-outline',
		{ info: 'alert-info', success: 'alert-success', error: 'alert-error' }[notice.tone]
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
		{:else if notice.tone === 'success'}
			<path d="m8 12.5 2.5 2.5L16 9.5" />
		{:else}
			<path d="M12 11v5M12 7.5v.01" />
		{/if}
	</svg>
	<span>{notice.text}</span>
</div>
