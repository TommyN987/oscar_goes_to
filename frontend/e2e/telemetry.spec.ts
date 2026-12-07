import { expect, request, test } from '@playwright/test';
import {
	openDataSource,
	readRunLogs,
	readTrace,
	runWindowInSeconds,
	searchRun,
	type Span
} from './grafana.ts';
import { newAccount, sameOrigin } from './support.ts';

// The telemetry of the run, read back from the local Grafana once every browser project has finished.

/** More traces than any run makes but of its own files; a search that fills it might have left some out. */
const RUN_LIMIT = 20_000;
/**
 * A request for one of the SPA's own files: the app traces it with the route `unmatched`, as one server span with
 * no handler below it. A run makes tens of thousands, all of one shape, so the scan reads a sample of them, from
 * each quarter of the run, and every other trace in full (Tommy's ruling of 2026-12-07, review of P6.3).
 */
const FILE_REQUEST = 'span.http.route = "unmatched"';
/** A span no file request has: an API request's, or one below any request, or one of a trace no request started. */
const NOT_A_FILE_REQUEST = '(span.http.route != "unmatched" || span:kind != server)';
/** File requests read, a quarter from each quarter of the run. */
const FILE_SAMPLE = 1_000;
const FILE_SLICES = 4;
/** Loki's most lines per query; a run logs a few dozen. */
const LOG_LIMIT = 5_000;
/** Traces read at once. */
const READ_BATCH = 32;
/** Searches for traces that arrived during the previous reads, before the scan gives up on the run settling. */
const SEARCH_ROUNDS = 5;

test('rule 2.7.2: a request’s trace, read back from Grafana, nests an HTTP, a use-case and a SQL span', async () => {
	const tempo = await openDataSource('tempo');
	let traces: string[] = [];
	await expect
		// The journeys ask who is signed in. A signed-out request looks no session up, and other routes
		// look one up too: the trace must hold both spans.
		.poll(
			async () =>
				(traces = await searchRun(
					tempo,
					['name = "GET /api/session"', 'name = "postgres.session.use"'],
					1
				)),
			{ timeout: 20_000 }
		)
		.not.toHaveLength(0);
	const { spans } = await readTrace(tempo, traces[0]);

	const http = only(spans, 'GET /api/session');
	const useCase = only(spans, 'authenticate');
	const sql = only(spans, 'postgres.session.use');
	expect(http.parentSpanId ?? '', 'the HTTP span is the root of the trace').toBe('');
	expect(http.kind).toBe('SPAN_KIND_SERVER');
	expect(useCase.parentSpanId).toBe(http.spanId);
	expect(sql.parentSpanId).toBe(useCase.spanId);
	expect(sql.kind).toBe('SPAN_KIND_CLIENT');
	expect(sql.attributes).toContainEqual({
		key: 'db.system.name',
		value: { stringValue: 'postgresql' }
	});
	await tempo.dispose();
});

/**
 * Every span and log line of the run, searched for what telemetry must never carry.
 * The patterns cover every account and session of the run; the planted requests add an authorization code
 * and a sign-in state, which the test image answers with 503 before reading: they reach the request's span only.
 */
