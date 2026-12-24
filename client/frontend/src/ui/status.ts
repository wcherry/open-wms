/**
 * What each status means, as a tone (ui-ux-standards.md §4): one status has one tone on every
 * page. StatusChip, the dock schedule and the maps read this; no page keeps its own colour map.
 *
 * A status the server adds and nobody mapped shows as neutral, and status.test.ts fails until
 * it is listed here.
 */
import type { StatusTone } from '../theme';

const TONES: Record<string, StatusTone> = {
  // Not started, inactive, or stopped on purpose
  NEW: 'neutral', DRAFT: 'neutral', PLANNED: 'neutral', PROPOSED: 'neutral', SCHEDULED: 'neutral', EXPECTED: 'neutral',
  NONE: 'neutral', EMPTY: 'neutral', CANCELLED: 'neutral', REJECTED: 'neutral', ARCHIVED: 'neutral', DISCARDED: 'neutral',
  VOIDED: 'neutral', CLOSED: 'neutral', INACTIVE: 'neutral', SCRAPPED: 'neutral', RETURNED: 'neutral', EXPIRED: 'neutral',
  RETURNED_TO_VENDOR: 'neutral', WRITTEN_OFF: 'neutral',
  // Ready, or waiting on someone
  RELEASED: 'info', ACCEPTED: 'info', BOOKED: 'info', ALLOCATED: 'info', OPEN: 'info', ASSIGNED: 'info', PENDING: 'info',
  PENDING_APPROVAL: 'info', IN_TRANSIT: 'info', INCOMING: 'info', ACKNOWLEDGED: 'info', LABELED: 'info', COUNTED: 'info', NOTIFIED: 'info',
  // Being worked now
  PICKING: 'progress', PICKED: 'progress', PACKED: 'progress', PARTIALLY_SHIPPED: 'progress', IN_PROGRESS: 'progress',
  TASKED: 'progress', CHECKED_IN: 'progress', ARRIVED: 'progress', AT_DOCK: 'progress', UNLOADING: 'progress',
  LOADING: 'progress', BUILDING: 'progress', PARTIAL: 'progress', PARTIALLY_RECEIVED: 'progress', RECOVERING: 'progress',
  // Finished as intended
  DONE: 'success', SHIPPED: 'success', RECEIVED: 'success', APPLIED: 'success', COMPLETED: 'success', PUBLISHED: 'success',
  RESOLVED: 'success', POSTED: 'success', STORED: 'success', SENT: 'success', ACTIVE: 'success', IN_STOCK: 'success',
  LOADED: 'success', RECOVERED: 'success', GOOD: 'success',
  // Needs attention, not yet wrong
  SHORT: 'warning', SKIPPED: 'warning', EXPIRING: 'warning', TO_NOTIFY: 'warning', WARNING: 'warning',
  // Failed, blocked or wrong
  PASS: 'success', FAIL: 'danger', BAD: 'danger', FAILED: 'danger', ON_HOLD: 'danger', HELD: 'danger', NO_SHOW: 'danger', OVERDUE: 'danger', DISCREPANCY: 'danger',
};

/** Where a status means something else in one domain: an open exception needs attention, an open task is just ready. */
const BY_KIND: Record<string, Record<string, StatusTone>> = {
  exception: { NEW: 'warning', OPEN: 'warning', ACKNOWLEDGED: 'progress' },
  maintenance: { OPEN: 'warning', ASSIGNED: 'progress' },
  /** An active hold blocks stock: it needs attention until it's released. */
  hold: { ACTIVE: 'warning' },
  layout: { DRAFT: 'warning' },
};

export type StatusKind = keyof typeof BY_KIND | 'order' | 'wave' | 'task' | 'load' | 'appointment' | 'trailer' | 'slotting' | 'count' | 'receipt';

/** The tone of a status, in a domain where that changes it. */
export function toneOf(status: string | null | undefined, kind?: StatusKind): StatusTone {
  if (!status) return 'neutral';
  return (kind ? BY_KIND[kind]?.[status] : undefined) ?? TONES[status] ?? 'neutral';
}

/** Every status with a tone (for the coverage test and the Foundations page). */
export function knownStatuses(): string[] {
  return Object.keys(TONES);
}

export function tonesByStatus(): Record<string, StatusTone> {
  return { ...TONES };
}
