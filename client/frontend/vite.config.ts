import { execSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { defineConfig } from 'vitest/config';
import react from '@vitejs/plugin-react';

const configDir = path.dirname(fileURLToPath(import.meta.url));

/**
 * What the app shows as "the version you are running" (src/version.ts, design.md §15.1).
 *
 * `version.txt` (`version=` / `commit=`) is written per image by the Dockerfile's frontend stage
 * (scripts/write-version.mjs) and is not in the repo, so a build outside a container has no
 * version and names the commit git gives instead. Inlined at build time: the built app is static
 * files served by the Rust server, with no process left to read the environment.
 */
function readVersionFile(): { version: string; commit: string } | null {
  let text: string;
  try {
    text = readFileSync(path.resolve(configDir, 'version.txt'), 'utf8');
  } catch {
    return null;
  }
  const field = (key: string): string => new RegExp(`^${key}=(.*)$`, 'm').exec(text)?.[1].trim() ?? '';
  return { version: field('version'), commit: field('commit') };
}

/** A local build isn't a release and claims no version, but the commit is one cheap command away. */
function commitFromGit(): string {
  try {
    return execSync('git rev-parse --short HEAD', { cwd: configDir, stdio: ['ignore', 'pipe', 'ignore'] }).toString().trim();
  } catch {
    return '';
  }
}

const { version: appVersion, commit: buildCommit } = readVersionFile() ?? { version: '', commit: commitFromGit() };

// The Rust backend serves the built app from ./client/frontend/build (CLIENT_PATH),
// so keep CRA's output directory.
export default defineConfig({
  plugins: [react()],
  define: {
    __APP_VERSION__: JSON.stringify(appVersion),
    __BUILD_ID__: JSON.stringify(buildCommit),
  },
  build: {
    outDir: 'build',
  },
  server: {
    port: 3000,
    proxy: {
      '/api': 'http://127.0.0.1:8080',
    },
  },
  test: {
    environment: 'jsdom',
    globals: true,
    setupFiles: './src/setupTests.ts',
    // `yarn coverage`: the app's own code, not tests, stories or generated types
    coverage: {
      provider: 'v8',
      include: ['src/**/*.{ts,tsx}'],
      exclude: ['src/**/*.test.*', 'src/**/*.stories.*', 'src/api-types.ts'],
      reporter: ['text-summary', 'html'],
    },
  },
});
