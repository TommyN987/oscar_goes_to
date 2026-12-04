<script lang="ts">
	import { resolve } from '$app/paths';

	/**
	 * The privacy note (spec rule 4.8.11.1): what is stored, as rule 3.5.1 limits it; who can see it, as rule 1.2.6
	 * limits it; and how to delete it, as rule 4.8.9.4 does it. A signed-out visitor can read it.
	 */
	const id = $props.id();
</script>

<main class="mx-auto flex w-full max-w-3xl flex-col gap-10 px-6 py-12">
	<div class="flex flex-col gap-2">
		<p class="text-xs font-medium tracking-[0.1em] text-muted uppercase">Privacy note</p>
		<h1 class="font-display text-5xl">What we keep, and who sees it.</h1>
		<p class="text-lg text-muted">
			The short version: as little as possible, and only what the game needs.
		</p>
	</div>

	<section class="flex flex-col gap-3" aria-labelledby="{id}-stored">
		<h2 id="{id}-stored" class="font-display text-2xl">What is stored</h2>
		<p class="text-lg">
			For each player we store a Google account ID, the email address Google confirms, your display
			name, and timestamps such as when you joined. Until you choose a display name, we also keep
			the name your Google account gives, to suggest one. Your predictions and favorites are stored
			with your account.
		</p>
		<p class="text-lg">
			If the admin removes a player, we keep that account’s ID, email and removal time so it stays
			blocked.
		</p>
	</section>

	<section class="flex flex-col gap-3" aria-labelledby="{id}-seen">
		<h2 id="{id}-seen" class="font-display text-2xl">Who can see it</h2>
		<p class="text-lg">
			Only you can see your predictions and favorites, at every stage of the game. Other players see
			your display name and your score. Favorites appear only as anonymous counts. The admin can see
			your display name and email.
		</p>
	</section>

	<section class="flex flex-col gap-3" aria-labelledby="{id}-deleted">
		<h2 id="{id}-deleted" class="font-display text-2xl">How to delete it</h2>
		<p class="text-lg">
			Open <a class="link" href={resolve('/(player)/(named)/settings')}>Settings</a> and choose “Delete
			my account”. Your account, predictions and favorites are erased, and it cannot be undone.
		</p>
	</section>
</main>
