import { defineConfig } from 'vitest/config';
import react from '@vitejs/plugin-react';

// The Rust backend serves the built app from ./client/frontend/build (CLIENT_PATH),
// so keep CRA's output directory.
export default defineConfig({
  plugins: [react()],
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
  },
});
