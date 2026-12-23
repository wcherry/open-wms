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

export type LoadStatus = 'SCHEDULED' | 'IN_TRANSIT' | 'PICKING' | 'AT_DOCK' | 'UNLOADING' | 'LOADING' | 'COMPLETED' | 'CANCELLED';

export type Load = {
    id: number,    
    type: 'RECEIVING' | 'SHIPPING' | string,
    status: LoadStatus | string,
    /** The statuses the load can move to next */
    nextStatuses: string[],
    warehouseId?: number,
    customerAddressId?: number,
    dockId?: number,
    dockName?: string,
    referenceNumber: string,
    expectedDelivery: Date,
    actualDelivery?: Date,
    completedAt?: Date,
    numberOfPallets: number,
    carrierName?: string | null,
    /** The vendor sending a receiving load (design.md §19.2) */
    vendorCompanyId?: number | null,
    vendorName?: string | null,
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
    warehouseId: number,
    /** 0 = error, 1 = warning */
    level: number,
    code: number,
    refId?: number,
    timestamp: Date,
    updatedAt?: Date,
    createdBy?: number,
    updatedBy?: number,
    active?: boolean,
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
    /** ABC class in the selected warehouse (design.md §20.1) */
    abcClass?: string | null,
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

export type PalletLot = {
  id: number,
  status: string,
  warehouseId?: number,
  sku: string,
  itemBestByDate?: Date,
  itemQty: number,
  scanCode?: string,
  palletId: number,
  storageId?: number,
}

export type Pallet = {
  id: number,
  scanCode: string,
  loadId: number,
  warehouseId: number,
  lots?: PalletLot[],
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
  capacity?: number,
  mapX?: number | null,
  mapY?: number | null,
  mapWidth?: number | null,
  mapHeight?: number | null,
  name?: string,
  storageRegion?: string,
  spaceType?: string,
  scanCode?: string,
  warehouseId?: number,
  shelfWidth?: number,
  shelfHeight?: number,
  shelfDepth?: number,
  temperture?: number,
  /** Height of the shelf floor above the ground (slotting's golden zone, design.md §20.3) */
  levelHeight?: number | null,
  maxWeight?: number | null,
  /** False keeps slotting from using the location */
  slottable?: boolean | null,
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
    /** Where a vendor wants receipt reports; else contactEmail */
    receivingReportEmail?: string | null,
    detentionFreeHours?: number | null,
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

export type LoadLine = {
  id: number,
  loadId: number,
  sku: string,
  name?: string,
  qty: number,
  allocated: number,
  picked: number,
  /** The order this line ships, when planned from an order */
  orderLineId?: number | null,
  orderId?: number | null,
  orderNumber?: string | null,
}

export type Pick = {
  id: number,
  loadId: number,
  loadLineId: number,
  lotId: number,
  sku: string,
  qty: number,
  status: 'PENDING' | 'PICKED' | 'CANCELLED',
  itemBestByDate?: Date,
  storageName?: string,
  storageScanCode?: string,
  fromPalletScanCode?: string,
  palletScanCode?: string,
  pickedAt?: Date,
  /** The pick's task on the handheld (design.md §17.3) */
  taskId?: number,
  taskStatus?: 'OPEN' | 'ASSIGNED' | 'IN_PROGRESS' | 'DONE' | 'SHORT' | 'CANCELLED',
  assignedToName?: string,
}

export type Allocation = {
  picks: Pick[],
  shortages: {sku: string, qty: number}[],
}

export type StorageLocation = {
  id: number,
  name: string,
  storageRegion?: string,
  scanCode: string,
  warehouseId: number,
  capacity: number,
  occupied: number,
  temperature?: number,
}

export type Dock = {
  id: number,
  name: string,
  warehouseId: number,
  mapX?: number | null,
  mapY?: number | null,
  mapWidth?: number | null,
  mapHeight?: number | null,
  openLoads: number,
}

export type MapStorage = {
  id: number,
  name: string,
  storageRegion?: string,
  spaceType?: string,
  scanCode: string,
  temperature?: number,
  capacity: number,
  occupied: number,
  mapX?: number | null,
  mapY?: number | null,
  mapWidth?: number | null,
  mapHeight?: number | null,
  /** The layout object it was generated from, if any */
  layoutObjectKey?: string | null,
}

export type WarehouseLayout = {
  warehouseId: number,
  layoutWidth?: number | null,
  layoutHeight?: number | null,
  /** The published layout version, once the warehouse has one */
  layoutVersionId?: number | null,
  storage: MapStorage[],
  docks: Dock[],
}

export type AssignedWorker = {
  workerId: number,
  name: string,
  units: number,
  startTime: Date,
  endTime: Date,
}

export type LoadSchedule = {
  loadId: number,
  loadType: string,
  status: string,
  referenceNumber: string,
  dockName?: string,
  expectedDelivery: Date,
  numberOfPallets: number,
  startTime?: Date,
  endTime?: Date,
  workers: AssignedWorker[],
}

export type ShiftLoadSchedule = {
  shiftId: number,
  shiftCode: string,
  warehouseId: number,
  startTime: Date,
  endTime: Date,
  workers: number,
  loads: LoadSchedule[],
}

export type MaintenanceIssue = {
  id: number,
  warehouseId: number,
  issueType: string,
  description: string,
  status: 'OPEN' | 'ASSIGNED' | 'RESOLVED' | string,
  priority: string,
  assignedTo?: number,
  assignedBy?: number,
  assignedAt?: Date,
  resolvedBy?: number,
  resolvedAt?: Date,
  resolvedNotes?: string,
  hasPhoto: boolean,
  createdAt?: Date,
  createdBy?: number,
}

export type Setting = {
  id?: number,
  warehouseId: number,
  name: string,
  value: string,
}

// ---------------------------------------------------------------- Phase 2 (design.md §14)

/** An exception code, from GET /api/exceptions/codes. */
export type ExceptionCodeInfo = {
  code: number,
  name: string,
  description: string,
  /** What refId points at: LOT, LOAD, PALLET, ITEM, SHIFT_ASSIGNMENT, DOCK or CYCLE_COUNT */
  refKind: string,
}

export type AppNotification = {
  id: number,
  exceptionId: number,
  warehouseId: number,
  level: number,
  code: number,
  message: string,
  readAt?: string | null,
  createdAt?: string,
}

export type NotificationFeed = { unread: number, items: AppNotification[] }

export type NotificationSubscription = {
  id: number,
  userId: number,
  /** 0 = every warehouse */
  warehouseId: number,
  /** 0 = errors only, 1 = errors and warnings */
  maxLevel: number,
  channel: 'IN_APP' | 'EMAIL' | 'WEBHOOK' | string,
  target?: string | null,
  lastDelivery?: string | null,
}

export type Dashboard = {
  warehouseId: number,
  exceptions: { errors: number, warnings: number, byCode: { code: number, name: string, count: number }[] },
  inbound: LoadKpis,
  outbound: LoadKpis,
  docks: { total: number, occupied: number, utilizationPct: number },
  inventory: { units: number, lots: number, nearExpiry: number, expired: number, lowStockItems: number, awaitingPutaway: number },
  workers: { onShift: number, clockedIn: number },
  cycleCounts: { pending: number, due: number },
  upcomingLoads: { id: number, loadType: string, status: string, referenceNumber?: string, dockName?: string, expectedDelivery: string }[],
  recentExceptions: { id: number, warehouseId: number, level: number, code: number, message: string, createdAt?: string }[],
}

export type LoadKpis = { total: number, completed: number, cancelled: number, open: number, late: number }

export type CycleCount = {
  id: number,
  warehouseId: number,
  storageId: number,
  storageName?: string,
  storageScanCode?: string,
  scheduledFor: string,
  status: 'PENDING' | 'COUNTED' | 'CANCELLED' | string,
  countedBy?: number,
  countedByName?: string,
  countedAt?: string,
  notes?: string,
  variances: number,
}

export type CycleCountLine = {
  lotId: number,
  sku: string,
  name?: string,
  palletScanCode?: string,
  lotScanCode?: string,
  expectedQty: number,
  countedQty?: number | null,
}

export type CycleCountDetail = CycleCount & { lines: CycleCountLine[] }

export type ValuationRow = { warehouseId: number, warehouse: string, sku: string, name: string, lotId?: number | null, method: string, qty: number, unitCost?: number | null, value?: number | null }
export type Valuation = { rows: ValuationRow[], totalQty: number, totalValue: number, itemsWithoutCost: number }

// The manifest types are generated from the OpenAPI document (api-types.ts).
export type { Manifest, ManifestAddress, ManifestLine } from './api-types';

export type HistoryEntry = {
  versionId: number,
  operation: 'INSERT' | 'UPDATE' | 'DELETE' | string,
  versionAt?: string,
  changedBy?: number,
  changedByName?: string | null,
  status?: string,
  warehouseId?: number,
  detail?: string,
}
