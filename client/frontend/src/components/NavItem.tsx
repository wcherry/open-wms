import React from 'react';
import { NavLink, NavLinkProps } from 'react-router';

const NavItem: React.FC<NavLinkProps> = (props) => {
    return <NavLink {...props} />;
};

export default NavItem;
