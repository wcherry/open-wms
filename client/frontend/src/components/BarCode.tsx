import React, { useEffect } from 'react';
import { useBarcode } from '@createnextapp/react-barcode';

interface BarCodeProps {
   uuid: string; 
}

const BarCode: React.FC<BarCodeProps> = ({uuid}) => {
    const {inputRef} = useBarcode({
        value: uuid,
        options: {
            background: '#ccffff',
            height: 50,
        }
    });
  
    return (
        <svg ref={inputRef} />
    );
};

export default BarCode;