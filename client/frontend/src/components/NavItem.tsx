import React from 'react';
import { NavLink, NavLinkProps } from 'react-router-dom';

interface NavItemProps extends NavLinkProps {
    activeClassName: string;
}

const NavItem: React.FC<NavItemProps> = ({ activeClassName, ...props }) => {    
    // return <NavLink {...props} className={({isActive}) => activeClassName} />;

    return <NavLink {...props} />;

};

export default NavItem;


// 209-535-8589