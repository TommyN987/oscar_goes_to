<script lang="ts">
	import './layout.css';
	import favicon from '#lib/assets/favicon.svg';
	import { afterNavigate, goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import type { RouteId } from '$app/types';
	import { SERVER_FAILED } from '#lib/api/failure.ts';
	import { signOut } from '#lib/api/session.ts';
	import type { NoticeContent } from '#lib/ui/Notice.svelte';
	import Shell, { type ShellPlayer } from './Shell.svelte';
	import type { LayoutProps } from './$types';

	/**
	 * Every page renders inside the shell, the error page included (spec rules 4.5.8 and 4.8.10.5), but the pages in
	 * the two-panel layout, whose closing line stands in for the shell's footer (P5.1's choices).
	 */
	let { data, children }: LayoutProps = $props();

	const TWO_PANEL_ROUTES: RouteId[] = ['/sign-in', '/(player)/name'];
	const inTwoPanel = $derived(
		page.error === null && page.route.id !== null && TWO_PANEL_ROUTES.includes(page.route.id)
	);

	/** The name menu's player: signed in, with a display name, as a nameless player appears nowhere. */
	const player: ShellPlayer | null = $derived(
		data.session?.signedIn && data.session.player.display_name !== null
			? { displayName: data.session.player.display_name, isAdmin: data.session.player.is_admin }
			: null
	);

	let notice: NoticeContent | null = $state(null);
	afterNavigate(() => {
		notice = null;
	});

	/** The menu's "Sign out" ends the session and returns to sign-in (spec rule 4.5.4). */
	async function signOutAndLeave() {
		notice = null;
		try {
			await signOut();
			await goto(resolve('/sign-in'));
		} catch {
			notice = { tone: 'error', text: SERVER_FAILED };
		}
	}
</script>

<svelte:head>
	<link rel="icon" href={favicon} />
</svelte:head>

{#if inTwoPanel}
	{@render children()}
{:else}
	<Shell season={data.season} {player} currentPath={data.path} {notice} onsignout={signOutAndLeave}>
		{@render children()}
	</Shell>
{/if}
