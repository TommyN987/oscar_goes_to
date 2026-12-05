<script lang="ts">
	import { startSignInChoosingAccount, startSignInUrl } from '#lib/session/sign-in.ts';
	import SignInScreen from './SignInScreen.svelte';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	/** The start of sign-in is the server's page, outside the app's router, so the browser loads it. */
	function continueWithGoogle() {
		window.location.assign(
			data.blocked ? startSignInChoosingAccount() : startSignInUrl(data.returnTo)
		);
	}
</script>

<svelte:head>
	<title>Sign in · The Gold Ballot</title>
</svelte:head>

<SignInScreen
	notice={data.notice}
	blocked={data.blocked}
	ceremony={data.season}
	oncontinue={continueWithGoogle}
/>
