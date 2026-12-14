import type { DensityId, DensityMetrics, ThemeDefinition } from './types';
import { floorReady } from './themes/floorReady';

/** Every theme the user can pick, in menu order. Add a new theme's definition here. */
export const THEMES: readonly ThemeDefinition[] = [floorReady];

export const DEFAULT_THEME_ID = floorReady.id;

/** The theme with this id, or the default one for an id no longer registered. */
export function getThemeDefinition(id: string | undefined): ThemeDefinition {
  return THEMES.find((t) => t.id === id) ?? THEMES.find((t) => t.id === DEFAULT_THEME_ID)!;
}

export const DENSITIES: Record<DensityId, DensityMetrics> = {
  compact: {
    id: 'compact', label: 'Compact', fontSize: 13, spacing: 6,
    controlSize: 'small', buttonSize: 'small', buttonMinHeight: 32,
    tableCellPadding: '6px 12px', navItemHeight: 40, pagePaddingX: 16, pagePaddingY: 12, headingSize: 22,
  },
  normal: {
    id: 'normal', label: 'Normal', fontSize: 14, spacing: 8,
    controlSize: 'small', buttonSize: 'medium', buttonMinHeight: 40,
    tableCellPadding: '12px 16px', navItemHeight: 44, pagePaddingX: 24, pagePaddingY: 20, headingSize: 28,
  },
  spacious: {
    id: 'spacious', label: 'Spacious', fontSize: 16, spacing: 9,
    controlSize: 'medium', buttonSize: 'large', buttonMinHeight: 52,
    tableCellPadding: '16px 20px', navItemHeight: 52, pagePaddingX: 32, pagePaddingY: 28, headingSize: 32,
  },
};

export const DENSITY_IDS = Object.keys(DENSITIES) as DensityId[];
export const DEFAULT_DENSITY: DensityId = 'normal';
