import type { Season } from '#lib/api/season.ts';

/** What the two-panel layout shows of the current season (spec rule 4.8.1.1). */
export type Ceremony = Pick<Season, 'ceremony' | 'lock_at'>;

const ORDINAL_SUFFIXES = { one: 'st', two: 'nd', few: 'rd', other: 'th' } as const;
const ordinalRule = new Intl.PluralRules('en-US', { type: 'ordinal' });

/** "The 99th Academy Awards" for the 99th ceremony. */
export function ceremonyTitle(ceremony: number): string {
	const suffix = ORDINAL_SUFFIXES[ordinalRule.select(ceremony) as keyof typeof ORDINAL_SUFFIXES];
	return `The ${ceremony}${suffix} Academy Awards`;
}

const easternTime = new Intl.DateTimeFormat('en-US', {
	timeZone: 'America/New_York',
	weekday: 'long',
	month: 'long',
	day: 'numeric',
	year: 'numeric',
	hour: 'numeric',
	minute: '2-digit',
	hour12: true
});

/**
 * The ceremony's start as the Academy announces it, in Eastern time wherever the viewer is (open question O2,
 * decided on 2026-12-05): "Sunday, March 14, 2027 / 7 PM ET". The lock instant is the ceremony's start.
 */
export function ceremonyStart(lockAt: string): string {
	const parts = Object.fromEntries(
		easternTime.formatToParts(new Date(lockAt)).map((part) => [part.type, part.value])
	);
	const time = parts.minute === '00' ? parts.hour : `${parts.hour}:${parts.minute}`;
	return `${parts.weekday}, ${parts.month} ${parts.day}, ${parts.year} / ${time} ${parts.dayPeriod} ET`;
}
