import React, { useEffect, useState } from 'react';
import {FormControl, InputLabel, MenuItem, Select, TextField} from '@material-ui/core';
import ExceptionsDetailsModal from './ExceptionDetailsModal';
import { BaseProps, Exception, Warehouse, ResolveAction} from './schema';
import { fetchAll, update } from './service';
import BasicTable from './components/BasicTable';
import WarehouseDropdown from './components/WarehouseDropdown';
import TimeFrameDropdown from './components/TimeFrameDropdown';
import Title from './components/Title';
import SearchBar from './components/SearchBar';
import PanelBar from './components/PanelBar';
import { formatShortDateTime } from './helper';


export default function ExceptionsPage(props : BaseProps) {
  const [loading, setLoading] = useState<boolean>(true);
  const [selectedWarehouse, setSelectedWarehouse] = useState<number>(0);
  const [selectedTimeframe, setSelectedTimeframe] = useState<number>(0);
  const [selectedType, setSelectedType] = useState<string>('ALL');
  const [exceptions, setExceptions] = useState<Exception[]>([]);
  const [showDetailsModal, setShowDetailsModal] = useState(false);
  const [selectedException, setSelectedException] = useState<Exception|null>(null);


  const getExceptions = async () => {
    setLoading(true);
    console.log('Getting exceptions...', selectedWarehouse, selectedTimeframe);
    const exceptions = await fetchAll(`/api/exceptions?warehouseId=${selectedWarehouse}&timeframeId=${selectedTimeframe}&status=${selectedType}`);
    setExceptions(exceptions);
    setLoading(false);
  };

  useEffect(()=>{
    handleRefreshData();
  }, [selectedWarehouse, selectedTimeframe, selectedType]);

  const resolveException = async (exception: Exception, resolveAction: ResolveAction) => {
    const response = await update(`/api/exception/${exception.id}`, 
      {actionId: resolveAction.actionId,
        refId: resolveAction.refId,
        note: resolveAction.note,
      });
    if(response.status == 'OK') props.setNotification('Successfully resolved exception');
  };

  useEffect(() => {
    console.log('Loading...');
    getExceptions();
  }, []);

  const handleExceptionResolved = async (action: ResolveAction) => {
    setShowDetailsModal(false);
    if(selectedException){
      await resolveException(selectedException, action);
      await getExceptions();
    } else {
      props.setNotification('Unable to resolve exception, please refresh page and try again');
    }
  };

  const handleEditException = (ex: any) => {
    console.log('Edit exception', ex);
    setSelectedException(ex);
    setShowDetailsModal(true);
  };

  const handleCloseDetailsModal = () => {
    setShowDetailsModal(false);
  };

  const handleWarehouseChange = (warehouse: Warehouse) => {
    setSelectedWarehouse(() => warehouse.id);
  }

  const handleTimeframeChange = (event: any) => {
    setSelectedTimeframe(event.target.value);
  }

  const handleTypeChange = (event: any) => {
    setSelectedType(() => event.target.value);
  }

  const handleRefreshData = async () => {
    setLoading(true);
    getExceptions();
    setLoading(false);
  }

  const headers = [
    { id: 'id', label: 'Id', minWidth: 100 },
    { id: 'status', label: 'Status', minWidth: 100 },
    { id: 'message', label: 'Message', minWidth: 100 },
    { id: 'timestamp', label: 'Timestamp', minWidth: 100, format: (v: any) => formatShortDateTime(v) },
  ]

  return (
      <div style={{ display: 'flex', flexDirection: 'column', width: "65%" }}>
        <ExceptionsDetailsModal value={selectedException} show={showDetailsModal} onSubmit={handleExceptionResolved} onCancel={handleCloseDetailsModal} setNotification={props.setNotification}/>
        <PanelBar title="Exceptions">
          <WarehouseDropdown onWarehouseChange={handleWarehouseChange}/>
          <FormControl style={{width: "10%", marginLeft: "24px"}}>
            <InputLabel id="demo-simple-select-label">Status</InputLabel>
            <Select
              labelId="demo-simple-select-label"
              id="demo-simple-select"
              value={selectedType}
              label="Both"
              onChange={(event: any) => handleTypeChange(event)}>
              <MenuItem key={'ALL'} value={'ALL'}>Both</MenuItem>
              <MenuItem key={'NEW'} value={'NEW'}>New</MenuItem>
              <MenuItem key={'RESOLVED'} value={'RESOLVED'}>Resolved</MenuItem>
            </Select>
          </FormControl>
          <TimeFrameDropdown onTimeFrameChange={handleTimeframeChange}/>
          <SearchBar />
          </PanelBar>
          <BasicTable headers={headers} data={exceptions} onRowClick={handleEditException} loading={loading} refreshData={handleRefreshData} />
      </div>
  );
}
