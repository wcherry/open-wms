import React from 'react';

type SpacerProps = {
    width? :number|string;
    height? :number|string;
};

const Spacer: React.FC<SpacerProps> = ({ width, height}) => {
    const spacerStyle: React.CSSProperties = {
        width: width || undefined,
        height: height || undefined,
    };

    return <div style={spacerStyle} />;
};

export default Spacer;
