import type { ThemeDefinition } from '../types';

/**
 * Floor Ready: a navy top bar with a safety-yellow highlight, built to read well on a warehouse
 * terminal or tablet as well as a desk.
 */
export const floorReady: ThemeDefinition = {
  id: 'floor-ready',
  label: 'Floor Ready',
  description: 'Navy and safety yellow, high contrast',
  fonts: {
    body: '"Inter Variable", Inter, system-ui, -apple-system, "Segoe UI", Roboto, sans-serif',
    heading: '"Space Grotesk Variable", "Space Grotesk", "Inter Variable", system-ui, sans-serif',
    mono: 'ui-monospace, SFMono-Regular, Menlo, Consolas, monospace',
  },
  radius: 10,
  palettes: {
    light: {
      background: '#F1F5F9',
      surface: '#FFFFFF',
      surfaceMuted: '#F8FAFC',
      border: '#E2E8F0',
      text: '#0F172A',
      textMuted: '#475569',
      primary: '#1E3A8A',
      primaryContrast: '#FFFFFF',
      accent: '#FACC15',
      accentContrast: '#0F172A',
      link: '#1E40AF',
      success: '#15803D',
      warning: '#B45309',
      error: '#B91C1C',
      info: '#1D4ED8',
      nav: { background: '#0F172A', text: '#CBD5E1', hover: '#1E293B', activeBackground: '#FACC15', activeText: '#0F172A' },
      subnav: { background: '#FFFFFF', text: '#475569', activeText: '#0F172A', indicator: '#0F172A', border: '#E2E8F0' },
    },
    dark: {
      background: '#0B1220',
      surface: '#111A2B',
      surfaceMuted: '#162036',
      border: '#24324D',
      text: '#E2E8F0',
      textMuted: '#94A3B8',
      primary: '#FACC15',
      primaryContrast: '#0F172A',
      accent: '#FACC15',
      accentContrast: '#0F172A',
      link: '#93C5FD',
      success: '#4ADE80',
      warning: '#FBBF24',
      error: '#F87171',
      info: '#60A5FA',
      nav: { background: '#060B16', text: '#CBD5E1', hover: '#1A2438', activeBackground: '#FACC15', activeText: '#0F172A' },
      subnav: { background: '#0E1626', text: '#94A3B8', activeText: '#F8FAFC', indicator: '#FACC15', border: '#24324D' },
    },
  },
};
