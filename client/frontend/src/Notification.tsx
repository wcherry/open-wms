import React, { useEffect, useState } from 'react';
import { Snackbar } from '@mui/material';

/**
 * Shows `message` for a few seconds. `showNotification` changes each time a message is sent,
 * so the same message can be shown twice in a row.
 */
function Notification({ message, showNotification }: { message: string, showNotification: number | boolean }) {
  const [open, setOpen] = useState(false);

  useEffect(() => {
    setOpen(message != null && message.trim().length > 0);
  }, [message, showNotification]);

  return (
    <Snackbar
      open={open}
      message={message}
      autoHideDuration={8000}
      onClose={() => setOpen(false)}
      anchorOrigin={{ vertical: 'top', horizontal: 'right' }}
    />
  );
}

export default Notification;
