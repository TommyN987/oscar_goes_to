import { redirect } from '@sveltejs/kit';
import { readSession } from '#lib/api/session.ts';
import { signInPageFor } from '#lib/session/sign-in.ts';
import type { LayoutLoad } from './$types';

/**
 * Every page in this group needs a signed-in player: a signed-out visit ends on the sign-in page, which keeps
 * the page to return to (spec rule 4.5.1). Pages a signed-out visitor may read, such as sign-in, sit outside it.
 * The load reads the path, so it runs again when the path changes; while signed out it also reads the query.
 * Any failure but a missing session throws, and the root layout's error page shows it.
 */
export const load: LayoutLoad = async ({ fetch, url }) => {
	const session = await readSession(fetch);
	if (!session.signedIn) {
		redirect(307, signInPageFor(url, session.ended));
	}
	return { player: session.player };
};
