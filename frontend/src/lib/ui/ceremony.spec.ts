import { expect, it } from 'vitest';
import { ceremonyName, ceremonyStart, ceremonyTitle } from './ceremony.ts';

it.each([
	[98, 'The 98th Academy Awards'],
	[99, 'The 99th Academy Awards'],
	[101, 'The 101st Academy Awards'],
	[102, 'The 102nd Academy Awards'],
	[103, 'The 103rd Academy Awards'],
	[111, 'The 111th Academy Awards'],
	[112, 'The 112th Academy Awards'],
	[113, 'The 113th Academy Awards']
])('ceremony %i is "%s"', (ceremony, title) => {
	expect(ceremonyTitle(ceremony)).toBe(title);
});

/** Rule 4.7.4: the navigation's label, the title without its article. */
it.each([
	[98, '98th Academy Awards'],
	[99, '99th Academy Awards'],
	[101, '101st Academy Awards']
])('ceremony %i is named "%s"', (ceremony, name) => {
	expect(ceremonyName(ceremony)).toBe(name);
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
