<script module lang="ts">
	/** What a notice says: `info` for what the player chose or what happened to them, `error` for a failure. */
	export type NoticeContent = { tone: 'info' | 'error'; text: string };
</script>

<script lang="ts">
	/** The spec's Notice pattern: an outlined message with an icon, which only decorates. */
	let { notice }: { notice: NoticeContent } = $props();
</script>

<div
	role={notice.tone === 'error' ? 'alert' : 'status'}
	class={[
		'alert items-start alert-outline',
		notice.tone === 'error' ? 'alert-error' : 'alert-info'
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
		{:else}
			<path d="M12 11v5M12 7.5v.01" />
		{/if}
	</svg>
	<span>{notice.text}</span>
</div>
