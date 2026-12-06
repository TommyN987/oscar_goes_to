import type { Season } from '#lib/api/season.ts';

/** A game page the navigation links: its label and its route; home's is `/(player)/(named)`, at `/`. */
export type GameLink = { label: string; route: '/(player)/(named)' };

const YOUR_BALLOT: GameLink = { label: 'Your ballot', route: '/(player)/(named)' };

/**
 * The game pages the navigation links in `phase` (spec rule 4.5.3): none while the nominees aren't in
 * (spec rule 4.8.3.4), and "Your ballot" from Open on. Only pages that exist are linked (P5.1's choices):
 * "Make your picks" joins while Open at P6.3, and "Leaderboard" and "Statistics" from the lock at P9.1 and P9.2.
 */
export function gameLinks(phase: Season['phase']): GameLink[] {
	return phase === 'upcoming' ? [] : [YOUR_BALLOT];
}
