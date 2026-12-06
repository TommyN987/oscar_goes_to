import { expect, it } from 'vitest';
import { calendarDay, calendarDayShort } from './calendar-date.ts';

/**
 * Rule 6.1.2 as amended: a date without a time of day names no zone and is the same day everywhere.
 * The browser half, two time zones showing one day, is `e2e/upcoming.spec.ts`.
 */
it.each([
	['2027-01-21', 'Thursday, January 21, 2027', 'Jan 21'],
	['2026-12-31', 'Thursday, December 31, 2026', 'Dec 31'],
	['2028-02-29', 'Tuesday, February 29, 2028', 'Feb 29']
])('%s reads "%s", and "%s" in short', (on, day, short) => {
	expect(calendarDay(on)).toBe(day);
	expect(calendarDayShort(on)).toBe(short);
});
