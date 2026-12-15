import React from 'react';
import { Box, IconButton, Popover, ToggleButton, ToggleButtonGroup, Tooltip, Typography } from '@mui/material';
import { BrightnessAuto, DarkMode, LightMode, Tune } from '@mui/icons-material';
import { DENSITIES, DENSITY_IDS, THEMES, useAppearance, useHasAppearance, type ColorModePreference, type DensityId } from './theme';

const MODES: { id: ColorModePreference; label: string; icon: React.ReactNode }[] = [
  { id: 'light', label: 'Light', icon: <LightMode fontSize="small" /> },
  { id: 'dark', label: 'Dark', icon: <DarkMode fontSize="small" /> },
  { id: 'system', label: 'System', icon: <BrightnessAuto fontSize="small" /> },
];

function Group({ label, children }: { label: string; children: React.ReactNode }) {
  const id = `appearance-${label.toLowerCase()}`;
  return (
    <Box sx={{ display: 'flex', flexDirection: 'column', gap: 0.75 }}>
      <Typography id={id} variant="caption" sx={{ fontWeight: 700, color: 'text.secondary', textTransform: 'uppercase', letterSpacing: '0.05em' }}>{label}</Typography>
      {React.isValidElement(children) ? React.cloneElement(children as React.ReactElement<{ 'aria-labelledby'?: string }>, { 'aria-labelledby': id }) : children}
    </Box>
  );
}

/** Theme, colour mode and density choices: in the top bar's popover and on the account settings page. */
export function AppearanceControls({ width = 320 }: { width?: number | string }) {
  const { settings, update } = useAppearance();
  return (
    <Box sx={{ display: 'flex', flexDirection: 'column', gap: 2, p: 2, width, maxWidth: '100%', boxSizing: 'border-box' }}>
      {THEMES.length > 1 && (
        <Group label="Theme">
          <ToggleButtonGroup exclusive fullWidth value={settings.themeId} onChange={(_, v) => v && update({ themeId: v })}>
            {THEMES.map((t) => <ToggleButton key={t.id} value={t.id} title={t.description}>{t.label}</ToggleButton>)}
          </ToggleButtonGroup>
        </Group>
      )}
      <Group label="Colour">
        <ToggleButtonGroup exclusive fullWidth value={settings.colorMode} onChange={(_, v) => v && update({ colorMode: v })}>
          {MODES.map((m) => <ToggleButton key={m.id} value={m.id} sx={{ gap: 0.75 }}>{m.icon}{m.label}</ToggleButton>)}
        </ToggleButtonGroup>
      </Group>
      <Group label="Density">
        <ToggleButtonGroup exclusive fullWidth value={settings.density} onChange={(_, v: DensityId | null) => v && update({ density: v })}>
          {DENSITY_IDS.map((id) => <ToggleButton key={id} value={id}>{DENSITIES[id].label}</ToggleButton>)}
        </ToggleButtonGroup>
      </Group>
    </Box>
  );
}

/** Theme, colour mode and density: a button for the top bar with the choices in a popover. */
export default function AppearanceMenu({ color }: { color?: string }) {
  const hasAppearance = useHasAppearance();
  const [anchor, setAnchor] = React.useState<HTMLElement | null>(null);
  if (!hasAppearance) return null;
  return (
    <>
      <Tooltip title="Appearance">
        <IconButton aria-label="Appearance" onClick={(e) => setAnchor(e.currentTarget)} sx={{ color, width: 44, height: 44 }}>
          <Tune />
        </IconButton>
      </Tooltip>
      <Popover
        open={anchor !== null}
        anchorEl={anchor}
        onClose={() => setAnchor(null)}
        anchorOrigin={{ vertical: 'bottom', horizontal: 'right' }}
        transformOrigin={{ vertical: 'top', horizontal: 'right' }}
      >
        <AppearanceControls />
      </Popover>
    </>
  );
}
