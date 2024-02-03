import React, { useEffect, useState } from 'react';
import BasicTable from './components/BasicTable';
import { fetchAll } from './service';
import { BaseProps, Company } from './schema';
import PanelBar from './components/PanelBar';
import FormControl from '@material-ui/core/FormControl';
import InputLabel from '@material-ui/core/InputLabel';
import Select from '@material-ui/core/Select';
import MenuItem from '@material-ui/core/MenuItem';
import SearchBar from './components/SearchBar';
import { CheckBoxOutlineBlank } from '@mui/icons-material';
import { CheckBoxOutlined } from '@mui/icons-material';

export default function  CompaniesPage(props: BaseProps) {
    const [companies, setCompanies] = useState([]);
    const [selectedType, setSelectedType] = useState<string>('ALL');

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
        <div style={{ display: 'flex', flexDirection: 'column', width: "65%" }}>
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
            <BasicTable headers={headers} data={companies.map((it: Company) => {return {...it, ...it.address}})} />
        </div>
    );
};
