export type AuthUser = {
    username: string,
    emailAddress : string,
}

export type Warehouse = {
    id: number;
    name: string;
    active: boolean;
};

export type Company = {
    id: number;
    name: string;
    active: boolean;
};

export type User = {
    id?: number;
    name: string;
    active: boolean;
    companies?: string;
};


export type Permission = {
    id: number;
    name: string;
    active: boolean;
};  

export type Role = {
    id: number;
    name: string;
    active: boolean;
  };

export type Load = {
    id: number,    
    type: string,
    status: string,
    warehouseId?: number,
    customerAddressId?: number,
    dock: string,
    referenceNumber: string,
    expectedDelivery: Date,
    actualDelivery: Date,
    numberOfPallets: number,
    //METADATA
    createdAt: Date,
    updatedAt: Date,
    createdBy?: number,
    updatedBy?: number,
    active?: boolean,
  };

  export type Exception = {
    id: number,
    status: string,
    message: string,
    warehouse_id: number,
    level: number,
    code: number,
    refId: number,
    timestamp: Date,
    updated_at: Date,
    created_by: number,
    updated_by: number,
    active: boolean,
  }

  export type Inventory = {
    id: number,
    lotId: number,
    itemId: number,
    warehouseId?: number,
    itemCode: number,
    itemBestByDate: Date,
    itemQty: number,
    numOfLots: number,
    bestByDate: Date,
    scanCode: string,
    palletId: number,
    shelfSpaceId?: number,
    preferedWarehouseId?: number,
    sku: string,
    name: string,
    defaultUom?: string,
    safetyStockQty?: number,
    safteyStockReorderQty?: number,
    preferedVendorId?: number,
    defaultUomWeight?: number,
    defaultUomHeight?: number,
    defaultUomWidth?: number,
    defaultUomDepth?: number, 
    tempertureMax?: number, 
    tempertureMin?: number,
    imageId?: string,
}

export type Lot = {
  id: number,
  lotId: number,
  itemId: number,
  warehouseId?: number,
  itemCode: number,
  itemBestByDate: Date,
  itemQty: number,
  numOfLots: number,
  bestByDate: Date,
  scanCode: string,
  palletId: number,
  shelfSpaceId?: number,
  preferedWarehouseId?: number,
  sku: string,
  name: string,
  defaultUom?: string,
  safetyStockQty?: number,
  safteyStockReorderQty?: number,
  preferedVendorId?: number,
  defaultUomWeight?: number,
  defaultUomHeight?: number,
  defaultUomWidth?: number,
  defaultUomDepth?: number, 
  tempertureMax?: number, 
  tempertureMin?: number,
  imageId?: string,
}



export type ResolveAction = {
  text: string,
  actionId: number,
  refId: number,
}
  
export interface BaseProps {
    setNotification: (notification: string) => void; 
}