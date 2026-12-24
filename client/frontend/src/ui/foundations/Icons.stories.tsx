import React from 'react';
import type { Meta, StoryObj } from '@storybook/react-vite';
import { Table, TableBody, TableCell, TableHead, TableRow } from '@mui/material';
import {
  Add, Block, BookmarkAdd, CalendarMonth, CenterFocusStrong, Check, ChevronLeft, ChevronRight, CloudUpload, ContentCopy,
  DarkMode, Delete, DirectionsWalk, Download, Edit, Inventory2, LightMode, LockOpen, LockReset, Logout, ManageAccounts,
  Menu, Notifications, Pause, PersonAdd, PhotoCamera, PlayArrow, Print, Publish, Redo, ReportProblem, RotateRight, Save,
  Search, ThreeSixty, Tune, Undo, Upload,
} from '@mui/icons-material';

/**
 * The MUI icons the app uses, and what each one means. One icon, one meaning (ui-ux-standards.md
 * §4): pick from this list first, and add a row when a new one is needed. An icon on its own
 * needs a tooltip and an `aria-label`.
 */
const meta: Meta = { title: 'Foundations/Icons' };
export default meta;

const ICONS: [React.ElementType, string, string][] = [
  [Add, 'Add', 'Add a row or a record'],
  [Edit, 'Edit', 'Change a record'],
  [Save, 'Save', 'Save a draft or a setting'],
  [Delete, 'Delete', 'Delete or remove (always confirmed)'],
  [Block, 'Block', 'Disable, refuse or void'],
  [Check, 'Check', 'Confirm or accept a row'],
  [Undo, 'Undo', 'Undo the last change'],
  [Redo, 'Redo', 'Redo'],
  [Download, 'Download', 'Download CSV or a file'],
  [Upload, 'Upload', 'Import a file'],
  [CloudUpload, 'CloudUpload', 'Upload a photo or a document'],
  [Publish, 'Publish', 'Publish a layout version'],
  [Print, 'Print', 'Print labels, badges or a manifest'],
  [ContentCopy, 'ContentCopy', 'Copy a code or a key'],
  [Search, 'Search', 'Search'],
  [Tune, 'Tune', 'Filters and options'],
  [ChevronLeft, 'ChevronLeft', 'The previous day or page'],
  [ChevronRight, 'ChevronRight', 'The next day or page'],
  [CalendarMonth, 'CalendarMonth', 'Pick a date, or the schedule'],
  [PlayArrow, 'PlayArrow', 'Start or resume'],
  [Pause, 'Pause', 'Pause'],
  [RotateRight, 'RotateRight', 'Rotate an object on the plan'],
  [ThreeSixty, 'ThreeSixty', 'The 3D view'],
  [CenterFocusStrong, 'CenterFocusStrong', 'Fit the plan to the screen'],
  [DirectionsWalk, 'DirectionsWalk', 'Walk through the 3D view, or a pick route'],
  [Inventory2, 'Inventory2', 'Stock and inventory'],
  [ReportProblem, 'ReportProblem', 'An exception or a problem'],
  [Notifications, 'Notifications', 'Notifications'],
  [PhotoCamera, 'PhotoCamera', 'Take or show a photo'],
  [BookmarkAdd, 'BookmarkAdd', 'Save as a template'],
  [PersonAdd, 'PersonAdd', 'Invite or add a person'],
  [ManageAccounts, 'ManageAccounts', 'Account settings'],
  [LockReset, 'LockReset', 'Reset a password or a PIN'],
  [LockOpen, 'LockOpen', 'Unlock or release'],
  [Logout, 'Logout', 'Sign out'],
  [Menu, 'Menu', 'Open the menu'],
  [LightMode, 'LightMode', 'Light mode'],
  [DarkMode, 'DarkMode', 'Dark mode'],
];

export const Meanings: StoryObj = {
  render: () => (
    <Table size="small" aria-label="Icons and their meanings">
      <TableHead>
        <TableRow>
          <TableCell>Icon</TableCell>
          <TableCell>Name</TableCell>
          <TableCell>Means</TableCell>
        </TableRow>
      </TableHead>
      <TableBody>
        {ICONS.map(([Icon, name, means]) => (
          <TableRow key={name}>
            <TableCell><Icon aria-hidden /></TableCell>
            <TableCell component="th" scope="row" sx={{ fontFamily: 'monospace' }}>{name}</TableCell>
            <TableCell>{means}</TableCell>
          </TableRow>
        ))}
      </TableBody>
    </Table>
  ),
};
