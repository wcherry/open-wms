import React from 'react';
import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { vi } from 'vitest';
import { fullVersionLabel, versionLabel } from './version';
import { VersionFooter } from './NavBar';
// @ts-expect-error: a plain .mjs script, without type declarations
import { formatVersionFile, shortCommit } from '../scripts/write-version.mjs';

test('a release shows its version; a local build its commit; an unknown build nothing', () => {
  expect(versionLabel('0.3.42', 'a1b2c3d')).toBe('v0.3.42');
  expect(fullVersionLabel('0.3.42', 'a1b2c3d')).toBe('v0.3.42 (a1b2c3d)');
  expect(versionLabel('', 'a1b2c3d')).toBe('a1b2c3d');
  expect(fullVersionLabel('', 'a1b2c3d')).toBe('(a1b2c3d)');
  expect(versionLabel('', '')).toBe('');
});

test('the image build writes the version file vite.config.ts reads', () => {
  expect(shortCommit('a1b2c3d4e5f60718293a4b5c6d7e8f9012345678\n')).toBe('a1b2c3d');
  expect(formatVersionFile({ version: '0.3.42', commit: 'a1b2c3d' })).toBe('version=0.3.42\ncommit=a1b2c3d\n');
});

test('the menu footer shows the version and copies it', async () => {
  const writeText = vi.fn().mockResolvedValue(undefined);
  Object.defineProperty(navigator, 'clipboard', { value: { writeText }, configurable: true });
  render(<VersionFooter label="v0.3.42" full="v0.3.42 (a1b2c3d)" />);
  expect(screen.getByText('v0.3.42')).toBeInTheDocument();
  await userEvent.click(screen.getByRole('button', { name: 'Copy the version' }));
  await waitFor(() => expect(writeText).toHaveBeenCalledWith('OpenWMS v0.3.42 (a1b2c3d)'));
});

test('a build with no identity shows no footer', () => {
  const { container } = render(<VersionFooter label="" full="" />);
  expect(container).toBeEmptyDOMElement();
});
