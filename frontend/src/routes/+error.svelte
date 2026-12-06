<script lang="ts">
	import { page } from '$app/state';
	import ErrorScreen from './ErrorScreen.svelte';
</script>

<svelte:head>
	<title>{page.status === 404 ? 'Page not found' : 'Something went wrong'} · The Gold Ballot</title>
</svelte:head>

<ErrorScreen status={page.status} />
