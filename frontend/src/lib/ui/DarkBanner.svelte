<script lang="ts">
	/**
	 * The spec's Dark banner pattern: an eyebrow and a sentence, with a figure beside them in the display face.
	 * The figure restates what the sentence gives in full, a day or the time left until it, so a screen reader skips it.
	 */
	let { eyebrow, sentence, figure }: { eyebrow: string; sentence: string; figure: string } =
		$props();
</script>

<div
	class="flex flex-col gap-6 bg-neutral p-6 text-neutral-content sm:flex-row sm:items-center sm:justify-between lg:p-9"
>
	<div class="flex flex-col gap-2">
		<p class="text-xs font-medium tracking-[0.1em] text-primary uppercase">{eyebrow}</p>
		<p class="text-lg">{sentence}</p>
	</div>
	<p aria-hidden="true" class="font-display text-3xl whitespace-nowrap text-primary">
		{figure}
	</p>
</div>
