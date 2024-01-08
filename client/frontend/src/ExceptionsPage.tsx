import React, { useEffect, useState } from 'react';
import {FormControl, TextField} from '@material-ui/core';
import ExceptionsDetailsModal from './ExceptionDetailsModal';
import { BaseProps, Exception, Warehouse, ResolveAction} from './schema';
import { fetchAll, update } from './service';
import BasicTable from './components/BasicTable';
import WarehouseDropdown from './components/WarehouseDropdown';
import TimeFrameDropdown from './components/TimeFrameDropdown';
import Title from './components/Title';
import SearchBar from './components/SearchBar';


export default function ExceptionsPage(props : BaseProps) {
  const [selectedWarehouse, setSelectedWarehouse] = useState<number>(0);
  const [selectedTimeframe, setSelectedTimeframe] = useState<number>(0);
  const [exceptions, setExceptions] = useState<Exception[]>([]);
  const [showDetailsModal, setShowDetailsModal] = useState(false);
  const [selectedException, setSelectedException] = useState<Exception|null>(null);


  const getExceptions = async () => {
    console.log('Getting exceptions...', selectedWarehouse, selectedTimeframe);
    const exceptions = await fetchAll(`/api/exceptions?warehouseId=${selectedWarehouse}&timeframeId=${selectedTimeframe}`);
    setExceptions(exceptions);
  };

  useEffect(()=>{getExceptions()},
  [selectedWarehouse, selectedTimeframe])

  const resolveException = async (exception: Exception, resolveAction: ResolveAction) => {
    const response = await update('/api/exception', {exception, resolveAction: {actionId: resolveAction.actionId, refId: resolveAction.refId}})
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

  const headers = [
    { id: 'id', label: 'Id', minWidth: 100 },
    { id: 'status', label: 'Status', minWidth: 100 },
    { id: 'message', label: 'Message', minWidth: 100 },
    { id: 'timestamp', label: 'Timestamp', minWidth: 100, format: (v: any) => v.toLocaleString() },
  ]

  return (
      <div style={{ display: 'flex', flexDirection: 'column', width: "65%" }}>
        <ExceptionsDetailsModal value={selectedException} show={showDetailsModal} onSubmit={handleExceptionResolved} onCancel={handleCloseDetailsModal} setNotification={props.setNotification}/>
        <div style={{backgroundColor: 'white', padding:"8px", marginBottom: "8px", marginTop: "20px"}}>
          <Title>Exceptions</Title>
          <WarehouseDropdown onWarehouseChange={handleWarehouseChange}/>
          <TimeFrameDropdown onTimeFrameChange={handleTimeframeChange}/>
          <SearchBar />
          </div>
          <BasicTable headers={headers} rows={exceptions} onRowClick={handleEditException}/>
      </div>
  );
}
