import type { StorybookConfig } from '@storybook/react-vite';

/**
 * The web client's component library (Group M). Stories sit beside their components, in
 * `src/ui/` and `src/components/`, and the Foundations pages in `src/ui/foundations/`.
 * The app's own vite.config.ts is used, so the version defines and plugins match the app.
 */
const config: StorybookConfig = {
  stories: ['../src/**/*.mdx', '../src/**/*.stories.@(ts|tsx)'],
  addons: ['@storybook/addon-docs', '@storybook/addon-a11y'],
  framework: { name: '@storybook/react-vite', options: {} },
  core: { disableTelemetry: true },
};

export default config;
