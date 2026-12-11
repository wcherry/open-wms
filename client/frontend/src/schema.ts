export interface BaseProps {
  setNotification: (notification: string) => void; 
}

export type AuthUser = {
    id: number,
    username: string,
    emailAddress : string,
    firstName : string,
    lastName : string,
}

export type Warehouse = {
    id: number;
    name: string;
    active: boolean;
    address?: Address;
    storage?: Storage[];
};

export type Worker = {
  id?: number;
  userId: number;
  username?: string;
  password?: string;
  firstName: string;
  lastName: string;
  emailAddress: string;
  phoneNumber?: string;
  addressId?: number;
  badgeCode?: string;
  badgePin?: string;
  defaultShiftNumber: number;     // TODO: add shift table, FORNOW: 1 = 8am-4pm, 2 = 4pm-12am, 3 = 12am-8am
  defaultWarehouseId: number;
  defaultRole: string;   // TODO: add role table, FORNOW: admin, manager, loader, etc
  skills: string;         // TODO: add skill table, FORNOW: forklift, pallet jack, etc
  createdAt?: Date; 
  updatedAt?: Date;
  createdBy?: number;
  updatedBy?: number;
  active?: boolean;
};

export type WorkerSummary = {
  id?: number;
  username: string;
  password?: string;
  firstName: string;
  lastName: string;
  emailAddress: string;
  phoneNumber?: string;
  addressId?: number;
  defaultShiftNumber: number;     // TODO: add shift table, FORNOW: 1 = 8am-4pm, 2 = 4pm-12am, 3 = 12am-8am
  shift: string;                  // TODO: add shift table, FORNOW: 1 = 8am-4pm, 2 = 4pm-12am, 3 = 12am-8am
  defaultWarehouseId: number;
  badgeCode?: string;
  badgePin?: string;
  warehouse: string;
  role: string;   // TODO: add role table, FORNOW: admin, manager, loader, etc
  skills: string;         // TODO: add skill table, FORNOW: forklift, pallet jack, etc
  createdAt?: Date; 
  updatedAt?: Date;
  createdBy?: number;
  updatedBy?: number;
  active?: boolean;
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

export type Pallet = {
  id: number,
  scanCode: string,
  loadId: number,
  warehouseId: number,
  //METADATA: Created at timestamp
  createdAt: Date,
  //METADATA: Updated at timestamp
  updatedAt: Date,
  //METADATA: Created by user id
  createdBy: number,
  //METADATA: Updated by user id
  updatedBy: number,
  //METADATA: Active flag
  active: boolean,
}

export type Schedule = {
  id: number,
  warehouseId: number,
  shiftId: string,
  workerId: number,
  startDate: Date,
  endDate: Date,
  createdAt: Date,
  updatedAt: Date,
  createdBy: number,
  updatedBy: number,
  active: boolean,
}

export type ResolveAction = {
  text: string,
  actionId: number,
  refId: number,
  note?: string,
}

export type Storage = {
  id?: number,
  name?: string,
  storageRegion?: string,
  spaceType?: string,
  scanCode?: string,
  warehouseId?: number,
  shelfWidth?: number,
  shelfHeight?: number,
  shelfDepth?: number,
  temperture?: number,
  createdAt?: Date,
  updatedAt?: Date,
  createdBy?: number,
  updatedBy?: number,
  active?: boolean,
}

export interface Dictionary<T> {
  [Key: string]: T;
}

export type Settings = {
  warehouseId: number,
  settings: Dictionary<string>,
}

export type WarehouseSummary = {
  id: number,
  name: string,
  active: boolean,
  address: string,
  createdAt: Date,
  updatedAt: Date,
  createdBy: number,
  updatedBy: number,
}


export type Address = {
  id?: number,
  street1: string,
  street2?: string,
  city: string,
  state: string,
  postalCode: string,
  country: string,
  createdAt?: Date,
  updatedAt?: Date,
  createdBy?: number,
  updatedBy?: number,
  active?: boolean,
}

export type Company = {
    id?: number,
    name: string,
    addressId?: number,
    address?: Address,
    contactName?: string,
    contactPhone?: string,
    contactEmail?: string,
    contactFax?: string,
    contactUrl?: string,
    is_carrier: boolean,
    is_vendor: boolean,
    is_customer: boolean,
    // metadata
    createdAt?: Date,
    updatedAt?: Date,
    createdBy?: number,
    updatedBy?: number,
    active?: boolean, 
}

export type Timesheet = {
  userId: number,
  username: string,
  fullName: string,
  normalTimeWorked: number,
  overtimeWorked: number,
  totalTimeHours: number,
  days: TimesheetDay[],
}

export type TimesheetDay = {
  punchTimes: PunchTime[],
  date: Date,
  normalTimeWorked: number,
  overtimeWorked: number,
  totalTimeHours: number,
}

export type PunchTime = {
  id: number,
  clockTnTime: Date,
  clockOutTime?: Date,
  timeWorked: number,
}
