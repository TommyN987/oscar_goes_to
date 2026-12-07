import { expect, it } from 'vitest';
import { countdownToLock } from './countdown.ts';

const lockAt = '2027-03-14T23:00:00Z';
const lock = Date.parse(lockAt);
const MINUTE = 60_000;
const HOUR = 60 * MINUTE;
const DAY = 24 * HOUR;

it('rule 4.2.8: with server time 2 d 4 h 18 min before lock it reads "02d 04h 18m"', () => {
	expect(countdownToLock(lockAt, lock - (2 * DAY + 4 * HOUR + 18 * MINUTE))).toBe('02d 04h 18m');
});

it('counts whole minutes left, dropping the seconds', () => {
	expect(countdownToLock(lockAt, lock - (18 * MINUTE + 59_999))).toBe('00d 00h 18m');
});

it('widens the days past 99', () => {
	expect(countdownToLock(lockAt, lock - 120 * DAY)).toBe('120d 00h 00m');
});

it('reads zero from the lock on', () => {
	expect(countdownToLock(lockAt, lock)).toBe('00d 00h 00m');
	expect(countdownToLock(lockAt, lock + DAY)).toBe('00d 00h 00m');
});
