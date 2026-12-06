/**
 * Dates without a time of day, such as the day the nominations are announced (spec rule 4.1.11): a day as announced,
 * in no time zone, so it reads the same everywhere and names no zone (spec rule 6.1.2 as amended on 2026-12-06).
 * The API sends one as an ISO 8601 date, such as "2027-01-21".
 */

import { dateParts } from './instant.ts';

function partsOf(on: string, options: Intl.DateTimeFormatOptions): Record<string, string> {
	// The day's midnight in UTC, formatted in UTC, is that day whatever the viewer's zone.
	return dateParts(new Date(`${on}T00:00:00Z`), options, 'UTC');
}

/** "Thursday, January 21, 2027". */
export function calendarDay(on: string): string {
	const parts = partsOf(on, { weekday: 'long', month: 'long', day: 'numeric', year: 'numeric' });
	return `${parts.weekday}, ${parts.month} ${parts.day}, ${parts.year}`;
}

/** "Jan 21": the day in short, for the Dark banner's figure. */
export function calendarDayShort(on: string): string {
	const parts = partsOf(on, { month: 'short', day: 'numeric' });
	return `${parts.month} ${parts.day}`;
}
