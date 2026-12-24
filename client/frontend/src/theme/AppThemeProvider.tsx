import React from 'react';
import { CssBaseline, useMediaQuery } from '@mui/material';
import { ThemeProvider, useTheme } from '@mui/material/styles';
import { createAppTheme, fallbackAppTheme } from './createAppTheme';
import { DEFAULT_DENSITY, DEFAULT_THEME_ID, DENSITIES, THEMES, getThemeDefinition } from './registry';
import type { AppThemeExtras, ColorMode, ColorModePreference, DensityId } from './types';

/** The user's choices, kept per browser: a shared floor terminal keeps its own look. */
export interface AppearanceSettings {
  themeId: string;
  colorMode: ColorModePreference;
  density: DensityId;
}

export const APPEARANCE_KEY = 'appearance';
const DEFAULTS: AppearanceSettings = { themeId: DEFAULT_THEME_ID, colorMode: 'system', density: DEFAULT_DENSITY };

/** Saved settings, with anything unknown (a removed theme, a hand-edited value) put back to the default. */
export function loadAppearance(): AppearanceSettings {
  try {
    const saved = JSON.parse(localStorage.getItem(APPEARANCE_KEY) ?? '{}') as Partial<AppearanceSettings>;
    return {
      themeId: THEMES.some((t) => t.id === saved.themeId) ? saved.themeId! : DEFAULTS.themeId,
      colorMode: ['light', 'dark', 'system'].includes(saved.colorMode as string) ? saved.colorMode! : DEFAULTS.colorMode,
      density: saved.density && saved.density in DENSITIES ? saved.density : DEFAULTS.density,
    };
  } catch {
    return DEFAULTS;
  }
}

interface AppearanceContextValue {
  settings: AppearanceSettings;
  /** The colour mode in use: 'system' resolved to light or dark. */
  mode: ColorMode;
  update: (change: Partial<AppearanceSettings>) => void;
}

const AppearanceContext = React.createContext<AppearanceContextValue | null>(null);

/** The appearance settings and a way to change them. */
export function useAppearance(): AppearanceContextValue {
  const value = React.useContext(AppearanceContext);
  if (!value) throw new Error('useAppearance needs an AppThemeProvider above it');
  return value;
}

/** Whether an AppThemeProvider is mounted: the appearance menu hides itself without one. */
export function useHasAppearance(): boolean {
  return React.useContext(AppearanceContext) !== null;
}

/** The app's tokens and density: from the theme in use, or the default look outside a provider. */
export function useAppTheme(): AppThemeExtras {
  const theme = useTheme();
  return theme.app ?? fallbackAppTheme.app;
}

/**
 * The app's theme. `settings` fixes the look instead of the saved one (Storybook's toolbars,
 * tests), and nothing is saved.
 */
export function AppThemeProvider({ children, settings: fixed }: { children: React.ReactNode; settings?: Partial<AppearanceSettings> }) {
  const [saved, setSettings] = React.useState<AppearanceSettings>(loadAppearance);
  const settings = React.useMemo(() => (fixed ? { ...saved, ...fixed } : saved), [saved, fixed]);
  const prefersDark = useMediaQuery('(prefers-color-scheme: dark)', { noSsr: true });
  const mode: ColorMode = settings.colorMode === 'system' ? (prefersDark ? 'dark' : 'light') : settings.colorMode;

  const theme = React.useMemo(
    () => createAppTheme(getThemeDefinition(settings.themeId), mode, DENSITIES[settings.density]),
    [settings.themeId, settings.density, mode],
  );

  const update = React.useCallback((change: Partial<AppearanceSettings>) => {
    setSettings((current) => {
      const next = { ...current, ...change };
      if (!fixed) localStorage.setItem(APPEARANCE_KEY, JSON.stringify(next));
      return next;
    });
  }, [fixed]);

  const value = React.useMemo(() => ({ settings, mode, update }), [settings, mode, update]);

  return (
    <AppearanceContext.Provider value={value}>
      <ThemeProvider theme={theme}>
        <CssBaseline enableColorScheme />
        {children}
      </ThemeProvider>
    </AppearanceContext.Provider>
  );
}

/**
 * Content that stands for paper (labels, manifests, print previews): always the light look of the
 * current theme and density, so it reads the same on screen in dark mode as it prints.
 */
export function PaperLook({ children }: { children: React.ReactNode }) {
  const outer = useTheme();
  const app = outer.app ?? fallbackAppTheme.app;
  const theme = React.useMemo(
    () => (app.mode === 'light' ? outer : createAppTheme(getThemeDefinition(app.themeId), 'light', app.density)),
    [outer, app],
  );
  return <ThemeProvider theme={theme}>{children}</ThemeProvider>;
}
