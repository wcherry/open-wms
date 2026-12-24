import React, { useEffect } from 'react';
import { useBarcode } from '@createnextapp/react-barcode';
import { useAppTheme } from '../theme';

interface BarCodeProps {
   uuid: string; 
}

const BarCode: React.FC<BarCodeProps> = ({uuid}) => {
    const { paper } = useAppTheme().tokens;
    const {inputRef} = useBarcode({
        value: uuid,
        options: {
            background: paper.background,
            lineColor: paper.text,
            height: 50,
        }
    });
  
    return (
        <svg ref={inputRef} role="img" aria-label={`Barcode: ${uuid}`} />
    );
};

export default BarCode;