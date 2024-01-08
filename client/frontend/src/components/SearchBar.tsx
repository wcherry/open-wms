import React from 'react';
import { TextField } from '@mui/material';

const SearchBar: React.FC = () => {
    return (
        <TextField style={{marginLeft: "24px", width: "max-content"}}
            label="Search"
            variant="standard"
            size="small"
            // Add any additional props or event handlers as needed
        />
    );
};

export default SearchBar;
