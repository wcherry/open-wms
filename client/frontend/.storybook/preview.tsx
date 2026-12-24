import React from 'react';
import type { Decorator, Preview } from '@storybook/react-vite';
import '@fontsource-variable/inter';
import '@fontsource-variable/space-grotesk';
import { AppThemeProvider, DENSITY_IDS, DENSITIES, THEMES, DEFAULT_DENSITY, DEFAULT_THEME_ID } from '../src/theme';
import type { ColorMode, DensityId } from '../src/theme';
import { MockApi, Providers } from '../src/ui/testing';
import type { MockRoutes } from '../src/ui/testing';
import type { Permission } from '../src/api-types';

/**
 * Every story renders through the real theme, in the theme, colour mode and density the toolbar
 * picks, inside the providers a page has. A story sets `parameters.permissions` for the session
 * and `parameters.api` for the fake API (src/ui/testing.tsx).
 */
const withApp: Decorator = (Story, context) => {
  const { theme, mode, density } = context.globals as { theme: string; mode: ColorMode; density: DensityId };
  const settings = React.useMemo(() => ({ themeId: theme, colorMode: mode, density }), [theme, mode, density]);
  const params = context.parameters as { permissions?: Permission[]; api?: MockRoutes; path?: string };
  return (
    <AppThemeProvider settings={settings}>
      <MockApi routes={params.api ?? {}}>
        <Providers permissions={params.permissions} path={params.path}>
          <Story />
        </Providers>
      </MockApi>
    </AppThemeProvider>
  );
};

const preview: Preview = {
  decorators: [withApp],
  globalTypes: {
    theme: {
      description: 'Theme',
      toolbar: { title: 'Theme', icon: 'paintbrush', items: THEMES.map((t) => ({ value: t.id, title: t.label })), dynamicTitle: true },
    },
    mode: {
      description: 'Colour mode',
      toolbar: { title: 'Mode', icon: 'mirror', items: [{ value: 'light', title: 'Light' }, { value: 'dark', title: 'Dark' }], dynamicTitle: true },
    },
    density: {
      description: 'Density',
      toolbar: { title: 'Density', icon: 'component', items: DENSITY_IDS.map((d) => ({ value: d, title: DENSITIES[d].label })), dynamicTitle: true },
    },
  },
  initialGlobals: { theme: DEFAULT_THEME_ID, mode: 'light', density: DEFAULT_DENSITY },
  parameters: {
    layout: 'padded',
    controls: { matchers: { color: /(background|color)$/i, date: /Date$/i } },
    // A story that fails the accessibility check fails (also in Vitest: src/ui/stories.test.tsx).
    a11y: { test: 'error' },
  },
  tags: ['autodocs'],
};

export default preview;
