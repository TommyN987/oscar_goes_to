import { expect, it } from 'vitest';
import { ceremonyDay, ceremonyStart, lockDay, lockTime } from './instant.ts';

const lockOfThe99th = '2027-03-14T23:00:00Z';

/** Rule 6.1.2: the viewer's zone, named, and the weekday on the lock line. The browser half is `e2e/upcoming.spec.ts`. */
it.each([
	['Europe/Budapest', 'Monday, March 15, 2027 at 12:00 AM Central European Standard Time'],
	['America/Los_Angeles', 'Sunday, March 14, 2027 at 4:00 PM Pacific Daylight Time'],
	['America/New_York', 'Sunday, March 14, 2027 at 7:00 PM Eastern Daylight Time'],
	['Europe/London', 'Sunday, March 14, 2027 at 11:00 PM Greenwich Mean Time'],
	['Asia/Tokyo', 'Monday, March 15, 2027 at 8:00 AM Japan Standard Time']
])('rule 6.1.2: the lock in %s reads "%s"', (timeZone, line) => {
	expect(lockTime(lockOfThe99th, timeZone)).toBe(line);
});

it('keeps the minutes of a lock off the hour', () => {
	expect(lockTime('2027-03-14T23:30:00Z', 'Europe/London')).toBe(
		'Sunday, March 14, 2027 at 11:30 PM Greenwich Mean Time'
	);
});

it.each([
	['Europe/Budapest', 'Mar 15'],
	['America/Los_Angeles', 'Mar 14']
])('the lock’s day in %s is "%s"', (timeZone, day) => {
	expect(lockDay(lockOfThe99th, timeZone)).toBe(day);
});

/** Open question O2, decided on 2026-12-05: the date the Academy announces, in Eastern time, wherever the viewer is. */
it.each([
	['2027-03-14T23:00:00Z', 'Sunday, March 14, 2027 / 7 PM ET'],
	['2026-03-15T23:00:00Z', 'Sunday, March 15, 2026 / 7 PM ET'],
	['2027-03-14T23:30:00Z', 'Sunday, March 14, 2027 / 7:30 PM ET'],
	// Eastern Standard Time, and a day before the date in UTC.
	['2027-01-10T00:00:00Z', 'Saturday, January 9, 2027 / 7 PM ET'],
	['2027-03-14T16:00:00Z', 'Sunday, March 14, 2027 / 12 PM ET']
])('a lock at %s reads "%s"', (lockAt, start) => {
	expect(ceremonyStart(lockAt)).toBe(start);
});

it('the ceremony’s day is its date in Eastern time wherever the viewer is, as the Academy gives it (O2)', () => {
	expect(ceremonyDay('2027-03-14T23:00:00Z')).toBe('March 14, 2027');
	expect(ceremonyDay('2027-03-15T03:30:00Z')).toBe('March 14, 2027');
});
