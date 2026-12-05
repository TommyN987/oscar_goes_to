import { SERVER_FAILED } from '#lib/api/failure.ts';
import type { NoticeContent } from '#lib/ui/Notice.svelte';

/** The page a signed-out visit ends on (spec rule 4.5.1). */
export const SIGN_IN_PAGE = '/sign-in';

/** The sign-in page, with or without a query. */
export type SignInPage = typeof SIGN_IN_PAGE | `${typeof SIGN_IN_PAGE}?${string}`;

/** The server's start of sign-in with Google, which sends the browser to Google's consent page. */
const START_SIGN_IN = '/api/session/sign-in';

/**
 * What the sign-in page shows and where its sign-in ends, read from its query.
 * `blocked` replaces the button and its notice with the refusal of an account the admin removed (spec rule 3.1.5).
 */
export type SignInPageData = {
	notice: NoticeContent | null;
	returnTo: string | null;
	blocked: boolean;
};

/**
 * The messages for the `failure` the sign-in callback sends (spec rules 3.1.6 and 4.8.10.2).
 * `server_error` is the callback's own failure (finding 2.7 of the P3.4 review);
 * `too_many_requests` ends a sign-in past its client's limit, at its start or its callback (spec rule 6.5.3).
 */
const FAILURES: Record<string, NoticeContent> = {
	canceled: { tone: 'info', text: 'Sign-in was canceled. Try again when you’re ready.' },
	google_error: { tone: 'error', text: 'Google couldn’t sign you in. Try again in a moment.' },
	unverified_email: {
		tone: 'error',
		text: 'Your Google email isn’t verified. Verify it with Google, then try again.'
	},
	server_error: { tone: 'error', text: SERVER_FAILED },
	too_many_requests: {
		tone: 'error',
		text: 'Too many sign-ins from your network at once. Wait a minute, then try again.'
	}
};

/** The sign-in page a deletion ends on, which says the account is deleted (spec rule 4.8.9.4). */
export const SIGN_IN_AFTER_DELETION: SignInPage = `${SIGN_IN_PAGE}?account=deleted`;

const ACCOUNT_DELETED: NoticeContent = { tone: 'success', text: 'Your account is deleted.' };

/** Spec rule 4.8.10.4. */
const SESSION_ENDED: NoticeContent = {
	tone: 'info',
	text: 'You’ve been signed out. Sign in to pick up where you left off.'
};

/**
 * The sign-in page for a signed-out `visit`, keeping the visit's path and query to return to after sign-in.
 * Home is left out, as the server leaves it out: a sign-in without a return path ends there.
 */
export function signInPageFor(
	visit: Pick<URL, 'pathname' | 'search'>,
	sessionEnded: boolean
): SignInPage {
	const returnTo = visit.pathname + visit.search;
	const query = new URLSearchParams();
	if (returnTo !== '/') {
		query.set('return_to', returnTo);
	}
	if (sessionEnded) {
		query.set('session', 'ended');
	}
	return query.size === 0 ? SIGN_IN_PAGE : `${SIGN_IN_PAGE}?${query}`;
}

/** Reads the sign-in page's query. A `failure` the page does not know shows no message. */
export function readSignInQuery(query: URLSearchParams): SignInPageData {
	const failure = query.get('failure');
	if (failure === 'blocked') {
		// Another account's sign-in starts afresh: the removed player's page is not theirs to return to.
		return { notice: null, returnTo: null, blocked: true };
	}
	const notice =
		failure !== null && Object.hasOwn(FAILURES, failure)
			? FAILURES[failure]
			: query.get('session') === 'ended'
				? SESSION_ENDED
				: query.get('account') === 'deleted'
					? ACCOUNT_DELETED
					: null;
	return { notice, returnTo: query.get('return_to'), blocked: false };
}

/** Where the button sends the browser. The server keeps `returnTo` only if it is a path on this origin (spec rule 3.1.7). */
export function startSignInUrl(returnTo: string | null): string {
	return returnTo === null
		? START_SIGN_IN
		: `${START_SIGN_IN}?${new URLSearchParams({ return_to: returnTo })}`;
}

/** Where "Use a different Google account" sends the browser: Google's account chooser first (spec rule 4.8.10.3). */
export function startSignInChoosingAccount(): string {
	return `${START_SIGN_IN}?${new URLSearchParams({ choose_account: 'true' })}`;
}
