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

/** What a status means, whatever its words (ui-ux-standards.md §4): one status, one tone, everywhere. */
export type StatusTone = 'neutral' | 'info' | 'progress' | 'success' | 'warning' | 'danger';
export const STATUS_TONES: readonly StatusTone[] = ['neutral', 'info', 'progress', 'success', 'warning', 'danger'];

/** A tone's colours: a solid fill (marks, blocks, dots) with its text, and a soft fill for chips with its text. */
export interface ToneColors { fill: string; onFill: string; soft: string; onSoft: string }

/** The kinds of object on a layout plan (layout/shapes.ts): each has its own fill and outline. */
export type PlanKind = 'ZONE' | 'RACK_RUN' | 'SHELF_UNIT' | 'FLOOR_BLOCK' | 'AISLE' | 'DOCK_DOOR' | 'STAGING_LANE'
  | 'QUARANTINE_AREA' | 'WALL' | 'COLUMN' | 'SPACE';

/** Floor drawings: the floor map, the layout plan and its 3D view. */
export interface MapTokens {
  background: string;
  border: string;
  /** Text drawn on the map, and on the region fills. */
  label: string;
  /** A location's outline, and the outline of one that is full. */
  outline: string;
  /** Storage regions, in fixed order (never cycled past the end: the last repeats). */
  regions: string[];
  unassigned: string;
  yard: { fill: string; stroke: string; label: string };
  /** Dock doors with open loads, and idle ones; `onDoor` is the text on both. */
  door: { busy: string; idle: string; onDoor: string };
  /** The plan's guide lines (aisle centres) and flow arrows, and text on dark kinds (walls, doors). */
  guide: string;
  arrow: string;
  onDark: string;
  kinds: Record<PlanKind, { fill: string; stroke: string }>;
  /** The 3D view's light: from the sky, from the ground. */
  scene: { sky: string; ground: string };
}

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
  nav: {
    background: string; text: string; hover: string; hoverText: string; activeBackground: string; activeText: string;
    /** The product name, and the account button's initials. */
    brand: string; avatarBackground: string; avatarText: string;
  };
  /** The strip of a section's pages under the top bar. */
  subnav: { background: string; text: string; activeText: string; indicator: string; border: string };
  /** Status tones (ui/status.ts maps each status to one). */
  status: Record<StatusTone, ToneColors>;
  /** Charts: series in fixed order (ui-ux-standards.md §12), grid lines and axes. */
  chart: { series: string[]; grid: string; axis: string };
  map: MapTokens;
  /** Content that stands for paper (labels, manifests): the same in both modes, as it prints. */
  paper: { background: string; text: string; border: string; cut: string };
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
