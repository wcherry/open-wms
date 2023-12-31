import React, { useState, useEffect } from 'react';

function Notification({ message, showNotification }: { message: string, showNotification: boolean }) {
  const [shouldShow, setShouldShow] = useState(showNotification);
  const [displayMessage, setDisplayMessage] = useState(message);

  useEffect(() => {
    const show = message != null && message.trim().length > 0;
    setShouldShow(show);
    setDisplayMessage(message);
    if (show) {
      setTimeout(() => setShouldShow(false), 9000);
    }
    setShouldShow(false)
  }, [message, showNotification]);

  const top = shouldShow ? '20px' : '-400px';

  return (
    <div
      style={{
        position: 'absolute',
        right: '20px',
        top: top,
        backgroundColor: 'orange',
        height: '40px',
        width: '280px',
        padding: '8px',
      }}
    >
      {displayMessage}
    </div>
  );
}

export default Notification;
