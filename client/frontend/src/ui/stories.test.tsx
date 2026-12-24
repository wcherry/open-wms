/**
 * Every story is a test (Group M, D3): it renders in light and dark mode without an error, and
 * passes axe. A story's own `play` function runs too, so a story can check its behaviour.
 */
import React from 'react';
import { cleanup, render, waitFor } from '@testing-library/react';
import { composeStories } from '@storybook/react-vite';
import type { Meta, StoryFn } from '@storybook/react-vite';
import preview from '../../.storybook/preview';
import { axeViolations } from './axe';

type StoryModule = { default: Meta } & Record<string, StoryFn>;
const modules = import.meta.glob<StoryModule>('../**/*.stories.tsx', { eager: true });

afterEach(cleanup);

for (const [file, module] of Object.entries(modules)) {
  describe(file.replace('../', ''), () => {
    for (const mode of ['light', 'dark'] as const) {
      const stories = composeStories(module, { ...preview, initialGlobals: { ...preview.initialGlobals, mode } });
      for (const [name, Story] of Object.entries(stories)) {
        it(`${name} (${mode})`, async () => {
          const errors: unknown[] = [];
          const spy = vi.spyOn(console, 'error').mockImplementation((...args) => {
            // A play function's clicks run outside React's act(): that warning is the runner's, not the story's.
            if (String(args[0]).includes('not wrapped in act')) return;
            errors.push(args);
          });
          try {
            const { container } = render(<Story />);
            // Let fetches and effects settle before checking.
            // Dialogs render outside the container (a portal): either counts.
            await waitFor(() => expect(container.innerHTML !== '' || !!document.querySelector('[role=dialog]')).toBe(true));
            await new Promise((r) => setTimeout(r, 20));
            if (Story.play) await Story.play({ canvasElement: container } as never);
            expect(await axeViolations()).toEqual([]);
            expect(errors.map((e) => (e as unknown[]).slice(0, 3).map(String).join(" | "))).toEqual([]);
          } finally {
            spy.mockRestore();
          }
        });
      }
    }
  });
}
