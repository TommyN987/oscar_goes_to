<script module lang="ts">
	import type { Season } from '#lib/api/season.ts';

	/** What the navigation shows of the current season: its label and the links of its phase. */
	export type ShellSeason = Pick<Season, 'ceremony' | 'phase'>;

	/** The signed-in player the name menu is for, once they have a display name. */
	export type ShellPlayer = { displayName: string; isAdmin: boolean };
</script>

<script lang="ts">
	import type { Snippet } from 'svelte';
	import { resolve } from '$app/paths';
	import Notice, { type NoticeContent } from '#lib/ui/Notice.svelte';
	import { ceremonyName } from '#lib/ui/ceremony.ts';
	import { currentMarker, gameLinks } from './navigation.ts';

	/**
	 * The app's shell around every page but the two-panel ones: the navigation, the page, and the footer
	 * (spec rules 4.5.3, 4.5.4 and 4.5.6).
	 * The navigation shows the wordmark, which leads home, and `season`'s label (spec rule 4.7.4). For `player`, it
	 * also shows the links of the season's phase and the name menu; a visitor signed out or still without a name
	 * sees neither, as such a player appears nowhere (spec rule 4.8.2.4). `currentPath` marks the link of the page
	 * shown. `notice` sits under the navigation; `onsignout` reports a press of the menu's "Sign out".
	 */
	let {
		season,
		player,
		currentPath,
		notice,
		onsignout,
		children
	}: {
		season: ShellSeason | null;
		player: ShellPlayer | null;
		currentPath: string;
		notice: NoticeContent | null;
		onsignout: () => void;
		children: Snippet;
	} = $props();

	const links = $derived(player && season ? gameLinks(season.phase) : []);

	/**
	 * The path the name menu was opened on, or `null` while it is closed: a menu opened on one page is closed on the
	 * next, as the shell stays while the page changes.
	 */
	let openOn: string | null = $state(null);
	const menuOpen = $derived(openOn === currentPath);
	let menu: HTMLDetailsElement | undefined = $state();
	let name: HTMLElement | undefined = $state();

	/** Closes the menu and gives the focus back to the name, so a keyboard user is not left on a hidden item. */
	function closeMenu() {
		openOn = null;
		name?.focus();
	}
</script>

<!-- A `<details>` closes on neither by itself. -->
<svelte:document
	onclick={(event) => {
		if (menuOpen && !menu?.contains(event.target as Node)) {
			openOn = null;
		}
	}}
	onkeydown={(event) => {
		if (event.key === 'Escape' && menuOpen) {
			closeMenu();
		}
	}}
/>

<div class="flex min-h-screen flex-col">
	<header
		class="flex flex-wrap items-center bg-neutral px-6 text-neutral-content lg:h-20 lg:flex-nowrap lg:px-12"
	>
		<a
			class="flex h-14 items-center font-display text-2xl text-primary"
			href={resolve('/(player)/(named)')}
		>
			The Gold Ballot
		</a>
		{#if season}
			<p
				class="ml-12 hidden text-xs font-medium tracking-[0.1em] text-neutral-muted uppercase lg:block"
			>
				{ceremonyName(season.ceremony)}
			</p>
		{/if}
		{#if links.length > 0}
			<nav
				aria-label="Game"
				class="order-3 flex w-full gap-6 self-stretch lg:order-none lg:ml-auto lg:w-auto lg:gap-10"
			>
				{#each links as link (link.route)}
					{@const href = resolve(link.route)}
					{@const current = currentMarker(href, currentPath)}
					<a
						class={[
							'flex items-center border-y-2 border-transparent py-3 font-medium',
							current && 'border-b-primary text-primary'
						]}
						{href}
						aria-current={current}
					>
						{link.label}
					</a>
				{/each}
			</nav>
		{/if}
		{#if player}
			<details
				bind:this={menu}
				class={['dropdown dropdown-end ml-auto min-w-0', links.length > 0 && 'lg:ml-16']}
				open={menuOpen}
				ontoggle={(event) => (openOn = event.currentTarget.open ? currentPath : null)}
			>
				<summary
					bind:this={name}
					class="flex h-14 min-w-0 cursor-pointer list-none items-center gap-2 font-medium"
				>
					<span class="truncate">{player.displayName}</span><span class="sr-only"
						>, account menu</span
					>
					<svg
						class="size-4 shrink-0"
						viewBox="0 0 24 24"
						fill="none"
						stroke="currentColor"
						stroke-width="1.5"
						stroke-linecap="round"
						aria-hidden="true"
					>
						<path d="m6 9 6 6 6-6" />
					</svg>
				</summary>
				<ul
					class="dropdown-content z-10 w-56 border border-base-content bg-base-100 py-2 text-base-content"
				>
					<li>
						<a
							class="block px-4 py-3 font-medium"
							href={resolve('/(player)/(named)/settings')}
							onclick={closeMenu}>Settings</a
						>
					</li>
					{#if player.isAdmin}
						<li class="border-t border-line">
							<a
								class="block px-4 py-3 font-medium"
								href={resolve('/(player)/(named)/admin/players')}
								onclick={closeMenu}>Admin</a
							>
						</li>
					{/if}
					<li class="border-t border-line">
						<button
							type="button"
							class="block w-full cursor-pointer px-4 py-3 text-left font-medium"
							onclick={() => {
								closeMenu();
								onsignout();
							}}>Sign out</button
						>
					</li>
				</ul>
			</details>
		{/if}
	</header>

	{#if notice}
		<div class="mx-auto w-full max-w-5xl px-6 pt-6">
			<Notice {notice} />
		</div>
	{/if}

	<div class="flex flex-1 flex-col">
		{@render children()}
	</div>

	<footer
		class="mx-6 flex flex-col gap-3 border-t border-line pt-6 pb-8 text-sm text-muted lg:mx-12 lg:flex-row lg:items-center lg:justify-between"
	>
		<span class="text-xs font-medium tracking-[0.1em] uppercase">The Gold Ballot</span>
		<span>An independent celebration of cinema. Not affiliated with the Academy.</span>
		<a class="link" href={resolve('/privacy')}>Privacy note</a>
	</footer>
</div>
