import { readSignInQuery } from '#lib/session/sign-in.ts';
import type { PageLoad } from './$types';

/**
 * The query's message. The dark panel's season comes from the root layout, which leaves it out when it cannot be
 * read: the page must still render, with its message, while the server fails (spec rule 4.8.1.1).
 */
export const load: PageLoad = ({ url }) => readSignInQuery(url.searchParams);
