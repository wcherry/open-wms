import { defineConfig, devices } from '@playwright/test';
import * as path from 'node:path';
import { BASE_URL, runDir } from './fixtures/env';

/**
 * End-to-end tests (agent_docs/roadmaps/group-k-e2e-testing.md): Chromium against the real image,
 * one stack per run. `scripts/run-tests.sh` builds the image and sets RUN_DIR; global setup starts
 * the stack and signs in each role once; global teardown keeps the evidence and stops it.
 */
export default defineConfig({
  testDir: './tests',
  outputDir: path.join(runDir(), 'playwright-artifacts'),
  // One database for the whole run: tests create their own data, but run one at a time.
  workers: 1,
  fullyParallel: false,
  forbidOnly: !!process.env.CI,
  retries: process.env.CI ? 1 : 0,
  timeout: 60_000,
  expect: { timeout: 10_000 },
  reporter: [
    ['list'],
    ['html', { outputFolder: path.join(runDir(), 'playwright-report'), open: 'never' }],
    ...(process.env.CI ? [['github'] as const] : []),
  ],
  use: {
    baseURL: BASE_URL,
    trace: 'on',
    screenshot: 'only-on-failure',
    video: 'retain-on-failure',
    // Same viewport and clock zone everywhere; animations off so nothing waits on a transition.
    viewport: { width: 1440, height: 900 },
    timezoneId: 'UTC',
    locale: 'en-US',
    reducedMotion: 'reduce',
    actionTimeout: 15_000,
  },
  globalSetup: './global-setup.ts',
  globalTeardown: './global-teardown.ts',
  projects: [{ name: 'chromium', use: { ...devices['Desktop Chrome'], viewport: { width: 1440, height: 900 } } }],
});
