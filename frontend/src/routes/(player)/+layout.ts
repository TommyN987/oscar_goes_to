import { redirect } from '@sveltejs/kit';
import { readSession } from '#lib/api/session.ts';
import { SESSION_DEPENDENCY } from '#lib/session/name-step.ts';
import { signInPageFor } from '#lib/session/sign-in.ts';
import type { LayoutLoad } from './$types';

/**
 * Every page in this group needs a signed-in player: a signed-out visit ends on the sign-in page, which keeps
 * the page to return to (spec rule 4.5.1). Pages a signed-out visitor may read, such as sign-in, sit outside it.
 * While signed out it reads the URL to keep the page to return to. While signed in it reads nothing that changes,
 * so it runs again only when a page invalidates `SESSION_DEPENDENCY`, such as after a new display name.
 * Any failure but a missing session throws, and the root layout's error page shows it.
 */
export const load: LayoutLoad = async ({ depends, fetch, url }) => {
	depends(SESSION_DEPENDENCY);
	const session = await readSession(fetch);
	if (!session.signedIn) {
		redirect(307, signInPageFor(url, session.ended));
	}
	return { player: session.player };
};