test('rules 2.7.6 and 6.5.6: no span or log line of the run holds an email, a name, a cookie, a token or an authorization code', async () => {
	test.setTimeout(60_000);
	const { code, state } = await sendPlantedRequests();
	const forbidden: [string, RegExp][] = [
		['an email', /[\w.+-]+(@|%40)[\w-]+(\.[\w-]+)+/],
		['the name of a test account', /Player( |\+|%20)[0-9a-z]{8,}/],
		['a cookie name', /__Host-/],
		['a session token', /(?<![0-9a-f])[0-9a-f]{64}(?![0-9a-f])/],
		['an authorization code', literal(code)],
		['a sign-in state', literal(state)]
	];
	const leaks: string[] = [];

	const tempo = await openDataSource('tempo');
	// The planted requests came last, so once their trace can be found, the run has reached Tempo.
	await expect
		.poll(() => searchRun(tempo, ['span.http.route = "/api/session/sign-in/callback"'], 1), {
			timeout: 30_000
		})
		.not.toHaveLength(0);
	// A trace still on its way during one search shows up in the next: the scan ends when a search finds nothing new.
	const read = new Set<string>();
	for (let round = 1; ; round += 1) {
		const ids = await searchRun(tempo, [NOT_A_FILE_REQUEST], RUN_LIMIT);
		expect(ids.length, 'the search returned every trace of the run').toBeLessThan(RUN_LIMIT);
		const unread = ids.filter((id) => !read.has(id));
		if (unread.length === 0) {
			break;
		}
		expect(round, 'the run’s traces stopped arriving').toBeLessThanOrEqual(SEARCH_ROUNDS);
		test.setTimeout(test.info().timeout + unread.length * 30);
		for (let start = 0; start < unread.length; start += READ_BATCH) {
			const traces = await Promise.all(
				unread.slice(start, start + READ_BATCH).map((id) => readTrace(tempo, id))
			);
			for (const trace of traces) {
				read.add(trace.id);
				leaks.push(...leaksIn(`trace ${trace.id}`, trace.text, forbidden));
			}
		}
	}
	const fileRequests = await sampleFileRequests(tempo);
	test.setTimeout(test.info().timeout + fileRequests.length * 30);
	for (let start = 0; start < fileRequests.length; start += READ_BATCH) {
		const traces = await Promise.all(
			fileRequests.slice(start, start + READ_BATCH).map((id) => readTrace(tempo, id))
		);
		for (const trace of traces) {
			read.add(trace.id);
			leaks.push(...leaksIn(`trace ${trace.id}`, trace.text, forbidden));
		}
	}
	await tempo.dispose();

	const loki = await openDataSource('loki');
	const logs = await readRunLogs(loki, LOG_LIMIT);
	await loki.dispose();
	expect(logs.lines, 'the read returned every log line of the run').toBeLessThan(LOG_LIMIT);
	leaks.push(...leaksIn('the run’s logs', logs.text, forbidden));

	test.info().annotations.push({
		type: 'scanned',
		description: `${read.size} traces, ${fileRequests.length} of them file requests, and ${logs.lines} log lines`
	});
	expect(leaks).toEqual([]);
});

/** The IDs of a sample of the run's file requests, an equal share from each slice of its time. */
async function sampleFileRequests(tempo: Parameters<typeof searchRun>[0]): Promise<string[]> {
	const { start, end } = runWindowInSeconds();
	const slice = Math.ceil((end - start) / FILE_SLICES);
	const samples = await Promise.all(
		Array.from({ length: FILE_SLICES }, (_, index) =>
			searchRun(tempo, [FILE_REQUEST], FILE_SAMPLE / FILE_SLICES, {
				start: start + index * slice,
				end: Math.min(end, start + (index + 1) * slice)
			})
		)
	);
	return [...new Set(samples.flat())];
}

/**
 * Signs a new account in and asks who is signed in, then brings Google's answer back, as the browser would,
 * with an authorization code and a state only this test knows.
 */
async function sendPlantedRequests(): Promise<{ code: string; state: string }> {
	const account = newAccount();
	const code = `e2e-code-${account.subject}`;
	const state = `e2e-state-${account.subject}`;
	const app = await request.newContext({
		baseURL: test.info().project.use.baseURL,
		ignoreHTTPSErrors: true
	});
	const signedIn = await app.post('/api/fake-identity/sign-in', {
		headers: sameOrigin(),
		data: { subject: account.subject, email: account.email, name: account.googleName },
		maxRedirects: 0
	});
	expect(signedIn.status()).toBe(204);
	const session = (await app.storageState()).cookies.find(
		(cookie) => cookie.name === '__Host-session'
	);
	expect(session?.value, 'a session token as the scan knows it').toMatch(/^[0-9a-f]{64}$/);
	expect((await app.get('/api/session')).status()).toBe(200);
	await app.get('/api/session/sign-in/callback', { params: { code, state }, maxRedirects: 0 });
	await app.dispose();
	return { code, state };
}

function only(spans: Span[], name: string): Span {
	const named = spans.filter((span) => span.name === name);
	expect(named, `one span named ${name}`).toHaveLength(1);
	return named[0];
}

function literal(text: string): RegExp {
	return new RegExp(text.replaceAll(/[.*+?^${}()|[\]\\]/g, '\\$&'));
}

function leaksIn(where: string, text: string, forbidden: [string, RegExp][]): string[] {
	return forbidden.flatMap(([what, pattern]) => {
		const found = pattern.exec(text);
		return found === null ? [] : [`${what} in ${where}: ${found[0]}`];
	});
}
