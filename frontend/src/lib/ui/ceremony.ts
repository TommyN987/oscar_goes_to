import type { Season } from '#lib/api/season.ts';

/** What the two-panel layout shows of the current season (spec rule 4.8.1.1). */
export type Ceremony = Pick<Season, 'ceremony' | 'lock_at'>;

const ORDINAL_SUFFIXES = { one: 'st', two: 'nd', few: 'rd', other: 'th' } as const;
const ordinalRule = new Intl.PluralRules('en-US', { type: 'ordinal' });

/** "99th Academy Awards" for the 99th ceremony: the navigation's label (spec rule 4.7.4). */
export function ceremonyName(ceremony: number): string {
	const suffix = ORDINAL_SUFFIXES[ordinalRule.select(ceremony) as keyof typeof ORDINAL_SUFFIXES];
	return `${ceremony}${suffix} Academy Awards`;
}

/** "The 99th Academy Awards" for the 99th ceremony. */
export function ceremonyTitle(ceremony: number): string {
	return `The ${ceremonyName(ceremony)}`;
}
