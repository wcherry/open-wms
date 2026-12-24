import React, { useEffect, useState } from 'react';
import { TextField } from '@mui/material';
import { api } from './service';
import { FormDialog } from './ui';

interface WarehouseCreateModalProps {
  open: boolean;
  onClose: () => void;
  /** Called with the new warehouse's id. */
  onCreated: (id: number) => void;
}

/** Name a new warehouse; its page opens next, to add its locations and docks. */
export default function WarehouseCreateModal({ open, onClose, onCreated }: WarehouseCreateModalProps) {
  const [name, setName] = useState('');
  useEffect(() => { if (open) setName(''); }, [open]);
  const tooShort = name.trim().length < 3;

  return (
    <FormDialog open={open} onClose={onClose} title="New warehouse" submitLabel="Create warehouse" submitDisabled={tooShort}
      onSubmit={async () => { const { id } = await api<{ id: number }>('POST', '/api/warehouses', { name: name.trim() }); onCreated(id); }}>
      <TextField label="Name" value={name} onChange={(e) => setName(e.target.value)} required fullWidth
        helperText="At least 3 characters: the name people see in every list." />
    </FormDialog>
  );
}
