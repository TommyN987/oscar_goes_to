import type { Season } from '#lib/api/season.ts';

/** A game page the navigation links: its label and its route; home's is `/(player)/(named)`, at `/`. */
export type GameLink = { label: string; route: '/(player)/(named)' | '/(player)/(named)/picks' };

const MAKE_YOUR_PICKS: GameLink = { label: 'Make your picks', route: '/(player)/(named)/picks' };
const YOUR_BALLOT: GameLink = { label: 'Your ballot', route: '/(player)/(named)' };

/**
 * The game pages the navigation links in `phase` (spec rule 4.5.3): none while the nominees aren't in
 * (spec rule 4.8.3.4), "Make your picks" and "Your ballot" while Open, and "Your ballot" from the lock on.
 * Only pages that exist are linked (P5.1's choices): "Leaderboard" and "Statistics" join at P9.1 and P9.2.
 */
export function gameLinks(phase: Season['phase']): GameLink[] {
	switch (phase) {
		case 'upcoming':
			return [];
		case 'open':
			return [MAKE_YOUR_PICKS, YOUR_BALLOT];
		default:
			return [YOUR_BALLOT];
	}
}

/**
 * How the link to `href` is current at `path`, as `aria-current` says it: `page` on the page itself, `true` on a page
 * below it, as each category of the ballot is below "Make your picks", so only one link names the page; otherwise none.
 * Home, at `/`, has no page below it.
 */
export function currentMarker(href: string, path: string): 'page' | 'true' | undefined {
	if (path === href) {
		return 'page';
	}
	return path.startsWith(`${href}/`) ? 'true' : undefined;
}
