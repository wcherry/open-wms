import React, { ReactNode } from 'react';

type TitleProps = {
    children: ReactNode;
};

const Title: React.FC<TitleProps> = ({ children }) => {
    return (
        <div style={{ fontSize: "40px", fontWeight: "800", textAlign: "center", backgroundColor: "#EEEEFF"}}>{children}</div>
    );
};

export default Title;