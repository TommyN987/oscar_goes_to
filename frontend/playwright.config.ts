import { defineConfig, devices } from '@playwright/test';
import { cpus } from 'node:os';

/**
 * The end-to-end suite: every test in `e2e` runs in three browsers at three widths (spec rules 6.2.1 and 6.2.2),
 * and then `telemetry.spec.ts` reads the run's spans back from the local Grafana (spec rules 2.7.2, 2.7.6 and 6.5.6).
 * `just e2e` runs it in the Playwright container against the test image, behind the HTTPS edge of compose.yaml.
 */
const origin = process.env.E2E_ORIGIN;
if (origin === undefined) {
	throw new Error('E2E_ORIGIN names the app under test; run the suite with `just e2e`.');
}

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
		testIgnore: 'telemetry.spec.ts'
	}))
);

export default defineConfig({
	testDir: 'e2e',
	fullyParallel: true,
	// Playwright's default, half the logical cores, but at most three. With six workers, each of three full runs saw
	// Firefox's content process die on signal 11 during an accessibility scan; with three, none of three runs did.
	// Free memory stayed above 3.5 GB, and Firefox alone in six workers never crashed: it takes the three browsers together.
	workers: Math.min(3, Math.max(1, Math.floor(cpus().length / 2))),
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
		{
			name: 'telemetry',
			testMatch: 'telemetry.spec.ts',
			dependencies: browserProjects.map((project) => project.name)
		}
	]
});
