import { FormControl, InputLabel, MenuItem, Select } from '@material-ui/core';
import React, { useState } from 'react';

interface TimeFrameDropdownProps {
    onTimeFrameChange?: (Warehouse: any) => void;
}

const ALL_WAREHOUSES = {id: 0, name: 'All'};

const TimeFrameDropdown: React.FC<TimeFrameDropdownProps> = ({onTimeFrameChange}) => {
    const [selectedTimeframe, setSelectedTimeframe] = useState<number>(0);

    const handleTimeFrameChange = (event: any) => {
        const id = event.target.value;
        setSelectedTimeframe(id);
        onTimeFrameChange && onTimeFrameChange(selectedTimeframe);
    }
    
    return (
      <FormControl style={{width: "25%", marginLeft: "24px"}}>
      <InputLabel id="demo-simple-time-label">Timeframe</InputLabel>
      <Select
        labelId="demo-simple-time-label"
        id="demo-time-select"
        value={selectedTimeframe}
        label="All"
        onChange={handleTimeFrameChange}
      >
                <MenuItem value={0}>All</MenuItem>
                <MenuItem value={1}>Last Day</MenuItem>
                <MenuItem value={2}>Current Shift</MenuItem>
                <MenuItem value={3}>Prior Shift</MenuItem>
      </Select>
    </FormControl>
);
};

export default TimeFrameDropdown;