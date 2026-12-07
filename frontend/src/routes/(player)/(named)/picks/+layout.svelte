<script lang="ts">
	import { beforeNavigate, goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { untrack } from 'svelte';
	import { setPick } from '#lib/api/ballot.ts';
	import { signInPageFor } from '#lib/session/sign-in.ts';
	import { BallotEditor } from './ballot-editor.svelte.ts';
	import { setBallotEditing } from './ballot-editing.ts';
	import CategoryList from './CategoryList.svelte';
	import { holdUntilSaved } from './leaving.ts';
	import type { LayoutProps } from './$types';

	let { data, children }: LayoutProps = $props();

	// The first read seeds the editor, which then holds the truth while the player stays on the ballot.
	const editor = untrack(
		() =>
			new BallotEditor(data.ballot, {
				save: setPick,
				onSignedOut: (ended) => void goto(resolve(signInPageFor(page.url, ended)))
			})
	);

	// The server's clock runs on from its reading at the layout's start by the browser's elapsed time,
	// so a viewer's wrong clock does not move the countdown (spec rule 4.2.8).
	const clockOffset = untrack(() => Date.parse(data.season.server_time)) - Date.now();
	let serverNow = $state(Date.now() + clockOffset);
	$effect(() => {
		const ticking = setInterval(() => (serverNow = Date.now() + clockOffset), 1000);
		return () => clearInterval(ticking);
	});

	setBallotEditing({ editor, serverNow: () => serverNow });

	// The editor ends with the ballot's pages, so a player who leaves them waits for its saves (spec rule 6.4.2).
	// Only the player's own moves wait: the app's, such as the way to sign-in after a session ends, go at once.
	beforeNavigate((navigation) => {
		const staying = navigation.to?.route.id?.startsWith('/(player)/(named)/picks') ?? false;
		if (!staying && (navigation.type === 'link' || navigation.type === 'popstate')) {
			// The URL is the held navigation's own destination, which SvelteKit has resolved already.
			// eslint-disable-next-line svelte/no-navigation-without-resolve
			void holdUntilSaved(navigation, editor, (url) => goto(url));
		}
	});
</script>

<div class="flex flex-1 flex-col lg:flex-row">
	<CategoryList
		categories={data.season.categories}
		pickOf={(category, kind) => editor.pickOf(category, kind)}
		current={page.params.category ?? ''}
	/>
	{@render children()}
</div>
