import { expect, request, type APIRequestContext } from '@playwright/test';

/**
 * The telemetry of this run, read back from the local Grafana: traces from Tempo, logs from Loki.
 * Spec rule 2.7.2 reads a trace "in Grafana", so every read goes through Grafana's proxy to the data source.
 * The app tags all it exports with the run, in the resource attribute `e2e.run`, set by `scripts/e2e.sh`.
 */
const grafanaUrl = process.env.GRAFANA_URL;
const run = process.env.E2E_RUN;

/** One span as Tempo returns it, in OTLP JSON. */
export type Span = {
	spanId: string;
	parentSpanId?: string;
	name: string;
	kind: string;
	attributes?: { key: string; value: { stringValue?: string } }[];
};

/** A trace as exported: its text, which the scan of rules 2.7.6 and 6.5.6 searches, and its spans. */
export type Trace = { id: string; text: string; spans: Span[] };

/** The run's log lines as Loki returns them: their text, for the same scan, and how many there are. */
export type Logs = { text: string; lines: number };

type ResourceSpans = { scopeSpans: { spans: Span[] }[] };

/** The run's name is its start, in seconds since the epoch. */
function runStart(): number {
	if (!grafanaUrl || !/^\d+$/.test(run ?? '')) {
		throw new Error(
			'GRAFANA_URL and E2E_RUN name the Grafana and the run; run the suite with `just e2e`.'
		);
	}
	return Number(run);
}

/** A span of time to search, in seconds since the epoch. */
export type Window = { start: number; end: number };

/** From a minute before the run, for clock skew, to a minute from now. */
export function runWindowInSeconds(): Window {
	return { start: runStart() - 60, end: Math.ceil(Date.now() / 1000) + 60 };
}

/** A client of one data source of the Grafana, by its uid: `tempo` or `loki`. */
export async function openDataSource(uid: 'tempo' | 'loki'): Promise<APIRequestContext> {
	runStart();
	return request.newContext({ baseURL: `${grafanaUrl}/api/datasources/proxy/uid/${uid}/` });
}

/**
 * The IDs of this run's traces that hold, for each of `spans`, a span matching that TraceQL condition,
 * such as `name = "GET /api/session"`; with none, all its traces. The spans need not nest.
 * It searches the whole run, or `window` within it. Tempo leaves out the last few seconds, so a caller polls
 * for what it just caused.
 */
export async function searchRun(
	tempo: APIRequestContext,
	spans: string[],
	limit = 20,
	window: Window = runWindowInSeconds()
): Promise<string[]> {
	const ofRun = `resource.e2e.run = "${run}"`;
	const query =
		spans.length === 0
			? `{ ${ofRun} }`
			: spans.map((condition) => `{ ${ofRun} && ${condition} }`).join(' && ');
	const answer = await tempo.get('api/search', {
		params: { q: query, ...window, limit, spss: 1 }
	});
	expect(answer.status(), await answer.text()).toBe(200);
	const found = (await answer.json()) as { traces?: { traceID: string }[] };
	return (found.traces ?? []).map((trace) => trace.traceID);
}

/** Reads a trace that a search has found. Tempo may answer without its spans for a moment, so this retries. */
export async function readTrace(tempo: APIRequestContext, id: string): Promise<Trace> {
	let text = '';
	let resourceSpans: ResourceSpans[] | undefined;
	await expect(async () => {
		const answer = await tempo.get(`api/v2/traces/${id}`);
		expect(answer.status(), `trace ${id}`).toBe(200);
		text = await answer.text();
		resourceSpans = (JSON.parse(text) as { trace?: { resourceSpans?: ResourceSpans[] } }).trace
			?.resourceSpans;
		expect(resourceSpans, `the spans of trace ${id}`).toBeDefined();
	}).toPass({ timeout: 10_000 });
	const spans = (resourceSpans ?? []).flatMap((resource) =>
		resource.scopeSpans.flatMap((scope) => scope.spans)
	);
	return { id, text, spans };
}

/** Reads the run's log lines, at most `limit` of them. */
export async function readRunLogs(loki: APIRequestContext, limit: number): Promise<Logs> {
	const { start, end } = runWindowInSeconds();
	const answer = await loki.get('loki/api/v1/query_range', {
		params: {
			query: `{service_name="gold-ballot"} | e2e_run = "${run}"`,
			start: `${start}000000000`,
			end: `${end}000000000`,
			limit,
			direction: 'forward'
		}
	});
	expect(answer.status(), await answer.text()).toBe(200);
	const text = await answer.text();
	const { data } = JSON.parse(text) as { data: { result: { values: unknown[] }[] } };
	return { text, lines: data.result.reduce((lines, stream) => lines + stream.values.length, 0) };
}
