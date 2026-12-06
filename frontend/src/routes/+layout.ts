import { readCurrentSeasonSettled } from '#lib/api/season.ts';
import { readSession } from '#lib/api/session.ts';
import { SESSION_DEPENDENCY } from '#lib/session/name-step.ts';
import type { LayoutLoad } from './$types';

// A single-page app: nothing renders on a server, and the Rust binary serves one shell for every route.
export const ssr = false;

/**
 * Who the visit acts for, the current season, and the path, which every page and the shell share.
 * It never throws: a failure here would show SvelteKit's bare fallback page, not the error page inside the shell
 * (spec rule 4.8.10.5). A session that cannot be read is `null`, which the signed-in layout turns into that error
 * page; a season that cannot be read is `null`, as when none is stored, with `seasonFailed` set, so a page that
 * needs the season shows the error page and one that only decorates with it renders without it.
 * It returns the path, which the shell marks its links by, and reading it is what makes the load run again at each
 * navigation: the shell and the guards then see the session and the phase as they stand, after a sign-out or once
 * the lock has passed. The cost is two requests per navigation, the season with all its nominees among them, and a
 * session that fails to read on any navigation shows the error page. A change to the player reruns it too, through
 * `SESSION_DEPENDENCY`.
 */
export const load: LayoutLoad = async ({ depends, fetch, url }) => {
	depends(SESSION_DEPENDENCY);
	const [session, { season, seasonFailed }] = await Promise.all([
		readSession(fetch).catch(() => null),
		readCurrentSeasonSettled(fetch)
	]);
	return { session, season, seasonFailed, path: url.pathname };
};
