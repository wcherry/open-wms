/**
 * The theme system's vocabulary.
 *
 * A *theme* (ThemeDefinition) is a named look: fonts, corner radius and one set of colour tokens per
 * colour mode. *Density* is independent of the theme: it scales spacing, type and control sizes.
 * The user picks a theme, a colour mode (light, dark or follow the system) and a density; the three
 * together build one MUI theme (createAppTheme.ts).
 *
 * To add a theme: write a ThemeDefinition in `themes/` and list it in `registry.ts`. Nothing else
 * changes: the appearance menu offers every registered theme.
 */
import type { ThemeOptions } from '@mui/material/styles';

export type ColorMode = 'light' | 'dark';
export type ColorModePreference = ColorMode | 'system';
export type DensityId = 'compact' | 'normal' | 'spacious';

/** The colours a theme gives for one colour mode. Components read these, never raw hex values. */
export interface ThemeTokens {
  /** The page behind everything. */
  background: string;
  /** Cards, tables, dialogs, inputs. */
  surface: string;
  /** Table headers, hovered rows, quiet fills. */
  surfaceMuted: string;
  border: string;
  text: string;
  textMuted: string;
  /** Interactive colour: links, focus rings, outlined and text buttons, checkboxes. */
  primary: string;
  primaryContrast: string;
  /** The brand highlight: the main call to action and the current menu item. */
  accent: string;
  accentContrast: string;
  link: string;
  success: string;
  warning: string;
  error: string;
  info: string;
  /** The top bar. */
  nav: { background: string; text: string; hover: string; activeBackground: string; activeText: string };
  /** The strip of a section's pages under the top bar. */
  subnav: { background: string; text: string; activeText: string; indicator: string; border: string };
}

export interface ThemeDefinition {
  /** Stored in the user's settings: never rename one that has shipped. */
  id: string;
  label: string;
  description: string;
  fonts: { body: string; heading: string; mono: string };
  /** Corner radius in px for controls and cards. */
  radius: number;
  palettes: Record<ColorMode, ThemeTokens>;
  /** Optional last word on the MUI options, for a theme that needs more than tokens. */
  customize?: (options: ThemeOptions, context: { mode: ColorMode; density: DensityMetrics; tokens: ThemeTokens }) => ThemeOptions;
}

/** What a density sets. Sizes are px. */
export interface DensityMetrics {
  id: DensityId;
  label: string;
  /** MUI's base font size. */
  fontSize: number;
  /** MUI's spacing unit: `p: 2` is twice this. */
  spacing: number;
  /** The size MUI inputs, selects and tables are given by default. */
  controlSize: 'small' | 'medium';
  buttonSize: 'small' | 'medium' | 'large';
  buttonMinHeight: number;
  tableCellPadding: string;
  /** Height of a top-bar or page-tab item: 44 or more is a comfortable touch target. */
  navItemHeight: number;
  pagePaddingX: number;
  pagePaddingY: number;
  headingSize: number;
}

/** What the app keeps on the MUI theme for its own components (theme.app). */
export interface AppThemeExtras {
  themeId: string;
  mode: ColorMode;
  tokens: ThemeTokens;
  density: DensityMetrics;
  fonts: ThemeDefinition['fonts'];
}

declare module '@mui/material/styles' {
  interface Theme {
    app: AppThemeExtras;
  }
  interface ThemeOptions {
    app?: AppThemeExtras;
  }
}
