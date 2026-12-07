<script lang="ts">
	import { afterNavigate } from '$app/navigation';
	import { getBallotEditing } from '../ballot-editing.ts';
	import CategoryBallot from './CategoryBallot.svelte';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const { editor, serverNow } = getBallotEditing();

	// Between categories the focus goes to the new one's heading, not back to the top of the page, so a keyboard
	// user reaches its toggles at once (P6.3's choices). Arriving from elsewhere keeps SvelteKit's reset to the top.
	afterNavigate(({ from, to }) => {
		if (from?.route.id === to?.route.id) {
			document.getElementById('category-name')?.focus();
		}
	});
</script>

<svelte:head>
	<title>{data.category.name} · Make your picks · The Gold Ballot</title>
</svelte:head>

<CategoryBallot
	season={data.season}
	serverNow={serverNow()}
	category={data.category}
	position={data.position}
	total={data.season.categories.length}
	previous={data.previous}
	next={data.next}
	pickOf={(category, kind) => editor.pickOf(category, kind)}
	status={editor.status}
	onchoose={(kind, nominee) => editor.choose(data.category.key, kind, nominee)}
	onretry={() => editor.retry()}
/>
