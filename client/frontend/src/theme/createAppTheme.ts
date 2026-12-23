import { alpha, createTheme, darken, type Theme, type ThemeOptions } from '@mui/material/styles';
import type { ColorMode, DensityMetrics, ThemeDefinition } from './types';
import { DENSITIES, DEFAULT_DENSITY, getThemeDefinition } from './registry';

/** One MUI theme from a theme definition, a colour mode and a density. */
export function createAppTheme(definition: ThemeDefinition, mode: ColorMode, density: DensityMetrics): Theme {
  const t = definition.palettes[mode];
  const { fonts, radius } = definition;
  const heading = { fontFamily: fonts.heading, fontWeight: 700, letterSpacing: '-0.01em' };

  const options: ThemeOptions = {
    app: { themeId: definition.id, mode, tokens: t, density, fonts },
    spacing: density.spacing,
    shape: { borderRadius: radius },
    palette: {
      mode,
      primary: { main: t.primary, contrastText: t.primaryContrast },
      secondary: { main: t.accent, contrastText: t.accentContrast },
      success: { main: t.success },
      warning: { main: t.warning },
      error: { main: t.error },
      info: { main: t.info },
      background: { default: t.background, paper: t.surface },
      text: { primary: t.text, secondary: t.textMuted },
      divider: t.border,
      action: { hover: alpha(t.text, 0.05), selected: alpha(t.primary, 0.12) },
    },
    typography: {
      fontFamily: fonts.body,
      fontSize: density.fontSize,
      h1: { ...heading, fontSize: density.headingSize },
      h2: { ...heading, fontSize: density.headingSize * 0.85 },
      h3: { ...heading, fontSize: density.headingSize * 0.75 },
      h4: { ...heading, fontSize: density.headingSize * 0.7 },
      h5: { ...heading, fontSize: density.headingSize * 0.62 },
      h6: { ...heading, fontSize: density.headingSize * 0.56 },
      button: { textTransform: 'none', fontWeight: 600 },
    },
    components: {
      MuiCssBaseline: {
        styleOverrides: {
          body: { backgroundColor: t.background, color: t.text },
          a: { color: t.link },
        },
      },
      MuiButton: {
        defaultProps: { disableElevation: true, size: density.buttonSize },
        styleOverrides: {
          root: {
            minHeight: density.buttonMinHeight,
            borderRadius: radius,
            variants: [
              {
                // The main action on a page: the theme's accent, as on the top bar.
                props: { variant: 'contained', color: 'primary' },
                style: { backgroundColor: t.accent, color: t.accentContrast, '&:hover': { backgroundColor: darken(t.accent, 0.08) } },
              },
            ],
          },
          outlined: { borderWidth: 2, '&:hover': { borderWidth: 2 } },
        },
      },
      MuiIconButton: { defaultProps: { size: density.controlSize } },
      MuiTextField: { defaultProps: { size: density.controlSize } },
      MuiFormControl: { defaultProps: { size: density.controlSize } },
      MuiSelect: { defaultProps: { size: density.controlSize } },
      MuiAutocomplete: { defaultProps: { size: density.controlSize } },
      MuiToggleButtonGroup: { defaultProps: { size: density.controlSize } },
      // MUI's unselected toggle text (action.active) falls just short of 4.5:1 on muted surfaces.
      MuiToggleButton: { styleOverrides: { root: { color: t.textMuted } } },
      MuiOutlinedInput: {
        styleOverrides: {
          root: { borderRadius: radius, backgroundColor: t.surface },
          notchedOutline: { borderColor: t.border, borderWidth: 2 },
        },
      },
      MuiPaper: {
        defaultProps: { elevation: 0 },
        styleOverrides: {
          root: ({ ownerState }) => ({
            backgroundImage: 'none',
            ...(ownerState.variant !== 'outlined' && !ownerState.elevation ? { border: `1px solid ${t.border}` } : {}),
          }),
          rounded: { borderRadius: radius + 4 },
        },
      },
      MuiTableCell: {
        defaultProps: { size: density.controlSize },
        styleOverrides: {
          root: {
            borderBottomColor: t.border,
            '&:not(.MuiTableCell-paddingCheckbox):not(.MuiTableCell-paddingNone)': { padding: density.tableCellPadding },
          },
          head: { fontWeight: 700, color: t.textMuted, backgroundColor: t.surfaceMuted, whiteSpace: 'nowrap' },
        },
      },
      MuiTab: {
        styleOverrides: { root: { textTransform: 'none', fontWeight: 600, minHeight: density.navItemHeight } },
      },
      MuiTabs: { styleOverrides: { root: { minHeight: density.navItemHeight } } },
      MuiChip: { styleOverrides: { root: { fontWeight: 600 } } },
      MuiLink: { styleOverrides: { root: { color: t.link } } },
      MuiDialogTitle: { styleOverrides: { root: { fontFamily: fonts.heading, fontWeight: 700 } } },
      MuiCardHeader: { styleOverrides: { title: { fontFamily: fonts.heading, fontWeight: 700 } } },
      MuiTooltip: { styleOverrides: { tooltip: { fontSize: '0.8rem' } } },
    },
  };

  const final = definition.customize ? definition.customize(options, { mode, density, tokens: t }) : options;
  return createTheme(final);
}

/** The default look, for components rendered with no AppThemeProvider above them (tests). */
export const fallbackAppTheme = createAppTheme(getThemeDefinition(undefined), 'light', DENSITIES[DEFAULT_DENSITY]);
