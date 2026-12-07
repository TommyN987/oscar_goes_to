/**
 * Instants as a viewer reads them (spec rule 6.1.2): in the viewer's own time zone, named in full, so a lock reads
 * the same way from Budapest as from Los Angeles (P5.2's choices). The API sends instants in UTC; `timeZone` is the
 * viewer's unless a test names one. The one exception is `ceremonyStart`, in Eastern time (open question O2).
 */

/** The parts US English writes `moment` with, in `timeZone`, or the viewer's zone when none is given. */
export function dateParts(
	moment: Date,
	options: Intl.DateTimeFormatOptions,
	timeZone?: string
): Record<string, string> {
	const format = new Intl.DateTimeFormat('en-US', { ...options, timeZone });
	return Object.fromEntries(format.formatToParts(moment).map((part) => [part.type, part.value]));
}

function partsOf(
	instant: string,
	options: Intl.DateTimeFormatOptions,
	timeZone?: string
): Record<string, string> {
	return dateParts(new Date(instant), options, timeZone);
}

/** "Monday, March 15, 2027 at 12:00 AM Central European Standard Time": the lock line, with its weekday. */
export function lockTime(lockAt: string, timeZone?: string): string {
	const parts = partsOf(
		lockAt,
		{
			weekday: 'long',
			month: 'long',
			day: 'numeric',
			year: 'numeric',
			hour: 'numeric',
			minute: '2-digit',
			hour12: true,
			timeZoneName: 'long'
		},
		timeZone
	);
	return `${parts.weekday}, ${parts.month} ${parts.day}, ${parts.year} at ${parts.hour}:${parts.minute} ${parts.dayPeriod} ${parts.timeZoneName}`;
}

/** "Mar 15": the lock's day where the viewer is, for the Dark banner's figure. */
export function lockDay(lockAt: string, timeZone?: string): string {
	const parts = partsOf(lockAt, { month: 'short', day: 'numeric' }, timeZone);
	return `${parts.month} ${parts.day}`;
}

/**
 * "March 14, 2027": the ceremony's day as the Academy gives it, in Eastern time wherever the viewer is (O2),
 * for a page's eyebrow; its time of day is given in the viewer's zone where it matters, as the lock.
 */
export function ceremonyDay(lockAt: string): string {
	const parts = partsOf(
		lockAt,
		{ month: 'long', day: 'numeric', year: 'numeric' },
		'America/New_York'
	);
	return `${parts.month} ${parts.day}, ${parts.year}`;
}

/**
 * The ceremony's start as the Academy announces it, in Eastern time wherever the viewer is (open question O2,
 * decided on 2026-12-05): "Sunday, March 14, 2027 / 7 PM ET". The lock instant is the ceremony's start.
 */
export function ceremonyStart(lockAt: string): string {
	const parts = partsOf(
		lockAt,
		{
			weekday: 'long',
			month: 'long',
			day: 'numeric',
			year: 'numeric',
			hour: 'numeric',
			minute: '2-digit',
			hour12: true
		},
		'America/New_York'
	);
	const time = parts.minute === '00' ? parts.hour : `${parts.hour}:${parts.minute}`;
	return `${parts.weekday}, ${parts.month} ${parts.day}, ${parts.year} / ${time} ${parts.dayPeriod} ET`;
}
