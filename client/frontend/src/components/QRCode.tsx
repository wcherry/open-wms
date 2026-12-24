import React from 'react';
import qrcode from 'qrcode-generator';

interface QRCodeProps {
   uuid: string;
   /** What the code is, for screen readers: "Device registration code". Defaults to the value. */
   label?: string;
}

/** A QR code of `uuid`, as an image (for badges and device registration). */
const QRCode: React.FC<QRCodeProps> = ({ uuid, label }) => {
    const src = React.useMemo(() => {
        const qr = qrcode(0, 'L'); // the smallest size that fits the data, low error correction
        qr.addData(uuid);
        qr.make();
        return qr.createDataURL(4, 16);
    }, [uuid]);
    return <img src={src} alt={label ?? `QR code: ${uuid}`} />;
};

export default QRCode;
