import { expect, it } from 'vitest';
import { ceremonyName, ceremonyTitle } from './ceremony.ts';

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
