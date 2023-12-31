import React, { useState, useEffect } from 'react';
import {Button, Dialog, DialogTitle, DialogContent, DialogActions} from '@material-ui/core';
import { makeStyles } from '@material-ui/core/styles'; 
import { BaseProps, Exception, ResolveAction } from './schema';
import { fetchAll } from './service';

const useStyles = makeStyles((theme) => ({ 
  root: { 
    textAlign: "center", 
    marginTop: "50px"
  }, 
  btns:{ 
      '& > *': { 
      margin: theme.spacing(1), 
    }, 
      marginTop: "40px"
  } 
})); 

interface ExceptionsDetailsModalProps extends BaseProps {
  value : Exception | null;
  onSubmit: Function;
  onCancel?: Function;
  show: boolean;
}

export default function ExceptionsDetailsModal({
  value,
  onSubmit,
  onCancel,
  show,
}: ExceptionsDetailsModalProps) {
  const classes = useStyles(); 
  const [visible, setVisible] = useState(show);
  const [resolveActions, setResolveActions] = useState<ResolveAction[]>([]);
  const [selectedActionIndex, setSelectedActionIndex] = useState<number>(-1);

  const getResolveActions = async () => {
    if(value){
      const actions = await fetchAll(`/api/exception/${value.id}/actions`);
      setResolveActions(actions);
    }
  };

  useEffect(() => {
    setSelectedActionIndex(-1);
    getResolveActions();
    setVisible(show);
  }, [show, value]);

  const handleSave = () => {
    setVisible(false);
    onSubmit(resolveActions[selectedActionIndex]);
  };

  const handleClose = () => {
    setVisible(false);
    onCancel == null || onCancel();
  };

  const handleActionSelected = (index: number) => {
    setSelectedActionIndex(index);
  }

  return (
    <Dialog open={visible}>
      <DialogTitle>Resolve Exception</DialogTitle>
      <DialogContent dividers>
      <div><span>Description</span><span>{value?.message}</span></div>
      <br/>
      {resolveActions.map((it, index) =>
      <Button key={it.actionId} variant='outlined' style={{width: "100%"}} color={selectedActionIndex===index? 'primary' : 'inherit'} onClick={() =>handleActionSelected(index)}>{it.text}</Button>
      )}
      </DialogContent>
      <DialogActions>
        <Button variant="contained" color="primary" onClick={handleClose}>Close</Button>
        <Button variant="contained" onClick={handleSave} disabled={selectedActionIndex<0}>Resolve</Button>
      </DialogActions>
    </Dialog>
  )
}
