import React, { useEffect, useState } from 'react';
import BasicTable from './components/BasicTable';
import { fetchAll } from './service';
import { BaseProps, Company } from './schema';
import PanelBar from './components/PanelBar';
import FormControl from '@mui/material/FormControl';
import InputLabel from '@mui/material/InputLabel';
import Select from '@mui/material/Select';
import MenuItem from '@mui/material/MenuItem';
import SearchBar from './components/SearchBar';
import { CheckBoxOutlineBlank } from '@mui/icons-material';
import { CheckBoxOutlined } from '@mui/icons-material';
import Page from './components/Page';
import CarrierUsersDialog from './CarrierUsersDialog';
import VendorReportEmailDialog from './VendorReportEmailDialog';
import Typography from '@mui/material/Typography';

export default function  CompaniesPage(props: BaseProps) {
    const [companies, setCompanies] = useState([]);
    const [selectedType, setSelectedType] = useState<string>('ALL');
    const [carrier, setCarrier] = useState<{ id: number; name: string; detentionFreeHours?: number | null } | null>(null);
    type VendorRow = { id: number; name: string; contactEmail?: string | null; receivingReportEmail?: string | null; detentionFreeHours?: number | null };
    const [vendor, setVendor] = useState<VendorRow | null>(null);

    const formatBoolean = (it: boolean) => {
        return it?<CheckBoxOutlined /> : <CheckBoxOutlineBlank />;
    }

    const headers = [ {id: 'id', label: 'ID'}, {id: 'isCarrier', label: 'Carrier', format: (it: boolean) => formatBoolean(it)}, {id: 'isVendor', label: 'Vendor', format: (it: boolean) => formatBoolean(it)}, {id: 'isCustomer', label: 'Customer', format: (it: boolean) => formatBoolean(it)}, {id: 'name', label: 'Name'}, {id: 'city', label: 'City'}, {id: 'state', label: 'State'}, ]

    useEffect(() => {
        fetchCompanies();
    }, [selectedType]);

    const fetchCompanies = async () => {
        const companies = await fetchAll(`/api/companies?type=${selectedType}`);
        setCompanies(companies);
    };

    const handleTypeChange = (event: any) => {
        setSelectedType(() => event.target.value);
    } 

    return (
        <Page>
        {/* <ExceptionsDetailsModal value={selectedException} show={showDetailsModal} onSubmit={handleExceptionResolved} onCancel={handleCloseDetailsModal} setNotification={props.setNotification}/> */}
        <PanelBar title="Companies">
          <FormControl style={{width: "10%", marginLeft: "24px"}}>
            <InputLabel id="demo-simple-select-label">Status</InputLabel>
            <Select
              labelId="demo-simple-select-label"
              id="demo-simple-select"
              value={selectedType}
              label="Both"
              onChange={(event: any) => handleTypeChange(event)}>
              <MenuItem key={'ALL'} value={'ALL'}>All</MenuItem>
              <MenuItem key={'VENDOR'} value={'VENDOR'}>Vendors</MenuItem>
              <MenuItem key={'CUSTOMER'} value={'CUSTOMER'}>Customers</MenuItem>
              <MenuItem key={'CARRIER'} value={'CARRIER'}>Carriers</MenuItem>
            </Select>
          </FormControl>
          <SearchBar />
          </PanelBar>
            <Typography variant="body2" color="text.secondary" sx={{ mx: 3, mb: 1 }}>Click a carrier to manage its dock-booking portal users, or a vendor to say where its receipt reports go.</Typography>
            <BasicTable headers={headers} data={companies.map((it: Company) => {return {...it, ...it.address}})}
              onRowClick={(row: VendorRow & { isCarrier?: boolean; isVendor?: boolean }) => { if (row.isCarrier) setCarrier(row); else if (row.isVendor) setVendor(row); }} />
            {carrier && <CarrierUsersDialog companyId={carrier.id} companyName={carrier.name} freeHours={carrier.detentionFreeHours ?? 2}
              onClose={() => { setCarrier(null); fetchCompanies(); }} />}
            {vendor && (
              <VendorReportEmailDialog companyId={vendor.id} companyName={vendor.name} contactEmail={vendor.contactEmail} current={vendor.receivingReportEmail}
                onClose={(saved) => { setVendor(null); if (saved) fetchCompanies(); }} />
            )}
        </Page>
    );
};
