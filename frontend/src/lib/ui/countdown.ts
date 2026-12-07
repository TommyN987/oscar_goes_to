const MINUTE = 60_000;
const HOUR = 60 * MINUTE;
const DAY = 24 * HOUR;

/**
 * The time left until the lock as the lock notice counts it, "02d 04h 18m": whole minutes, zero from the lock on
 * (spec rule 4.2.8). `serverNow` is the server's clock in milliseconds since the epoch, never the viewer's,
 * which may be wrong; the season's `server_time` gives it.
 */
export function countdownToLock(lockAt: string, serverNow: number): string {
	const left = Math.max(0, Date.parse(lockAt) - serverNow);
	const days = Math.floor(left / DAY);
	const hours = Math.floor((left % DAY) / HOUR);
	const minutes = Math.floor((left % HOUR) / MINUTE);
	return `${twoDigits(days)}d ${twoDigits(hours)}h ${twoDigits(minutes)}m`;
}

function twoDigits(count: number): string {
	return String(count).padStart(2, '0');
}
