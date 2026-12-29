import React, { useState } from 'react';
import Check from '@mui/icons-material/Check';
import { useQuery } from '@tanstack/react-query';
import { api } from './service';
import type { CompanyDto as Company } from './api-types';
import Page from './components/Page';
import CarrierUsersDialog from './CarrierUsersDialog';
import VendorReportEmailDialog from './VendorReportEmailDialog';
import { DataTable, PageHeader, SearchField, SelectField, type Column } from './ui';

type Row = Company & { isCarrier?: boolean; isVendor?: boolean; isCustomer?: boolean };

const TYPES = [
  { value: 'VENDOR', label: 'Vendors' },
  { value: 'CUSTOMER', label: 'Customers' },
  { value: 'CARRIER', label: 'Carriers' },
];

/** A yes shown as a tick, read as "yes" by a screen reader; a no is left blank. */
const yes = (v?: boolean) => (v ? <Check fontSize="small" titleAccess="yes" /> : null);

const columns: Column<Row>[] = [
  { id: 'name', header: 'Name', sortable: true },
  { id: 'isCarrier', header: 'Carrier', align: 'center', cell: (c) => yes(c.isCarrier) },
  { id: 'isVendor', header: 'Vendor', align: 'center', cell: (c) => yes(c.isVendor) },
  { id: 'isCustomer', header: 'Customer', align: 'center', cell: (c) => yes(c.isCustomer) },
  { id: 'city', header: 'City', sortable: true, sortValue: (c) => c.address?.city ?? null, cell: (c) => c.address?.city ?? '' },
  { id: 'state', header: 'State', sortable: true, sortValue: (c) => c.address?.state ?? null, cell: (c) => c.address?.state ?? '' },
];

/** Admin → Companies: vendors, customers and carriers. A carrier opens its portal users; a vendor, where its receipt reports go. */
export default function CompaniesPage() {
  const [type, setType] = useState<string | null>(null);
  const [search, setSearch] = useState('');
  const [carrier, setCarrier] = useState<Row | null>(null);
  const [vendor, setVendor] = useState<Row | null>(null);
  const companies = useQuery({ queryKey: ['companies', type ?? 'ALL'], queryFn: () => api<Row[]>('GET', `/api/companies?type=${type ?? 'ALL'}`) });

  const q = search.trim().toLowerCase();
  const rows = q ? companies.data?.filter((c) => c.name.toLowerCase().includes(q) || c.address?.city?.toLowerCase().includes(q)) : companies.data;

  return (
    <Page>
      <PageHeader title="Companies" subtitle="Open a carrier to manage its dock-booking portal users, or a vendor to say where its receipt reports go.">
        <SelectField label="Type" value={type} onChange={setType} none="All companies" options={TYPES} />
        <SearchField value={search} onChange={setSearch} placeholder="Name or city" />
      </PageHeader>
      <DataTable<Row>
        label="Companies"
        columns={columns}
        rows={rows}
        rowKey={(c) => c.id ?? c.name}
        loading={companies.isPending}
        error={companies.error}
        onRetry={() => companies.refetch()}
        empty={q ? `No company matches "${search.trim()}".` : 'No companies of this type yet.'}
        onRowClick={(c) => { if (c.isCarrier) setCarrier(c); else if (c.isVendor) setVendor(c); }}
        defaultSort={{ id: 'name', direction: 'asc' }}
        maxHeight="70vh"
      />
      {carrier && (
        <CarrierUsersDialog companyId={carrier.id!} companyName={carrier.name} freeHours={carrier.detentionFreeHours ?? 2}
          onClose={() => { setCarrier(null); void companies.refetch(); }} />
      )}
      {vendor && (
        <VendorReportEmailDialog companyId={vendor.id!} companyName={vendor.name} contactEmail={vendor.contactEmail} current={vendor.receivingReportEmail}
          onClose={(saved) => { setVendor(null); if (saved) void companies.refetch(); }} />
      )}
    </Page>
  );
}
