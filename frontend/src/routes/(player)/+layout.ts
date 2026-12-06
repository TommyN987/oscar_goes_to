import { error, redirect } from '@sveltejs/kit';
import { signInPageFor } from '#lib/session/sign-in.ts';
import type { LayoutLoad } from './$types';

/**
 * Every page in this group needs a signed-in player: a signed-out visit ends on the sign-in page, which keeps
 * the page to return to (spec rule 4.5.1). Pages a signed-out visitor may read, such as sign-in, sit outside it.
 * Precondition: the root layout has read the session, or `null` when it could not; that failure shows the error
 * page inside the shell (spec rule 4.8.10.5).
 */
export const load: LayoutLoad = async ({ parent, url }) => {
	const { session } = await parent();
	if (session === null) {
		error(500, 'The session could not be read.');
	}
	if (!session.signedIn) {
		redirect(307, signInPageFor(url, session.ended));
	}
	return { player: session.player };
};
