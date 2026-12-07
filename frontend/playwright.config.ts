import { defineConfig, devices } from '@playwright/test';

/**
 * The end-to-end suite: every test in `e2e` runs in three browsers at three widths (spec rules 6.2.1 and 6.2.2),
 * and then `telemetry.spec.ts` reads the run's spans back from the local Grafana (spec rules 2.7.2, 2.7.6 and 6.5.6).
 * `just e2e` runs it in the Playwright container against the test image, behind the HTTPS edge of compose.yaml,
 * once for each phase of the 99th it imports in turn: Upcoming, Open, then Locked (`scripts/e2e.sh`).
 */
const origin = process.env.E2E_ORIGIN;
if (origin === undefined) {
	throw new Error('E2E_ORIGIN names the app under test; run the suite with `just e2e`.');
}
const phase = process.env.E2E_PHASE;
if (phase !== 'upcoming' && phase !== 'open' && phase !== 'locked') {
	throw new Error(
		'E2E_PHASE names the phase the 99th is in: upcoming, open or locked; run the suite with `just e2e`.'
	);
}
/** A tagged test runs only in its phase, and an untagged one while Open (`e2e/support.ts`). */
const inThisPhase =
	phase === 'open' ? { grepInvert: /@upcoming|@locked/ } : { grep: new RegExp(`@${phase}`) };

const browsers = {
	chromium: devices['Desktop Chrome'],
	firefox: devices['Desktop Firefox'],
	webkit: devices['Desktop Safari']
};
const widths = [360, 768, 1280];
const browserProjects = Object.entries(browsers).flatMap(([browser, device]) =>
	widths.map((width) => ({
		name: `${browser}-${width}`,
		use: { ...device, viewport: { width, height: 800 } },
		testIgnore: 'telemetry.spec.ts',
		...inThisPhase
	}))
);

export default defineConfig({
	testDir: 'e2e',
	fullyParallel: true,
	forbidOnly: process.env.CI === 'true',
	reporter: process.env.CI === 'true' ? [['list'], ['html', { open: 'never' }]] : 'list',
	globalSetup: './e2e/app-ready.ts',
	use: {
		baseURL: origin,
		// The edge's certificate comes from Caddy's own authority, which no browser knows.
		ignoreHTTPSErrors: true,
		trace: 'retain-on-failure'
	},
	projects: [
		...browserProjects,
		// After the last phase, so it reads the spans of the whole run.
		...(phase === 'locked'
			? [
					{
						name: 'telemetry',
						testMatch: 'telemetry.spec.ts',
						dependencies: browserProjects.map((project) => project.name)
					}
				]
			: [])
	]
});
