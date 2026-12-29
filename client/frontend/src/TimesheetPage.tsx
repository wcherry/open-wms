import React, { useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import type { TimesheetDto as Timesheet } from './api-types';
import { api } from './service';
import Page from './components/Page';
import { addDays, localToday } from './zonedTime';
import { localeSettings } from './locale';
import { DataTable, DateField, PageHeader, formatDay, formatNumber, type Column } from './ui';

/** The Monday of a day's week (YYYY-MM-DD in, YYYY-MM-DD out). */
function mondayOf(day: string): string {
  const [y, m, d] = day.split('-').map(Number);
  const weekday = new Date(Date.UTC(y, m - 1, d)).getUTCDay();
  return addDays(day, weekday === 0 ? -6 : 1 - weekday);
}

const hours = (h: number | null | undefined) => (h ? formatNumber(h, { maximumFractionDigits: 2 }) : '');

/** Workforce → Timesheets: each worker's hours by day for one week, Monday to Sunday. */
export default function TimesheetPage() {
  const [week, setWeek] = useState(() => mondayOf(localToday(localeSettings().timeZone)));
  const sheets = useQuery({
    queryKey: ['timesheets', week],
    queryFn: () => api<Timesheet[]>('GET', `/api/workers/timeclocks?startWeek=${week}`),
  });

  const columns: Column<Timesheet>[] = [
    { id: 'fullName', header: 'Worker', sortable: true, cell: (t) => t.fullName || t.username },
    { id: 'username', header: 'Username', sortable: true },
    { id: 'normalTimeWorked', header: 'Normal', unit: 'h', numeric: true, sortable: true, cell: (t) => hours(t.normalTimeWorked / 60) },
    { id: 'overtimeWorked', header: 'Overtime', unit: 'h', numeric: true, sortable: true, cell: (t) => hours(t.overtimeWorked / 60) },
    ...[0, 1, 2, 3, 4, 5, 6].map((i): Column<Timesheet> => ({
      id: `day${i}`,
      header: formatDay(addDays(week, i), { weekday: 'short', day: 'numeric' }),
      numeric: true,
      cell: (t) => hours((t.days[i] as { totalTimeHours?: number } | undefined)?.totalTimeHours),
    })),
  ];

  return (
    <Page>
      <PageHeader title="Timesheet" subtitle={`Week of ${formatDay(week)}`}>
        <DateField label="Week of" value={week} onChange={(d) => d && setWeek(mondayOf(d))} />
      </PageHeader>
      <DataTable<Timesheet>
        label="Hours worked"
        columns={columns}
        rows={sheets.data}
        rowKey={(t) => t.userId}
        loading={sheets.isPending}
        error={sheets.error}
        onRetry={() => sheets.refetch()}
        empty="Nobody clocked in this week."
        defaultSort={{ id: 'fullName', direction: 'asc' }}
      />
    </Page>
  );
}
