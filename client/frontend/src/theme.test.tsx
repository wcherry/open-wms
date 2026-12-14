import React from 'react';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useTheme } from '@mui/material/styles';
import {
  APPEARANCE_KEY, AppThemeProvider, DENSITIES, THEMES, createAppTheme, getThemeDefinition, loadAppearance, useAppearance,
} from './theme';
import AppearanceMenu from './AppearanceMenu';

afterEach(() => localStorage.clear());

describe('theme registry', () => {
  it('gives every registered theme both colour modes', () => {
    for (const t of THEMES) {
      expect(t.palettes.light).toBeDefined();
      expect(t.palettes.dark).toBeDefined();
      expect(new Set(THEMES.map((x) => x.id)).size).toBe(THEMES.length);
    }
  });

  it('falls back to the default theme for an id no longer registered', () => {
    expect(getThemeDefinition('gone').id).toBe('floor-ready');
  });

  it('builds a MUI theme from a theme, a mode and a density', () => {
    const dark = createAppTheme(getThemeDefinition('floor-ready'), 'dark', DENSITIES.spacious);
    expect(dark.palette.mode).toBe('dark');
    expect(dark.palette.background.default).toBe(THEMES[0].palettes.dark.background);
    expect(dark.typography.fontSize).toBe(16);
    expect(dark.spacing(2)).toBe('18px');
    expect(dark.app.density.id).toBe('spacious');

    const compact = createAppTheme(getThemeDefinition('floor-ready'), 'light', DENSITIES.compact);
    expect(compact.spacing(2)).toBe('12px');
    expect(compact.components?.MuiTableCell?.defaultProps?.size).toBe('small');
  });
});

describe('appearance settings', () => {
  it('puts unknown saved values back to the defaults', () => {
    localStorage.setItem(APPEARANCE_KEY, JSON.stringify({ themeId: 'gone', colorMode: 'purple', density: 'tiny' }));
    expect(loadAppearance()).toEqual({ themeId: 'floor-ready', colorMode: 'system', density: 'normal' });
    localStorage.setItem(APPEARANCE_KEY, 'not json');
    expect(loadAppearance().density).toBe('normal');
  });

  function Probe() {
    const theme = useTheme();
    const { settings } = useAppearance();
    return <div data-testid="probe">{`${theme.palette.mode} ${theme.app.density.id} ${settings.colorMode}`}</div>;
  }

  it('changes the colour mode and density from the appearance menu and remembers them', async () => {
    render(<AppThemeProvider><AppearanceMenu /><Probe /></AppThemeProvider>);
    // No system preference in the test browser: "system" resolves to light.
    expect(screen.getByTestId('probe')).toHaveTextContent('light normal system');

    await userEvent.click(screen.getByRole('button', { name: 'Appearance' }));
    await userEvent.click(screen.getByRole('button', { name: 'Dark' }));
    await userEvent.click(screen.getByRole('button', { name: 'Compact' }));
    expect(screen.getByTestId('probe')).toHaveTextContent('dark compact dark');
    expect(JSON.parse(localStorage.getItem(APPEARANCE_KEY)!)).toMatchObject({ colorMode: 'dark', density: 'compact' });
  });

  it('hides the appearance menu where no provider is mounted', () => {
    const { container } = render(<AppearanceMenu />);
    expect(container).toBeEmptyDOMElement();
  });
});
