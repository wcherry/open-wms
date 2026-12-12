import React, { useEffect } from 'react';
import qrcode from 'qrcode-generator';

interface QRCodeProps {
   uuid: string; 
}

const QRCode: React.FC<QRCodeProps> = ({uuid}) => {
    const typeNumber = 0; // the smallest size that fits the data
    const errorCorrectionLevel = 'L';
    const ref = React.useRef<HTMLDivElement>(null);
    
    useEffect(()=>{
        const qr = qrcode(typeNumber, errorCorrectionLevel);
        qr.addData(uuid);
        qr.make();
        if (ref.current) {
            ref.current.innerHTML = qr.createImgTag(4);
        }
    }, [uuid]);

  
    return (
        <div ref={ref} />            
    );
};

export default QRCode;