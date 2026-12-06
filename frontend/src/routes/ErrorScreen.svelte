<script lang="ts">
	import { resolve } from '$app/paths';

	/**
	 * What a page that could not be shown says, inside the shell: for `status` 404, that the page does not exist,
	 * with a link to the ballot (spec rules 4.5.8 and 4.8.10.1); for any other, that the server failed and a refresh
	 * may help (spec rule 4.8.10.5).
	 */
	let { status }: { status: number } = $props();
</script>

<main class="flex flex-1 flex-col items-center justify-center gap-5 px-6 py-18 text-center">
	{#if status === 404}
		<p class="text-xs font-medium tracking-[0.1em] text-accent uppercase">Page not found</p>
		<h1 class="font-display text-4xl lg:text-5xl">This scene didn’t make the final cut.</h1>
		<p class="max-w-120 text-lg text-muted">
			The page you asked for doesn’t exist, or it has moved.
		</p>
		<a class="btn btn-neutral btn-lg" href={resolve('/(player)/(named)')}>Back to the ballot</a>
	{:else}
		<p class="text-xs font-medium tracking-[0.1em] text-accent uppercase">Something broke</p>
		<h1 class="font-display text-4xl lg:text-5xl">Something went wrong on our side.</h1>
		<p class="max-w-120 text-lg text-muted">Refresh to try again.</p>
		<button type="button" class="btn btn-neutral btn-lg" onclick={() => location.reload()}>
			Refresh
		</button>
	{/if}
</main>
