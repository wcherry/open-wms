// Generated from the OpenAPI document by `cargo run -- --generate-clients` (src/codegen.rs). Do not edit.
/* eslint-disable */

// The ABC report (design.md §20.1).
export interface AbcReport {
  // Class changes made by the last run, and by hand since
  changes: ClassChange[];
  classes: ClassSummary[];
  // When the classes were last computed; null before the first run
  computedAt?: string | null;
  pareto: ParetoPoint[];
  settings: AbcSettings;
  warehouseId: number;
}

// The warehouse's ABC settings.
export interface AbcSettings {
  aPct: number;
  bPct: number;
  // PICK_LINES, UNITS or VALUE
  basis: string;
  windowDays: number;
}

export interface AcceptDto {
  password: string;
  token: string;
}

export interface Accepted {
  // Sign in with this
  username: string;
}

// Address and contact information for a customer/vendor and/or warehouse
export interface Address {
  active?: boolean | null;
  city: string;
  contactEmail?: string | null;
  contactFax?: string | null;
  contactName?: string | null;
  contactPhone?: string | null;
  contactUrl?: string | null;
  country: string;
  createdAt?: string | null;
  createdBy?: number | null;
  id?: number | null;
  latitude?: number | null;
  longitude?: number | null;
  postalCode: string;
  region?: string | null;
  state: string;
  street1: string;
  street2?: string | null;
  updatedAt?: string | null;
  updatedBy?: number | null;
}

// What address validation found.
export interface AddressCheck {
  // Why not, or what was corrected
  messages: string[];
  suggested?: ParcelAddress | null;
  // The carrier can deliver to it
  verified: boolean;
}

// Address and contact information for a customer/vendor and/or warehouse
export interface AddressDto {
  active?: boolean | null;
  city: string;
  contactEmail?: string | null;
  contactFax?: string | null;
  contactName?: string | null;
  contactPhone?: string | null;
  contactUrl?: string | null;
  country: string;
  createdAt?: string | null;
  createdBy?: number | null;
  id?: number | null;
  latitude?: number | null;
  longitude?: number | null;
  postalCode: string;
  region?: string | null;
  state: string;
  street1: string;
  street2?: string | null;
  updatedAt?: string | null;
  updatedBy?: number | null;
}

export interface Adjustment {
  createdAt?: string | null;
  decidedAt?: string | null;
  decidedByName?: string | null;
  decisionNote?: string | null;
  hasPhoto: boolean;
  id: number;
  itemName?: string | null;
  lotId: number;
  lotScanCode?: string | null;
  note?: string | null;
  postedAt?: string | null;
  // Once posted
  qtyAfter?: number | null;
  // Base units
  qtyBefore: number;
  qtyDelta: number;
  reasonCode: string;
  refId?: number | null;
  // CYCLE_COUNT or EXCEPTION, when it came from a count or a disposal
  refType?: string | null;
  requestedBy: number;
  requestedByName?: string | null;
  // The serials named for it; once posted, those it added or removed (design.md §16.8)
  serials: string[];
  sku: string;
  // PENDING_APPROVAL, POSTED or REJECTED
  status: string;
  storageId?: number | null;
  storageName?: string | null;
  unitCost?: number | null;
  // |qtyDelta| × unit cost
  value?: number | null;
  warehouseId: number;
}

export interface AdjustmentDto {
  lotId: number;
  note?: string | null;
  // Base units: positive adds stock, negative removes it
  qtyDelta: number;
  reasonCode: string;
  // For items tracked by serial from receipt (FULL): the units added or removed. Not needed
  // when the whole lot is removed.
  serials?: string[] | null;
}

export interface AdjustmentReason {
  active?: boolean;
  code: string;
  description: string;
  // IN (gains only), OUT (losses only) or BOTH
  direction: string;
  // Every adjustment with this reason waits for approval
  requiresApproval?: boolean;
}

// Posted adjustments in a period, by reason, SKU and person.
export interface AdjustmentReportRow {
  adjustments: number;
  itemName?: string | null;
  netUnits: number;
  // Net units × unit cost; null when the item has no cost
  netValue?: number | null;
  reasonCode: string;
  sku: string;
  unitsIn: number;
  unitsOut: number;
  userName?: string | null;
}

export interface Allocation {
  // Picks made by this allocation
  picks: Pick[];
  // Lines that couldn't be fully allocated
  shortages: Shortage[];
}

export interface ApiKey {
  createdAt?: string | null;
  createdBy: number;
  id: number;
  // The first characters of the key, to tell keys apart
  keyPrefix: string;
  lastUsedAt?: string | null;
  name: string;
  role: string;
}

export interface ApiKeyDto {
  name: string;
  role: string;
}

export interface ApplyDto {
  // The moves accepted; the rest are rejected. Accepting one of a swap pair accepts both.
  moveIds: number[];
}

export interface Appointment {
  // EARLY, ON_TIME or LATE, once arrived
  arrival?: string | null;
  // Minutes after the start the truck arrived (negative: early)
  arrivalMinutes?: number | null;
  arrivedAt?: string | null;
  bookedBy: number;
  // Booked in the carrier portal
  bookedByCarrier: boolean;
  bookedByName?: string | null;
  carrierCompanyId?: number | null;
  carrierName?: string | null;
  contactEmail?: string | null;
  createdAt?: string | null;
  customerCompanyId?: number | null;
  // INBOUND or OUTBOUND
  direction: string;
  dockId: number;
  dockName?: string | null;
  endsAt: string;
  id: number;
  loads: AppointmentLoad[];
  note?: string | null;
  // PO, BOL or ASN
  reference?: string | null;
  startsAt: string;
  // BOOKED, ARRIVED, AT_DOCK, DONE, NO_SHOW or CANCELLED
  status: string;
  // The warehouse's time zone, to show the times in
  timeZone: string;
  vendorCompanyId?: number | null;
  warehouseId: number;
  warehouseName?: string | null;
}

// A booking, by staff or a carrier.
export interface AppointmentDto {
  contactEmail?: string | null;
  // None: the first free dock that fits
  dockId?: number | null;
  loadIds: number[];
  // Staff only: the length; default from the loads' dock time
  minutes?: number | null;
  note?: string | null;
  reference?: string | null;
  startsAt: string;
  // Staff only; a carrier's comes from the loads
  warehouseId?: number | null;
}

// A load an appointment covers.
export interface AppointmentLoad {
  id: number;
  numberOfPallets?: number | null;
  referenceNumber: string;
  status: string;
  type: string;
}

// What the gate learned about the truck's appointment.
export interface Arrival {
  appointmentId?: number | null;
  // EARLY, ON_TIME, LATE, or UNSCHEDULED (no appointment)
  arrival: string;
  dockName?: string | null;
  // The appointment's loads (to add to the visit)
  loadIds: number[];
  minutes?: number | null;
  startsAt?: string | null;
}

// A return that came to the dock without an RMA (`POST /returns/unauthorized`). Floor work.
export interface ArrivalDto {
  customerId?: number | null;
  // REFUSE (nothing is received) or CREATE_RMA (an RMA is made now and received)
  decision: string;
  // For CREATE_RMA
  lines?: ArrivalLineDto[];
  note: string;
  // Finds the order, to authorize against its lines
  orderNumber?: string | null;
  trackingNumber?: string | null;
  warehouseId: number;
}

// A line of a return that came without an RMA, made into one and received at once.
export interface ArrivalLineDto {
  // SEALED, OPENED or DAMAGED
  condition: string;
  gtin?: string | null;
  lotCode?: string | null;
  orderLineId?: number | null;
  qty: number;
  returnReason: string;
  serials?: string[] | null;
  sku?: string | null;
  toStorageScanCode?: string | null;
  uom?: string | null;
}

// What recording an unauthorized return did.
export interface ArrivalResult {
  arrival: ReturnArrival;
  rma?: Rma | null;
}

// An advance ship notice: an inbound shipment, its pallets (SSCC / license plates) and what is
// on each. Imported as a receiving load.
export interface AsnDto {
  // The shipper's ASN or shipment number; must be new for the warehouse
  asnNumber: string;
  // A carrier company (`isCarrier`)
  carrierCompanyId?: number | null;
  expectedDelivery: string;
  pallets: AsnPalletDto[];
  // The vendor company (`isVendor`) sending it; its receipt report goes to the vendor (design.md §19.2)
  vendorCompanyId?: number | null;
  warehouseId: number;
}

export interface AsnLineDto {
  bestBy?: string | null;
  // A GTIN instead of (or as well as) the SKU: a case barcode gives the item and the case
  gtin?: string | null;
  // Lot or batch code, used as the lot's scan code
  lot?: string | null;
  // In `uom`, or the item's base unit
  qty: number;
  // May be left empty when `gtin` is given
  sku?: string;
  // What one base unit cost (design.md §16.10); absent means the item's standard cost
  unitCost?: number | null;
  // The unit the quantity is in (e.g. CS); absent means the item's base unit
  uom?: string | null;
}

export interface AsnPalletDto {
  lines: AsnLineDto[];
  // The pallet's SSCC or license plate, used as its scan code
  sscc: string;
}

export interface AssignMantainanceIssueDto {
  assignee: number;
}

export interface AssignTaskDto {
  // The user to give the task to; null puts it back in the queue
  userId?: number | null;
}

// A worker's part of one load.
export interface AssignedWorker {
  endTime: string;
  name: string;
  startTime: string;
  // How many units (pallets or lines) the worker handles
  units: number;
  workerId: number;
}

// Puts a worker on a shift, or gives them the day off.
export interface AssignmentDto {
  date: string;
  // 1, 2 or 3; null or absent for a day off
  shiftNumber?: number | null;
  warehouseId: number;
  workerId: number;
}

export interface AttributesImportResult {
  // Line numbers and what was wrong; nothing is changed when there are any
  errors: string[];
  updated: number;
}

export interface Availability {
  // The local day
  date: string;
  docks: DockSlots[];
  // The length asked for
  minutes: number;
  slotMinutes: number;
  timeZone: string;
  warehouseId: number;
}

// The badge a worker was registered with.
export interface BadgeRegistrationDto {
  badgeCode: string;
  deviceId: string;
  id: number;
  message: string;
}

// A VICS-style straight bill of lading: the master for the load, and an underlying bill per
// consignee.
export interface BillOfLading {
  bolNumber: string;
  carrierName?: string | null;
  dockName?: string | null;
  handlingUnits: number;
  hazmat: boolean;
  loadId: number;
  pieces: number;
  referenceNumber?: string | null;
  sealNumber?: string | null;
  // When it shipped, or else when it is due
  shipDate?: string | null;
  shipper?: ManifestAddress | null;
  status: string;
  stops: BolStop[];
  // From the truck's gate visit (design.md §15.7)
  trailerNumber?: string | null;
  weight?: number | null;
}

// A line of the carrier information: one per freight description on a stop.
export interface BolCommodity {
  // The item names, or the hazmat description of a hazardous item
  description: string;
  freightClass?: string | null;
  hazmat: boolean;
  nmfcCode?: string | null;
  pieces: number;
  // Item weight × pieces; null when an item has no weight
  weight?: number | null;
}

// A customer order on a stop.
export interface BolOrder {
  cartons: number;
  customerPo?: string | null;
  orderId: number;
  orderNumber: string;
  pieces: number;
  weight?: number | null;
}

// An underlying bill of lading: one consignee.
export interface BolStop {
  // The master number with the stop, e.g. BOL-DEMO-SHIP-1-1
  bolNumber: string;
  cartons: number;
  commodities: BolCommodity[];
  consignee: ManifestAddress;
  // Cartons, plus outbound pallets holding unpacked stock
  handlingUnits: number;
  hazmat: boolean;
  // The orders' delivery instructions
  instructions: string[];
  orders: BolOrder[];
  pallets: number;
  pieces: number;
  // 1, 2, …
  stop: number;
  // Gross weight: cartons as weighed, unpacked stock by item weight; null if any is unknown
  weight?: number | null;
}

export interface Bom {
  effectiveFrom: string;
  id: number;
  kitSku: string;
  lines: BomLine[];
}

export interface BomDto {
  lines: BomLine[];
}

export interface BomLine {
  componentSku: string;
  // Base units in one kit
  qty: number;
}

// The shift to build a load schedule for.
export interface BuildScheduleDto {
  // The shift's code, `YYYY-MM-DD-N`
  shiftId: string;
  warehouseId: number;
}

export interface BuildScheduleResponse {
  message: string;
  work: ScheduledWork[];
}

// One action on several tasks (`PUT /tasks/bulk`).
export interface BulkTasksDto {
  // ASSIGN (with `userId`, or none for the queue), PRIORITY (with `priority`), HOLD or RELEASE
  action: string;
  ids: number[];
  priority?: number | null;
  userId?: number | null;
}

export interface BuyLabelDto {
  // One of the rates of the carton's latest quote
  rateId: string;
}

export interface Carrier {
  contactEmail?: string | null;
  contactName?: string | null;
  contactPhone?: string | null;
  id: number;
  name: string;
}

// A carrier's booking.
export interface CarrierBookingDto {
  contactEmail?: string | null;
  // One of the docks the availability offered; none: the first free
  dockId?: number | null;
  loadIds: number[];
  note?: string | null;
  reference?: string | null;
  startsAt: string;
}

// One of the carrier's loads.
export interface CarrierLoad {
  // The live appointment, if booked
  appointmentId?: number | null;
  appointmentStartsAt?: string | null;
  appointmentStatus?: string | null;
  expectedDelivery: string;
  id: number;
  numberOfPallets?: number | null;
  referenceNumber: string;
  status: string;
  timeZone: string;
  type: string;
  warehouseId: number;
  warehouseName?: string | null;
}

// A carrier's change.
export interface CarrierRescheduleDto {
  dockId?: number | null;
  note?: string | null;
  startsAt: string;
}

export interface CarrierUser {
  // Whether they have set their password
  accepted: boolean;
  active: boolean;
  emailAddress: string;
  firstName: string;
  id: number;
  // An unused invitation's expiry: they haven't set a password yet
  invitationExpiresAt?: string | null;
  lastName: string;
  username: string;
}

export interface Carton {
  cartonTypeId?: number | null;
  cartonTypeName?: string | null;
  closedAt?: string | null;
  contents: CartonContent[];
  expectedWeight?: number | null;
  height?: number | null;
  id: number;
  length?: number | null;
  loadId?: number | null;
  orderId: number;
  orderNumber: string;
  packedByName?: string | null;
  // SSCC-18
  scanCode?: string | null;
  // OPEN, CLOSED, LOADED or CANCELLED
  status: string;
  trackingNumber?: string | null;
  warehouseId: number;
  weight?: number | null;
  weightOverrideNote?: string | null;
  width?: number | null;
}

export interface CartonContent {
  id: number;
  lotId: number;
  lotScanCode?: string | null;
  orderLineId: number;
  pickId: number;
  qty: number;
  sku: string;
}

// The label printed on a carton.
export interface CartonLabel {
  carrierName?: string | null;
  cartonCount: number;
  // "2 of 3" among the order's cartons on the load
  cartonNumber: number;
  contents: SuggestedItem[];
  customerPo?: string | null;
  loadReference?: string | null;
  orderNumber: string;
  shipFrom: string[];
  shipTo: string[];
  // SSCC-18; the bar code is `(00)` and these digits
  sscc: string;
  weight?: number | null;
}

export interface CartonType {
  height: number;
  id: number;
  // Inner size, in the items' units
  length: number;
  maxWeight: number;
  name: string;
  tareWeight: number;
  // 0: every warehouse
  warehouseId: number;
  width: number;
}

export interface CartonTypeDto {
  height: number;
  length: number;
  maxWeight: number;
  name: string;
  tareWeight?: number;
  warehouseId?: number;
  width: number;
}

export interface CheckInDto {
  carrierCompanyId?: number | null;
  // A carrier not in the companies list
  carrierName?: string | null;
  // TRAILER or CONTAINER (default TRAILER)
  containerType?: string | null;
  driverLicense?: string | null;
  driverLicenseState?: string | null;
  driverName: string;
  driverPhone?: string | null;
  // A trailer already in the yard that this truck takes away (a hook; design.md §19.3). It
  // leaves at check-out.
  hookTrailerNumber?: string | null;
  // Loads by id
  loadIds?: number[];
  notes?: string | null;
  plateNumber: string;
  // Loads by reference (PO/BOL/ASN) number, as the driver's paperwork shows it
  referenceNumbers?: string[];
  sealNumber?: string | null;
  trailerNumber?: string | null;
  warehouseId: number;
}

export interface CheckInResponse {
  // The dock appointment matched, and whether the truck is early, on time or late
  // (design.md §19.1); UNSCHEDULED when it has none
  appointment: Arrival;
  // Each load's dock, where it has one, to send the driver to
  docks: string[];
  // The yard trailer this truck takes away, if it hooks one
  hookedTrailerId?: number | null;
  id: number;
  loadIds: number[];
  message: string;
  trailer?: Placement | null;
}

// Checking a truck out.
export interface CheckOutDto {
  // The driver leaves without the trailer they brought: it stays in the yard (a drop)
  dropTrailer?: boolean;
}

export interface CheckResult {
  // The checklist item
  item: string;
  note?: string | null;
  passed: boolean;
}

export interface ClassChange {
  changedAt: string;
  newClass: string;
  oldClass?: string | null;
  sku: string;
  // RUN or MANUAL
  source: string;
}

// Locking a class by hand (`abcClass`), or unlocking it (null).
export interface ClassDto {
  // A, B, C or N to lock it; null to unlock (the computed class applies again)
  abcClass?: string | null;
}

// One class in the ABC report.
export interface ClassSummary {
  abcClass: string;
  pickLines: number;
  // % of all pick lines
  shareOfLines: number;
  // % of all units picked
  shareOfUnits: number;
  skus: number;
  units: number;
  // Only with VIEW_FINANCIALS
  value?: number | null;
}

export interface CloseCartonDto {
  height?: number | null;
  // Outer size; default: the carton type's
  length?: number | null;
  // Accept a weight outside the tolerance (MANAGE_OPERATIONS), saying why
  overrideNote?: string | null;
  // Measured weight, in the items' units
  weight: number;
  width?: number | null;
}

export interface Cluster {
  // Empty when no cluster wave has orders waiting
  totes: ClusterTote[];
  waveId?: number | null;
  waveName?: string | null;
}

export interface ClusterTote {
  orderId: number;
  orderNumber: string;
  tasks: number;
  toteScanCode: string;
}

export interface CodeCount {
  code: number;
  count: number;
  name: string;
}

// What was shipped of one item in a warehouse between two dates, and what it cost (the SHIP
// ledger rows' value; design.md §16.10).
export interface CogsRow {
  // The cost of what was shipped; rows with no cost are left out (see `qtyWithoutCost`)
  cost: number;
  name?: string | null;
  qty: number;
  // Returned by customers in the same days (RETURN rows; design.md §18.2)
  qtyReturned: number;
  qtyWithoutCost: number;
  // What the returns came back at
  returnedCost: number;
  sku: string;
  warehouse: string;
  warehouseId: number;
}

export interface CompanyDto {
  // METADATA: Active flag
  active?: boolean | null;
  address?: AddressDto | null;
  // Address id of primary address
  addressId?: number | null;
  // Contact email for company
  contactEmail?: string | null;
  // Contact fax for company
  contactFax?: string | null;
  // Contact name for company
  contactName?: string | null;
  // Contact phone number for company
  contactPhone?: string | null;
  // Contact URL for company
  contactUrl?: string | null;
  // METADATA: Created at timestamp
  createdAt?: string | null;
  // METADATA: Created by user id
  createdBy?: number | null;
  // A carrier's free time in the yard before detention, in hours (design.md §19.3)
  detentionFreeHours?: number | null;
  // Unique identifier
  id?: number | null;
  // Flag indicating if company is a carrier
  isCarrier: boolean;
  // Flag indicating if company is a customer
  isCustomer: boolean;
  // Flag indicating if company is a vendor
  isVendor: boolean;
  // Company name
  name: string;
  // Where a vendor wants receipt reports (design.md §19.2); else `contactEmail`
  receivingReportEmail?: string | null;
  // METADATA: Updated at timestamp
  updatedAt?: string | null;
  // METADATA: Updated by user id
  updatedBy?: number | null;
}

// Scanning the destination of a yard move.
export interface ConfirmMoveDto {
  // The destination's scan code (or its name)
  scanCode: string;
}

// Confirming a move task: scan where it went.
export interface ConfirmMoveTaskDto {
  // Less than the task's quantity when that is all there was
  qty?: number | null;
  // For serialized items: the serials moved
  serials?: string[] | null;
  toPalletScanCode?: string | null;
  toStorageScanCode: string;
}

// The outbound pallet a pick goes onto.
export interface ConfirmPickDto {
  // Scan code of the outbound pallet; a new code builds a new pallet on the load
  palletScanCode: string;
  // For a serialized item (design.md §16.8): one serial per unit
  serials?: string[];
}

// What the worker scanned to finish a task. PICK: `locationScan`, `itemScan` and `toScanCode`.
// MOVE and REPLENISH: `toStorageScanCode` (and `toPalletScanCode` to move onto a pallet).
export interface ConfirmTaskBody {
  // PICK: the SKU, a GTIN of the item, or the lot's code
  itemScan?: string | null;
  // PICK: the location's scan code (or the pallet's, for stock not yet put away)
  locationScan?: string | null;
  // Base units. PICK: the full quantity (report a short pick otherwise); MOVE: less when that
  // was all there was. Default: all.
  qty?: number | null;
  // For a serialized item: one serial per unit
  serials?: string[];
  // MOVE and REPLENISH: the pallet the stock went onto
  toPalletScanCode?: string | null;
  // PICK: the outbound pallet or tote the pick goes onto
  toScanCode?: string | null;
  // MOVE and REPLENISH: where the stock went
  toStorageScanCode?: string | null;
}

// What the picker scanned.
export interface ConfirmTaskDto {
  // The SKU, a GTIN of the item, or the lot's code
  itemScan: string;
  // The location's scan code (or the pallet's, for stock not yet put away)
  locationScan: string;
  // Base units picked; must be the full quantity (use a short pick otherwise). Default: all.
  qty?: number | null;
  // For a serialized item (design.md §16.8): one serial per unit
  serials?: string[];
  // The outbound pallet or tote the pick goes onto
  toScanCode: string;
}

// A finished task.
export interface ConfirmedTask {
  move?: MoveTask | null;
  moved?: MoveResult | null;
  pick?: Pick | null;
  // PICK: every pick made, the task's and for a BATCH task those of its group
  picks: Pick[];
  task: Task;
}

export interface ContainerLot {
  lotCode?: string | null;
  lotId: number;
  qty: number;
  sku: string;
  status: string;
  storageId?: number | null;
}

// A container and what is in it.
export interface ContainerView {
  children: ContainerView[];
  // PALLET, CASE, TOTE or CARTON
  containerType: string;
  id: number;
  loadId?: number | null;
  lots: ContainerLot[];
  lpn: string;
  parentId?: number | null;
  parentLpn?: string | null;
  // EMPTY, or the status of its stock (MIXED when its lots differ)
  status: string;
  // Where its stock is, when stored
  storageId?: number | null;
  storageName?: string | null;
  // Base units in it, with the containers in it
  totalQty: number;
  warehouseId?: number | null;
}

// Copies one week's shift assignments onto another.
export interface CopyWeekDto {
  // The first day of the week to copy
  fromDate: string;
  // The first day of the week to copy onto
  toDate: string;
  // 0 for every warehouse
  warehouseId?: number;
}

export interface CopyWeekResponse {
  // How many assignments were copied
  copied: number;
}

export interface CostOfGoodsShipped {
  rows: CogsRow[];
  totalCost: number;
  totalQty: number;
  totalReturnedCost: number;
  totalReturnedQty: number;
}

// One counted lot.
export interface CountedLotDto {
  // In `uom`, or the item's base unit
  countedQty: number;
  lotId: number;
  // For items tracked by serial from receipt (FULL), when the count is off: the serials of
  // the units found. Ignored when the count matches.
  serials?: string[] | null;
  // The unit counted in (e.g. CS); absent means the base unit
  uom?: string | null;
}

// How much of what slotting needs is known.
export interface Coverage {
  // MAP or SEQUENCE
  costMode: string;
  // Whether the warehouse has a velocity run (E1) to slot by
  hasVelocity: boolean;
  // Items stocked here, and how many of them have a unit size and weight
  items: number;
  itemsWithSize: number;
  itemsWithWeight: number;
  locationCosts: LocationCost[];
  locations: number;
  locationsWithCost: number;
  locationsWithHeight: number;
  locationsWithSize: number;
  pickFaces: number;
  settings: SlotSettings;
  warehouseId: number;
}

export interface CreateLoadDto {
  // What a shipping load must carry; its pallets are built by picking
  lines?: LoadLineDto[];
  load: LoadDto;
  // A receiving load's pallets and their lots
  pallets?: PalletDto[];
}

export interface CreateLoadResponseDto {
  dockId?: number | null;
  id: number;
  message: string;
}

export interface CreatePinLoginRequestDto {
  badgeCode: string;
  badgePin: string;
  deviceId: string;
}

export interface CreateResponseDto {
  // The id of the created resource
  id: number;
  // A user friendly message to display to the user
  message: string;
}

export interface CreateWarehouseDto {
  // The name of the warehouse to be created
  name: string;
}

// A created key: the only time the key itself is returned.
export interface CreatedApiKey {
  id: number;
  key: string;
  message: string;
}

export interface CreatedTenant {
  // Whether the invitation was emailed (needs SMTP_URL)
  emailed: boolean;
  // The first admin's page to set a password (`/invite/<token>?tenant=<code>`). Shown once.
  invitePath: string;
  tenant: TenantInfo;
}

// A created webhook, with its signing secret: shown once.
export interface CreatedWebhook {
  id: number;
  message: string;
  secret: string;
}

export interface CrossDockDto {
  // The lane it was put in; default: the suggested one
  storageScanCode?: string | null;
}

// A part of a received lot that goes to a load line.
export interface CrossDockMove {
  // The outbound load's dock, if it has one
  dockName?: string | null;
  loadId: number;
  loadLineId: number;
  loadReference?: string | null;
  lotId: number;
  orderLineId: number;
  orderNumber: string;
  qty: number;
  sku: string;
}

// Where a received pallet's needed stock should go instead of storage.
export interface CrossDockPlan {
  lane: StorageLocation;
  moves: CrossDockMove[];
  // Units going to the lane
  qty: number;
  // Units left on the pallet for normal putaway; 0 when the whole pallet goes
  remainder: number;
  // For the handheld, e.g. "Cross-dock 10 to XD-1 for order SO-1 (load OUT-5, Door 4)"
  summary: string;
}

export interface CrossDockResult {
  // The pallet now in the lane: the received one, or a new one split off it
  lanePalletId: number;
  lanePalletScanCode: string;
  // The picks made from the lane
  pickIds: number[];
  plan: CrossDockPlan;
}

// A cycle count of one location.
export interface CycleCount {
  countedAt?: string | null;
  countedBy?: number | null;
  countedByName?: string | null;
  id: number;
  notes?: string | null;
  // YYYY-MM-DD
  scheduledFor: string;
  // PENDING, COUNTED or CANCELLED
  status: string;
  storageId: number;
  storageName: string;
  storageScanCode: string;
  // Lots whose counted quantity differs from the expected one (0 until counted)
  variances: number;
  warehouseId: number;
}

// A count with its lines.
export interface CycleCountDetail {
  countedAt?: string | null;
  countedBy?: number | null;
  countedByName?: string | null;
  id: number;
  lines: CycleCountLine[];
  notes?: string | null;
  // YYYY-MM-DD
  scheduledFor: string;
  // PENDING, COUNTED or CANCELLED
  status: string;
  storageId: number;
  storageName: string;
  storageScanCode: string;
  // Lots whose counted quantity differs from the expected one (0 until counted)
  variances: number;
  warehouseId: number;
}

export interface CycleCountKpis {
  // Pending counts scheduled for today or earlier
  due: number;
  pending: number;
}

// One lot in a count.
export interface CycleCountLine {
  // `None` until the count is submitted
  countedQty?: number | null;
  expectedQty: number;
  lotId: number;
  lotScanCode?: string | null;
  name?: string | null;
  palletScanCode?: string | null;
  // The item's serial tracking: NONE, OUTBOUND or FULL
  serialTracking: string;
  // The serials found, when given
  serials: string[];
  // How many serials the lot has in stock now. A FULL lot needs the serials found in it when
  // it is counted over, or below this.
  serialsOnHand: number;
  sku: string;
}

export interface Dashboard {
  cycleCounts: CycleCountKpis;
  docks: DockKpis;
  exceptions: ExceptionKpis;
  inbound: LoadKpis;
  inventory: InventoryKpis;
  outbound: LoadKpis;
  // The latest open exceptions
  recentExceptions: RecentException[];
  returns: ReturnKpis;
  // Open tasks of each kind that has any
  tasks: TaskKindKpis[];
  // The next open loads, soonest first
  upcomingLoads: UpcomingLoad[];
  warehouseId: number;
  workers: WorkerKpis;
}

export interface DecisionDto {
  note?: string | null;
}

// A parcel the carrier delivered, for the `parcel.delivered` event.
export interface DeliveredParcel {
  carrier?: string | null;
  cartonId: number;
  deliveredAt?: string | null;
  orderId: number;
  orderNumber: string;
  sscc?: string | null;
  trackingNumber?: string | null;
}

export interface Delivery {
  createdAt?: string | null;
  detail?: string | null;
  event: string;
  id: number;
  status: string;
}

// A location the layout would add (or bring back), with its slot.
export interface DiffAdded {
  bay: number;
  // Set when a retired location of the same slot comes back
  id?: number | null;
  level: number;
  name: string;
  objectKey: string;
  position: number;
  scanCode: string;
}

// A location the layout would change.
export interface DiffChanged {
  // The fields that change, e.g. name, scanCode, region, position
  fields: string[];
  id: number;
  name: string;
}

// A location the layout would retire, and why it can't be if it is in use.
export interface DiffRemoved {
  id: number;
  // Empty when the location can be retired; otherwise e.g. "2 lots", "1 open task"
  inUse: string[];
  name: string;
}

// A disposition of a returned lot (`POST /returns/dispositions`). Floor work.
export interface DispositionDto {
  // Answers to the return rule's checklist, one per item, when a rule applies
  checklist?: CheckResult[];
  lines: DispositionLineDto[];
  lotId: number;
  note?: string | null;
}

// One part of a lot's quantity and what happens to it.
export interface DispositionLineDto {
  // RESTOCK, QUARANTINE, REFURBISH, RETURN_TO_VENDOR or DISPOSE
  disposition: string;
  // RESTOCK: re-SKU to this graded item (one whose gradedFromSku is the lot's SKU)
  gradedSku?: string | null;
  // QUARANTINE: DAMAGE (the default) or INVESTIGATION
  holdReason?: string | null;
  note?: string | null;
  // Base units
  qty: number;
  // For serial-tracked items: the serials of this part (else taken in order)
  serials?: string[] | null;
  // RETURN_TO_VENDOR: the vendor (the item's preferred vendor when left out)
  vendorId?: number | null;
}

// What deciding did.
export interface DispositionResult {
  dispositions: ReturnDisposition[];
  // For restocked parts: where they could be put away (best first)
  putaway: PutawaySuggestion[];
  // The RMA closed because every unit has its disposition
  rmaClosed: boolean;
}

export interface Dock {
  active?: boolean | null;
  createdAt?: string | null;
  createdBy?: number | null;
  id: number;
  mapHeight?: number | null;
  mapWidth?: number | null;
  // Where the dock is drawn on the warehouse map, in inches from the top-left corner
  mapX?: number | null;
  mapY?: number | null;
  name: string;
  updatedAt?: string | null;
  updatedBy?: number | null;
  warehouseId: number;
}

export interface DockClosure {
  // 0: every dock
  dockId: number;
  endsAt: string;
  id: number;
  reason?: string | null;
  startsAt: string;
  warehouseId: number;
}

export interface DockClosureDto {
  // 0 or none: every dock of the warehouse
  dockId?: number | null;
  endsAt: string;
  reason?: string | null;
  startsAt: string;
}

export interface DockDayUse {
  bookedHours: number;
  // The local day
  date: string;
  dockId: number;
  dockName: string;
  openHours: number;
  // Booked ÷ open, percent; none when closed all day
  utilization?: number | null;
}

// A new or changed dock.
export interface DockDto {
  mapHeight?: number | null;
  mapWidth?: number | null;
  mapX?: number | null;
  mapY?: number | null;
  // Up to 12 characters, unique in the warehouse
  name: string;
}

export interface DockHours {
  // HH:MM; at or before `opens` means the next morning
  closes: string;
  // HH:MM, local time
  opens: string;
  // 0 = Monday
  weekday: number;
}

export interface DockKpis {
  // Docks with a load at them (at the dock, unloading or loading)
  occupied: number;
  total: number;
  utilizationPct: number;
}

export interface DockSettings {
  direction: string;
  dockId: number;
  // None: open around the clock; a weekday missing is closed
  hours: DockHours[];
  name: string;
}

export interface DockSettingsDto {
  // INBOUND, OUTBOUND or BOTH
  direction: string;
  // Empty: open around the clock
  hours: DockHours[];
}

export interface DockSlots {
  direction: string;
  dockId: number;
  dockName: string;
  // Start times that are free for the whole length
  slots: string[];
}

// A dock, with how many open loads use it.
export interface DockView {
  // INBOUND, OUTBOUND or BOTH (design.md §19.1)
  direction: string;
  id: number;
  // Dock appointments booked or under way
  liveAppointments: number;
  mapHeight?: number | null;
  mapWidth?: number | null;
  mapX?: number | null;
  mapY?: number | null;
  name: string;
  // Loads assigned to the dock that aren't completed or cancelled
  openLoads: number;
  warehouseId: number;
}

// A draft's contents, saved in one call.
export interface DraftDto {
  clearHeight?: number;
  floorDepth: number;
  floorWidth: number;
  note?: string | null;
  objects: LayoutObject[];
  // The revision the editor loaded; a save from an older one is refused (409)
  revision: number;
  units: string;
}

// Dwell and detention for one carrier in one month (by arrival, on the warehouse's clock).
export interface DwellRow {
  avgDwellHours: number;
  carrierCompanyId?: number | null;
  // "No carrier" when unknown
  carrierName: string;
  // Trailers that went past their free time
  detained: number;
  detentionHours: number;
  maxDwellHours: number;
  // YYYY-MM
  month: string;
  // Still on site
  onSite: number;
  trailers: number;
}

export interface Exception {
  // METADATA: Active flag
  active?: boolean | null;
  code: number;
  // METADATA: Created by user id
  createdBy?: number | null;
  // Always set on a stored row: the schema says so, for the clients (design.md §24.4)
  id: number;
  level: number;
  message: string;
  refId?: number | null;
  status: string;
  // METADATA: Created at timestamp
  timestamp?: string | null;
  // METADATA: Updated at timestamp
  updatedAt?: string | null;
  // METADATA: Updated by user id
  updatedBy?: number | null;
  warehouseId: number;
}

// An exception code, for the API (`GET /exceptions/codes`).
export interface ExceptionCodeInfo {
  code: number;
  description: string;
  name: string;
  // What `refId` points at: LOT, LOAD, PALLET, ITEM, SHIFT_ASSIGNMENT, DOCK, CYCLE_COUNT, ORDER, WORK_TASK, WAVE, ADJUSTMENT, PICK, HOLD, TRANSFER, APPOINTMENT, TRAILER, TASK, USER, RETURN_ARRIVAL or RECALL
  refKind: string;
}

export interface ExceptionDto {
  // METADATA: Active flag
  active?: boolean | null;
  code: number;
  // METADATA: Created by user id
  createdBy?: number | null;
  id?: number | null;
  level: number;
  message: string;
  refId?: number | null;
  status: string;
  // METADATA: Created at timestamp
  timestamp?: string | null;
  // METADATA: Updated at timestamp
  updatedAt?: string | null;
  // METADATA: Updated by user id
  updatedBy?: number | null;
  warehouseId: number;
}

export interface ExceptionKpis {
  byCode: CodeCount[];
  // Open (NEW) exceptions at level 0
  errors: number;
  // Open exceptions at level 1
  warnings: number;
}

// Stock that arrived but wasn't on the ASN.
export interface ExtraDto {
  bestBy?: string | null;
  lotCode?: string | null;
  note?: string | null;
  // The new pallet's scan code; absent makes one (`X-` + load + number)
  palletScanCode?: string | null;
  // In the item's base unit
  qty: number;
  // For items tracked by serial from receipt (FULL): one per unit
  serials?: string[] | null;
  sku: string;
}

// The pallet and lot made for unexpected stock.
export interface ExtraResult {
  id: number;
  lotId: number;
  palletId: number;
  palletScanCode: string;
}

// A suggested min and max for a pick face, from demand.
export interface FaceSuggestion {
  abcClass: string;
  avgDailyUnits: number;
  // The max was lowered to what fits
  capped: boolean;
  faceId: number;
  // Base units that fit in the location, when its size and the unit's are known
  fitsUnits?: number | null;
  maxQty: number;
  // Now, in base units
  minQty: number;
  sku: string;
  storageId: number;
  storageName: string;
  // `avgDailyUnits` × `face_max_days`, rounded up, at most what fits
  suggestedMax: number;
  // `avgDailyUnits` × `face_min_days`, rounded up
  suggestedMin: number;
}

// A task the worker finished today.
export interface FinishedTask {
  actualSeconds?: number | null;
  finishedAt?: string | null;
  id: number;
  kind: string;
  standardSeconds?: number | null;
  status: string;
  title: string;
  units?: number | null;
}

// Someone who does floor work, and what they are doing.
export interface FloorWorker {
  // Clocked in now
  clockedIn: boolean;
  currentKind?: string | null;
  // When they started (or resumed) it
  currentSince?: string | null;
  // The task in progress, if any
  currentTaskId?: number | null;
  currentTitle?: string | null;
  id: number;
  // The kinds they may be given, in their order
  kinds: string[];
  name: string;
  // Tasks claimed or assigned to them, not yet started
  queued: number;
  role: string;
  // The regions they work; empty: all
  zones: string[];
}

// A carrier's free time in the yard.
export interface FreeHoursDto {
  // 0 to 72 hours
  detentionFreeHours: number;
}

export interface GateVisit {
  carrierCompanyId?: number | null;
  carrierName?: string | null;
  checkedInAt?: string | null;
  checkedOutAt?: string | null;
  containerType: string;
  driverLicense?: string | null;
  driverLicenseState?: string | null;
  driverName?: string | null;
  driverPhone?: string | null;
  id: number;
  loadIds: number[];
  notes?: string | null;
  plateNumber?: string | null;
  sealNumber?: string | null;
  status: string;
  trailerNumber?: string | null;
  warehouseId?: number | null;
}

// What a scanned GTIN is.
export interface GtinMatch {
  gtin: string;
  name: string;
  qtyInBase: number;
  sku: string;
  uomCode: string;
}

// One version of a record.
export interface HistoryEntry {
  // Who made the change (`updated_by`); 0 = the system
  changedBy?: number | null;
  changedByName?: string | null;
  detail?: string | null;
  // INSERT, UPDATE or DELETE
  operation: string;
  // The record's columns after the change (before it, for a delete)
  status?: string | null;
  versionAt?: string | null;
  versionId: number;
  warehouseId?: number | null;
}

export interface Hold {
  // SKU_DATE_RANGE: BEST_BY or RECEIVED, from and to inclusive
  dateField?: string | null;
  dateFrom?: string | null;
  dateTo?: string | null;
  id: number;
  lotCode?: string | null;
  // Lots of stock it covers now (0 once released)
  lots: number;
  note?: string | null;
  placedAt: string;
  placedBy: number;
  placedByName?: string | null;
  // The QC rule that placed it on receipt
  qcRuleId?: number | null;
  reason: string;
  // The recall that placed it
  recallId?: number | null;
  releaseNote?: string | null;
  releasedAt?: string | null;
  releasedByName?: string | null;
  // The lot, pallet or location id
  scopeId?: number | null;
  // What it covers, for people: "Lot L-1", "Location A-01", "SKU 1000 lot 24A"
  scopeLabel: string;
  // LOT, PALLET, LOCATION, SKU, SKU_LOT_CODE or SKU_DATE_RANGE
  scopeType: string;
  sku?: string | null;
  // ACTIVE or RELEASED
  status: string;
  // Base units it covers now
  units: number;
  // 0 = every warehouse
  warehouseId: number;
}

export interface HoldDto {
  // For SKU_DATE_RANGE: BEST_BY or RECEIVED
  dateField?: string | null;
  // For SKU_DATE_RANGE: YYYY-MM-DD, both included
  dateFrom?: string | null;
  dateTo?: string | null;
  // For SKU_LOT_CODE: the lot code (a lot's scan code), e.g. a recalled batch
  lotCode?: string | null;
  note?: string | null;
  // QC_PENDING, QC_FAILED, DAMAGE, RECALL, CUSTOMER, INVESTIGATION, TEMPERATURE, RETURN_PENDING,
  // RTV_PENDING or REFURBISH
  reason: string;
  // For LOT, PALLET and LOCATION: the lot, pallet or storage location id
  scopeId?: number | null;
  // LOT, PALLET, LOCATION, SKU, SKU_LOT_CODE or SKU_DATE_RANGE
  scopeType: string;
  // For SKU and SKU_LOT_CODE
  sku?: string | null;
  // For SKU, SKU_LOT_CODE and SKU_DATE_RANGE: one warehouse, or 0 / absent for every warehouse
  warehouseId?: number | null;
}

// The result of an order import.
export interface ImportResult {
  // Orders created, by number
  created: ImportedOrder[];
  // Order numbers that already exist in the warehouse (sent before), left as they are
  skipped: string[];
}

export interface ImportedOrder {
  id: number;
  orderNumber: string;
}

export interface IndirectActivity {
  // MEETING, TRAINING, CLEANING, EQUIPMENT, WAITING, BREAK or OTHER
  activity: string;
  endedAt?: string | null;
  id: number;
  note?: string | null;
  startedAt: string;
  userId: number;
  warehouseId: number;
}

export interface IndirectDto {
  activity: string;
  note?: string | null;
  // Default: the worker's warehouse
  warehouseId?: number | null;
}

export interface InspectionDto {
  lotId: number;
  note?: string | null;
  // For a failed REJECT rule: how many units to remove (default: the whole lot)
  rejectQty?: number | null;
  // For a FULL serial-tracked item, when part of the lot is rejected: the units to remove
  rejectSerials?: string[] | null;
  // One per checklist item
  results: CheckResult[];
}

export interface InventoryKpis {
  // Pallets received but not put away
  awaitingPutaway: number;
  // In-stock lots past their best-by date
  expired: number;
  lots: number;
  // Items with an open low-stock exception
  lowStockItems: number;
  // In-stock lots whose best-by date is within `best_by_date_warning_days`
  nearExpiry: number;
  // Units received or stored
  units: number;
}

// A ledger row, for the API.
export interface InventoryTransaction {
  // For a SKU's ledger: its stock on hand in this warehouse after this row
  balanceAfter?: number | null;
  createdAt: string;
  createdBy: number;
  createdByName?: string | null;
  // `qtyDelta` × `unitCost`
  extendedCost?: number | null;
  fromStatus?: string | null;
  fromStorageId?: number | null;
  fromStorageName?: string | null;
  id: number;
  lotId: number;
  note?: string | null;
  // How much the row is about: the size of the change, or the lot's quantity for a move
  qty: number;
  // The change in stock on hand (signed)
  qtyDelta: number;
  reasonCode?: string | null;
  refId?: number | null;
  // LOAD, PALLET, PICK, CYCLE_COUNT or EXCEPTION
  refType?: string | null;
  sku: string;
  toStatus?: string | null;
  toStorageId?: number | null;
  toStorageName?: string | null;
  // RECEIVE, PUTAWAY, MOVE, PICK, SHIP, COUNT or DISPOSE
  txnType: string;
  // The cost per base unit the row is valued at (design.md §16.10)
  unitCost?: number | null;
  warehouseId: number;
}

export interface Invitation {
  // Whether the link was emailed (needs SMTP_URL)
  emailed: boolean;
  expiresAt: string;
  // The page to set a password: `/invite/<token>`. Shown once; only its hash is kept.
  invitePath: string;
  message: string;
  userId: number;
  username: string;
}

export interface InviteDto {
  emailAddress: string;
  firstName: string;
  lastName: string;
}

export interface Item {
  defaultUom?: string | null;
  defaultUomDepth?: number | null;
  defaultUomHeight?: number | null;
  defaultUomWeight?: number | null;
  defaultUomWidth?: number | null;
  id?: number | null;
  imageId?: string | null;
  name: string;
  preferedVendorId?: number | null;
  preferedWarehouseId?: number | null;
  safetyStockQty?: number | null;
  safteyStockReorderQty?: number | null;
  sku: string;
  tempertureMax?: number | null;
  tempertureMin?: number | null;
  // What one unit is worth, for the valuation report
  unitCost?: number | null;
}

export interface ItemDto {
  defaultUom?: string | null;
  defaultUomDepth?: number | null;
  defaultUomHeight?: number | null;
  defaultUomWeight?: number | null;
  defaultUomWidth?: number | null;
  id?: number | null;
  imageId?: string | null;
  name: string;
  preferedVendorId?: number | null;
  preferedWarehouseId?: number | null;
  safetyStockQty?: number | null;
  safteyStockReorderQty?: number | null;
  sku: string;
  tempertureMax?: number | null;
  tempertureMin?: number | null;
  // What one unit is worth, for the valuation report
  unitCost?: number | null;
  // Units to add or update (`PATCH /items`); units not sent are kept. A new item without
  // units gets a base unit from `defaultUom`.
  uoms?: ItemUomDto[] | null;
}

// How an item is described to a carrier.
export interface ItemFreight {
  // NMFC class, 50 to 500
  freightClass?: string | null;
  hazmat?: boolean;
  // The shipping description of a hazardous item, e.g. "UN1993, Flammable liquid, n.o.s., 3, PG III"
  hazmatDescription?: string | null;
  // NMFC item number, e.g. 79300-07
  nmfcCode?: string | null;
  sku?: string;
}

// An item's units of measure, largest first (design.md §16.2).
// An item found by search: for pickers (the web app's item picker, design.md §9).
export interface ItemMatch {
  defaultUom?: string | null;
  name: string;
  // Units in stock (not shipped, expired or removed), in all warehouses or the one asked for
  onHand: number;
  sku: string;
}

export interface ItemSummary {
  // The item's ABC class in the warehouse (design.md §20.1); null for all warehouses or before a run
  abcClass?: string | null;
  // The soonest best-by date of the item's lots; none when no lot has one (non-perishables).
  bestByDate?: string | null;
  defaultUom?: string | null;
  defaultUomDepth?: number | null;
  defaultUomHeight?: number | null;
  defaultUomWeight?: number | null;
  defaultUomWidth?: number | null;
  // Units on hold (design.md §16.4)
  heldQty?: number;
  id: number;
  imageId?: string | null;
  itemQty: number;
  name: string;
  numOfLots: number;
  preferedVendorId?: number | null;
  preferedWarehouseId?: number | null;
  // The quantity in the item's units, e.g. "3 CS + 4 EA"
  qtyDisplay?: string | null;
  safetyStockQty?: number | null;
  safteyStockReorderQty?: number | null;
  sku: string;
  tempertureMax?: number | null;
  tempertureMin?: number | null;
  // What one unit is worth, for the valuation report
  unitCost?: number | null;
}

// One of an item's units.
export interface ItemUom {
  depth?: number | null;
  gtin?: string | null;
  height?: number | null;
  id: number;
  isBase: boolean;
  isPickingDefault: boolean;
  isReceivingDefault: boolean;
  name?: string | null;
  // How many base units one of these holds (1 for the base unit)
  qtyInBase: number;
  sku: string;
  // Short code, e.g. EA, CS, PL
  uomCode: string;
  // Weight and size of one of these; the base unit uses the item's own
  weight?: number | null;
  width?: number | null;
}

// A unit to save (`PUT /items/{sku}/uoms`, or `uoms` in `PATCH /items`).
export interface ItemUomDto {
  depth?: number | null;
  // GTIN-8, -12, -13 or -14 with a valid check digit
  gtin?: string | null;
  height?: number | null;
  isBase?: boolean;
  isPickingDefault?: boolean;
  isReceivingDefault?: boolean;
  name?: string | null;
  // How many base units one of these holds: 1 for the base unit, more for the others
  qtyInBase: number;
  // 1–16 letters, digits, `-` or `_`; stored in upper case
  uomCode: string;
  weight?: number | null;
  width?: number | null;
}

// One kind of work in a shift.
export interface KindPlan {
  // Scheduled workers who may do this kind
  ableWorkers: number;
  // What the same shift usually needs (the last four same weekdays)
  baselineHours: number;
  kind: string;
  lines: number;
  // The known work's hours at the expected utilization
  requiredHours: number;
  // Known work: tasks, units and lines
  tasks: number;
  units: number;
}

export interface KitStatusDto {
  // DONE: the assembly location scanned, checked when given
  assemblyScanCode?: string | null;
  // PICKING (release), DONE (complete) or CANCELLED
  status: string;
}

export interface KitWorkOrder {
  assemblyName: string;
  assemblyScanCode: string;
  assemblyStorageId: number;
  bomId: number;
  createdAt?: string | null;
  // BUILD or BREAK
  direction: string;
  dueAt?: string | null;
  finishedAt?: string | null;
  id: number;
  kitSku: string;
  lines: WorkOrderLine[];
  note?: string | null;
  qty: number;
  resultLotId?: number | null;
  sourceLotId?: number | null;
  // PLANNED, PICKING, BUILDING, DONE or CANCELLED
  status: string;
  tasksDone: number;
  // Its MOVE tasks not yet done
  tasksOpen: number;
  warehouseId: number;
}

export interface KitWorkOrderDto {
  assemblyStorageId: number;
  // BUILD (default) or BREAK
  direction?: string | null;
  dueAt?: string | null;
  kitSku: string;
  // BREAK: the kit lot to break
  lotId?: number | null;
  note?: string | null;
  qty: number;
  warehouseId: number;
}

// A KPI's definition, as the app shows it next to the number.
export interface KpiDefinition {
  // ratio or median
  aggregate: string;
  formula: string;
  higherIsBetter: boolean;
  id: string;
  name: string;
  // What the drill-down lists
  records: string;
  source: string;
  // percent, hours or per_hour
  unit: string;
}

// The records behind one day's value.
export interface KpiDrill {
  day: string;
  kpi: KpiDefinition;
  point: KpiPoint;
  records: KpiRecord[];
}

// A KPI's value for one bucket (a day, a week from its Monday, or a month from its first day).
export interface KpiPoint {
  // The bucket's first day, in the warehouse's time zone
  bucket: string;
  // Records behind it
  count: number;
  denominator: number;
  numerator: number;
  // None when the bucket has no records (no value, not zero)
  value?: number | null;
}

// A record behind a KPI value (the drill-down).
export interface KpiRecord {
  // When it counts (UTC), or the local day for snapshots
  at: string;
  denominator: number;
  // On-time shipment: the requested ship date
  due?: string | null;
  label?: string | null;
  numerator: number;
  refId: number;
  // ORDER, ORDER_LINE, PALLET, LOAD, WORK_TASK, CYCLE_COUNT, APPOINTMENT or WAREHOUSE
  refType: string;
}

// Every KPI for a warehouse and range (`GET /kpis`).
export interface KpiReport {
  from: string;
  // day, week or month
  grain: string;
  kpis: KpiSeries[];
  timeZone: string;
  to: string;
  warehouseId: number;
}

// One KPI over a range.
export interface KpiSeries {
  higherIsBetter: boolean;
  kpi: string;
  name: string;
  points: KpiPoint[];
  // good, warning or bad: the total against the target and warning level (None without a target)
  status?: string | null;
  target?: number | null;
  // The whole range, from its records
  total: KpiPoint;
  unit: string;
  warning?: number | null;
}

// A KPI's target and warning level for a warehouse.
export interface KpiTarget {
  higherIsBetter: boolean;
  kpi: string;
  name: string;
  // The warehouse it is set for (0 = the default for every warehouse)
  setFor?: number | null;
  target?: number | null;
  unit: string;
  warning?: number | null;
}

export interface KpiTargetDto {
  kpi: string;
  // Both empty removes the warehouse's target
  target?: number | null;
  // 0 = the default for every warehouse
  warehouseId?: number;
  warning?: number | null;
}

// One bar code on the label.
export interface LabelBarcode {
  // What the bar code holds. A GS1-128 bar code starts with FNC1 (implied) and has an ASCII
  // group separator (0x1D) as FNC1 after each variable-length element but the last
  data: string;
  // GS1-128 (true) or plain Code 128
  gs1: boolean;
  // The line printed under it, e.g. "(00) 112345670000000017"
  text: string;
}

export interface LabelDto {
  // Give the pallet a new LPN even though it has a code (one that won't scan). Without it a
  // pallet with a code gets its label reprinted.
  replace?: boolean;
}

// What is on a labelled pallet, by item and lot.
export interface LabelLine {
  bestBy?: string | null;
  itemName?: string | null;
  lotCode?: string | null;
  // Base units
  qty: number;
  sku: string;
}

export interface LaborPlan {
  breakMinutes: number;
  computedAt: string;
  from: string;
  // What it was over the last four weeks (§21.2), for comparison; none without timed work
  historicalUtilization?: number | null;
  shifts: ShiftPlan[];
  to: string;
  // Hours of known work that falls in no shift of the period (no shift scheduled for it)
  unplacedHours: number;
  // The utilization the plan assumes, as a percentage
  utilization: number;
  warehouseId: number;
}

export interface LaborStandard {
  baseSeconds: number;
  effectiveFrom: string;
  endedAt?: string | null;
  id: number;
  kind: string;
  // Seconds per metre walked
  perDistanceSeconds: number;
  perLineSeconds: number;
  perUnitSeconds: number;
  // HISTORICAL: the tasks it was worked out from; 0 for a starting point
  samples: number;
  // ENGINEERED or HISTORICAL
  source: string;
  // 0: every warehouse
  warehouseId: number;
}

// A manager's (ENGINEERED) standard for a kind (`PUT /labor/standards`).
export interface LaborStandardDto {
  baseSeconds?: number;
  // Remove the engineered standard: the historical one applies again
  clear?: boolean;
  kind: string;
  perDistanceSeconds?: number;
  perLineSeconds?: number;
  perUnitSeconds?: number;
  // 0: every warehouse
  warehouseId?: number;
}

// The standards for a warehouse: the one in use for each kind, and every one there has been
// (its own and the all-warehouse ones), newest first.
export interface LaborStandards {
  history: LaborStandard[];
  inUse: LaborStandard[];
  warehouseId: number;
}

// The check's answer: problems, and the location diff.
export interface LayoutCheck {
  // No errors, and no location to be removed is in use
  canPublish: boolean;
  diff: LocationDiff;
  problems: Problem[];
}

// A version with its objects.
export interface LayoutDetail {
  objects: LayoutObject[];
  version: LayoutVersion;
}

// A layout written out to reuse in another building. Links to docks and hand-made locations
// are dropped on import, and the objects get new keys.
export interface LayoutExport {
  clearHeight?: number;
  floorDepth: number;
  floorWidth: number;
  // Always `open-wms-layout`
  format: string;
  // 1
  formatVersion: number;
  objects: LayoutObject[];
  units: string;
}

// An object on a plan. (x, y) is the top-left of its footprint on the floor, in millimetres;
// `width` and `depth` are its own size before rotation, so at 90° or 270° the footprint is
// `depth` wide and `width` deep.
export interface LayoutObject {
  depth: number;
  height?: number;
  // ZONE, RACK_RUN, SHELF_UNIT, FLOOR_BLOCK, AISLE, DOCK_DOOR, STAGING_LANE, QUARANTINE_AREA, WALL, COLUMN or SPACE
  kind: string;
  name?: string;
  // Stays the same when the version is copied, so generated locations keep their rows
  objectKey: string;
  // The kind's settings (see `Props`)
  props?: Record<string, unknown>;
  // The storage region of its locations; a generating object without one takes its zone's
  region?: string | null;
  // 0, 90, 180 or 270, clockwise
  rotation?: number;
  width: number;
  x: number;
  y: number;
}

// The size of a warehouse's floor map.
export interface LayoutSizeDto {
  // In inches
  layoutHeight: number;
  // In inches
  layoutWidth: number;
}

// An object an admin saved to place again.
export interface LayoutTemplate {
  depth: number;
  height: number;
  id: number;
  kind: string;
  name: string;
  props: Record<string, unknown>;
  warehouseId: number;
  width: number;
}

export interface LayoutTemplateDto {
  depth: number;
  height?: number;
  kind: string;
  name: string;
  props?: Record<string, unknown>;
  width: number;
}

// A version of a warehouse's layout, without its objects.
export interface LayoutVersion {
  basedOn?: number | null;
  // Millimetres; 0 when not set
  clearHeight: number;
  createdAt?: string | null;
  createdBy: number;
  // Millimetres
  floorDepth: number;
  // Millimetres
  floorWidth: number;
  id: number;
  note?: string | null;
  publishedAt?: string | null;
  publishedBy?: number | null;
  // Bumped by every draft save; send it back with the next save
  revision: number;
  // DRAFT, PUBLISHED or ARCHIVED
  status: string;
  // How sizes are shown: FT or M. They are always stored in millimetres.
  units: string;
  updatedAt?: string | null;
  version: number;
  warehouseId: number;
}

// A SKU's stock on hand in one warehouse, from the ledger and from the lots (they should match).
export interface LedgerBalance {
  ledger: number;
  onHand: number;
  warehouseId: number;
}

// How a value reads: NONE (nothing to flag), OK, WARN or ALERT.
export type Level = 'NONE' | 'OK' | 'WARN' | 'ALERT';

// Who is doing what right now.
export interface LiveWorker {
  activity?: IndirectActivity | null;
  // Clocked in since; none when not clocked in (but working)
  clockedInAt?: string | null;
  // Minutes with nothing going on; none while busy
  idleMinutes?: number | null;
  // Their last task event, or when they clocked in or ended an activity
  lastEventAt?: string | null;
  name: string;
  taskId?: number | null;
  taskKind?: string | null;
  // When they started (or resumed) it
  taskSince?: string | null;
  // How long it should take, by the standard in use
  taskStandardSeconds?: number | null;
  taskTitle?: string | null;
  // Today so far
  today: PerformanceRow;
  userId: number;
}

export interface Load {
  // METADATA: Active flag
  active?: boolean | null;
  actualDelivery?: string | null;
  // The carrier company bringing or taking the load
  carrierCompanyId?: number | null;
  // The carrier's name, for display
  carrierName?: string | null;
  // When the load finished (status `COMPLETED`)
  completedAt?: string | null;
  // METADATA: Created at timestamp
  createdAt?: string | null;
  // METADATA: Created by user id
  createdBy?: number | null;
  customerAddressId?: number | null;
  dockId?: number | null;
  // The dock's name, for display
  dockName?: string | null;
  expectedDelivery: string;
  // Always set on a stored row: the schema says so, for the clients (design.md §24.4)
  id: number;
  // The statuses the load can move to next (see `status.rs`); filled in by the service
  nextStatuses?: string[];
  numberOfPallets?: number | null;
  referenceNumber: string;
  status: string;
  type: string;
  // METADATA: Updated at timestamp
  updatedAt?: string | null;
  // METADATA: Updated by user id
  updatedBy?: number | null;
  // The vendor sending a receiving load (design.md §19.2)
  vendorCompanyId?: number | null;
  // The vendor's name, for display
  vendorName?: string | null;
  warehouseId: number;
}

export interface LoadCarrierDto {
  // A carrier company, or null to clear
  carrierCompanyId?: number | null;
}

// Data Transfer Object for Load
export interface LoadDto {
  // METADATA: Active flag
  active?: boolean | null;
  // When the load was actually delivered
  actualDelivery?: string | null;
  // The carrier company (`companies.is_carrier`) bringing or taking the load
  carrierCompanyId?: number | null;
  // METADATA: Created at timestamp
  createdAt?: string | null;
  // METADATA: Created by user id
  createdBy?: number | null;
  // The customer address id where the load is to be delivered or picked up
  customerAddressId?: number | null;
  // The dock id where the load is to be delivered or picked up
  dockId?: number | null;
  // When the load is expected to be delivered
  expectedDelivery: string;
  // The unique identifier for the load
  id?: number | null;
  numberOfPallets?: number | null;
  // Customer specified reference number for the load, not guaranteed to be unique
  referenceNumber?: string;
  // The status of the load (see `LoadStatus`). Ignored on create: new loads are `SCHEDULED`.
  status?: string;
  type: string;
  // METADATA: Updated at timestamp
  updatedAt?: string | null;
  // METADATA: Updated by user id
  updatedBy?: number | null;
  // The vendor company (`companies.is_vendor`) sending a receiving load; its receipt report goes to it (design.md §19.2)
  vendorCompanyId?: number | null;
  // The warehouse id where the load is to be delivered or picked up
  warehouseId: number;
}

export interface LoadKpis {
  cancelled: number;
  completed: number;
  // Open and past their expected time
  late: number;
  // Neither completed nor cancelled
  open: number;
  // Loads expected today
  total: number;
}

export interface LoadLine {
  // Quantity in pending or picked picks
  allocated: number;
  id: number;
  loadId: number;
  // The item's name
  name?: string | null;
  orderId?: number | null;
  // The order line this load line ships, if it was planned from an order (design.md §17.2)
  orderLineId?: number | null;
  orderNumber?: string | null;
  // Quantity picked onto pallets
  picked: number;
  qty: number;
  sku: string;
}

// One SKU and quantity a shipping load must carry.
export interface LoadLineDto {
  // A GTIN instead of (or as well as) the SKU: a case barcode gives the item and the case
  gtin?: string | null;
  // In `uom`, or the base unit; stored in the base unit
  qty: number;
  // May be left empty when `gtin` is given
  sku?: string;
  // The unit the quantity is in (e.g. CS); absent means the item's base unit
  uom?: string | null;
}

// A load during a shift, with the workers scheduled to it.
export interface LoadSchedule {
  dockName?: string | null;
  endTime?: string | null;
  expectedDelivery: string;
  loadId: number;
  loadType: string;
  numberOfPallets: number;
  referenceNumber: string;
  // When the work on the load is scheduled to start and end (`None` until scheduled)
  startTime?: string | null;
  status: string;
  workers: AssignedWorker[];
}

// Moves a load to another status.
export interface LoadStatusDto {
  // SCHEDULED, IN_TRANSIT, PICKING, AT_DOCK, UNLOADING, LOADING, COMPLETED or CANCELLED
  status: string;
}

export interface LoadVendorDto {
  // A vendor company, or null to clear
  vendorCompanyId?: number | null;
}

// Location attributes slotting uses, set in bulk.
export interface LocationAttributesDto {
  // CSV with a header: `location` (name or scan code) and any of `level_height`, `max_weight`,
  // `slottable` (true/false), `pick_sequence`. An empty cell clears the value.
  csv: string;
  warehouseId: number;
}

// A location's travel cost, as the UI shows it.
export interface LocationCost {
  // Distance to the nearest outbound dock (MAP) or pick sequence (SEQUENCE); null when unknown
  base?: number | null;
  // base + goldenPenalty; null when the base is unknown
  cost?: number | null;
  faceSku?: string | null;
  goldenPenalty: number;
  inGoldenZone?: boolean | null;
  levelHeight?: number | null;
  maxWeight?: number | null;
  name: string;
  slottable: boolean;
  storageId: number;
  storageRegion?: string | null;
}

// What publishing would do to the warehouse's locations.
export interface LocationDiff {
  added: DiffAdded[];
  changed: DiffChanged[];
  removed: DiffRemoved[];
  // Locations that keep their row and change nothing
  unchanged: number;
}

// One location's value.
export interface LocationOverlay {
  // The value in words, e.g. "3 of 4 pallets", "expires in 5 days"
  label: string;
  level: Level;
  name: string;
  // The layout object it belongs to: the one that generated it, or the SPACE object it is placed as
  objectKey?: string | null;
  slot?: SlotRef | null;
  storageId: number;
  value: number;
}

// One location's use.
export interface LocationSpace {
  // Shelf volume; null when the location's size isn't known
  cubeCapacity?: number | null;
  // Base units stored here whose size isn't known (not in `cubeUsed`)
  cubeUnknownUnits: number;
  cubeUsed: number;
  empty: boolean;
  name: string;
  positionsCapacity: number;
  positionsUsed: number;
  spaceType: string;
  storageId: number;
  // '' when not set
  storageRegion: string;
  // Base units stored here whose weight isn't known
  weightUnknownUnits: number;
  weightUsed: number;
}

export interface LoginRequestDto {
  password: string;
  username: string;
}

export interface LoginResponseDto {
  // Seconds until the access token expires: refresh before then.
  expiresIn: number;
  // What the user may do (design.md §15.2)
  permissions: Permission[];
  // The refresh token, for handhelds and other API clients; the web app gets it as an
  // HttpOnly cookie instead (design.md §24.1).
  refreshToken?: string | null;
  status: string;
  // The tenant the token is for
  tenant: string;
  token: string;
  user: User;
}

export interface Lot {
  // Always set on a stored row: the schema says so, for the clients (design.md §24.4)
  id: number;
  itemBestByDate?: string | null;
  itemQty: number;
  palletId: number;
  scanCode?: string | null;
  sku: string;
  status: string;
  storageId?: number | null;
  warehouseId?: number | null;
}

// What arrived of one expected lot.
export interface LotCountDto {
  // Why they are damaged (needed with `qtyDamaged`), e.g. "Crushed"
  damageReason?: string | null;
  // The damaged units' serials (FULL items with `qtyDamaged`)
  damagedSerials?: string[] | null;
  lotId: number;
  note?: string | null;
  // Damaged units; they are split off onto their own lot, on a DAMAGE hold
  qtyDamaged?: number;
  // Good units received
  qtyReceived: number;
  // For items tracked by serial from receipt (FULL): the serials that arrived, good and
  // damaged. Not needed when every registered serial arrived.
  serials?: string[] | null;
}

export interface LotDto {
  // A GTIN instead of (or as well as) the SKU: a case barcode gives the item and the case
  gtin?: string | null;
  // Why the lot is on hold, if it is (responses only; design.md §16.4)
  holds?: string[] | null;
  // Always set in a response (design.md §24.4)
  id: number;
  itemBestByDate?: string | null;
  // In `uom`, or the base unit; stored in the base unit
  itemQty: number;
  palletId?: number | null;
  // The quantity in the item's units, e.g. "3 CS + 4 EA" (responses only)
  qtyDisplay?: string | null;
  scanCode?: string | null;
  // May be left empty when `gtin` is given
  sku?: string;
  status?: string | null;
  storageId?: number | null;
  // What one base unit cost (design.md §16.10); absent means the item's standard cost
  unitCost?: number | null;
  // The unit the quantity is in (e.g. CS); absent means the item's base unit
  uom?: string | null;
  warehouseId?: number | null;
}

// A load's manifest: for a shipping load it is also the bill of lading (the warehouse ships to
// the customer); for a receiving load the warehouse is the consignee.
export interface Manifest {
  customer?: ManifestAddress | null;
  lines: ManifestLine[];
  load: ManifestLoad;
  totalPallets: number;
  totalUnits: number;
  totalWeight?: number | null;
  warehouse?: ManifestAddress | null;
}

export interface ManifestAddress {
  city?: string | null;
  contactName?: string | null;
  contactPhone?: string | null;
  country?: string | null;
  name?: string | null;
  postalCode?: string | null;
  state?: string | null;
  street1?: string | null;
  street2?: string | null;
}

export interface ManifestDto {
  // As on the labels, e.g. USPS or UPS
  carrier: string;
  warehouseId: number;
}

export interface ManifestLine {
  bestBy?: string | null;
  lotId: number;
  name?: string | null;
  palletId: number;
  palletScanCode?: string | null;
  qty: number;
  sku: string;
  status: string;
  uom?: string | null;
  // Unit weight × quantity, when the item has a weight
  weight?: number | null;
}

export interface ManifestLoad {
  actualDelivery?: string | null;
  // The carrier (design.md §15.6)
  carrierName?: string | null;
  completedAt?: string | null;
  dockName?: string | null;
  expectedDelivery?: string | null;
  id: number;
  loadType: string;
  referenceNumber?: string | null;
  status: string;
}

export interface Mantainance {
  // METADATA: Active flag
  active?: boolean | null;
  assignedAt?: string | null;
  assignedBy?: number | null;
  assignedTo?: number | null;
  // METADATA: Created at timestamp
  createdAt?: string | null;
  // METADATA: Created by user id
  createdBy?: number | null;
  description: string;
  // Whether a photo was attached (`GET /api/maintenance/{id}/photo`)
  hasPhoto: boolean;
  id: number;
  issueType: string;
  priority: string;
  resolvedAt?: string | null;
  resolvedBy?: number | null;
  resolvedNotes?: string | null;
  status: string;
  // METADATA: Updated at timestamp
  updatedAt?: string | null;
  // METADATA: Updated by user id
  updatedBy?: number | null;
  warehouseId: number;
}

export interface MantainanceDto {
  // METADATA: Active flag
  active?: boolean | null;
  assignedAt?: string | null;
  assignedBy?: number | null;
  assignedTo?: number | null;
  // METADATA: Created at timestamp
  createdAt?: string | null;
  // METADATA: Created by user id
  createdBy?: number | null;
  description: string;
  id?: number | null;
  issueType: string;
  priority: string;
  resolvedAt?: string | null;
  resolvedBy?: number | null;
  resolvedNotes?: string | null;
  // Ignored on create: new issues are always `OPEN`.
  status?: string;
  // METADATA: Updated at timestamp
  updatedAt?: string | null;
  // METADATA: Updated by user id
  updatedBy?: number | null;
  warehouseId: number;
}

// A storage space as drawn on the map.
export interface MapStorage {
  capacity: number;
  id: number;
  // The layout object it was generated from, if any (design.md §25)
  layoutObjectKey?: string | null;
  mapHeight?: number | null;
  mapWidth?: number | null;
  mapX?: number | null;
  mapY?: number | null;
  name: string;
  // Pallets stored in it now
  occupied: number;
  scanCode: string;
  spaceType?: string | null;
  storageRegion?: string | null;
  temperature?: number | null;
}

// The caller, with what they may do.
export interface MeDto {
  isWorker: boolean;
  permissions: Permission[];
  tenant: string;
  user: User;
}

export interface MobileShift {
  active: boolean;
  createdAt: string;
  createdBy: number;
  endTime: string;
  id: number;
  shiftNumber: number;
  startTime: string;
  updatedAt: string;
  updatedBy: number;
  warehouseId: number;
}

export interface MobileWorker {
  allowedEarlyClockInMin?: number | null;
  clockIn?: string | null;
  clockOut?: string | null;
  defaultWarehouseId: number;
  emailAddress: string;
  firstName: string;
  lastName: string;
  nextOrCurrentShiftId?: number | null;
  role: string;
  shiftEnd?: string | null;
  shiftStart?: string | null;
  userId: number;
  username: string;
  workerId: number;
}

// A move done at once (`POST /inventory/moves`). Give exactly one of `lotId`, `palletId` or
// `storageId` (everything stored in that location).
export interface MoveDto {
  lotId?: number | null;
  note?: string | null;
  palletId?: number | null;
  // For a lot: how much (base units); the whole lot when left out. Part of a lot is split off.
  qty?: number | null;
  // For serialized items (design.md §16.8): the serials moved, when part of a lot moves
  serials?: string[] | null;
  // Move everything stored in this location
  storageId?: number | null;
  // For a lot: put it onto this pallet, already in the destination (else a new pallet, unless
  // the lot moves whole and is alone on its pallet)
  toPalletScanCode?: string | null;
  // Where it goes
  toStorageScanCode: string;
}

// The result of a move.
export interface MoveResult {
  // The lots now in the destination (a split lot under its new id)
  lots: MovedLot[];
  to: StorageLocation;
}

// A MOVE or REPLENISH task.
export interface MoveTask {
  assignedTo?: number | null;
  assignedToName?: string | null;
  createdAt?: string | null;
  finishedAt?: string | null;
  fromStorageId?: number | null;
  fromStorageName?: string | null;
  fromStorageScanCode?: string | null;
  id: number;
  // MOVE or REPLENISH
  kind: string;
  lotId?: number | null;
  lotScanCode?: string | null;
  note?: string | null;
  // For a whole-pallet move
  palletId?: number | null;
  // The pallet to take (the lot's, or the one moved whole)
  palletScanCode?: string | null;
  // 1 (most urgent) to 5
  priority: number;
  // Base units, for a lot (the whole lot when it was created without one)
  qty?: number | null;
  refId?: number | null;
  // PICK_FACE (replenishment), KIT_WORK_ORDER or CROSS_DOCK (clearing a lane)
  refType?: string | null;
  sku?: string | null;
  // OPEN, ASSIGNED, IN_PROGRESS, DONE or CANCELLED
  status: string;
  // Where it goes; empty = wherever the worker scans
  toStorageId?: number | null;
  toStorageName?: string | null;
  toStorageScanCode?: string | null;
  warehouseId: number;
}

// A move task to create (`POST /tasks/moves`). Give `lotId` or `palletId`.
export interface MoveTaskDto {
  lotId?: number | null;
  note?: string | null;
  palletId?: number | null;
  // 1 (most urgent) to 5; 3 when left out
  priority?: number | null;
  // For a lot, base units (the whole lot when left out)
  qty?: number | null;
  // Where it goes; left out, the worker chooses
  toStorageId?: number | null;
}

// A lot after a move.
export interface MovedLot {
  lotId: number;
  palletId: number;
  palletScanCode?: string | null;
  qty: number;
  sku: string;
}

// "My day" on the handheld: today's numbers, the activity going on and the tasks finished.
export interface MyDay {
  activity?: IndirectActivity | null;
  clockedInAt?: string | null;
  // The latest first, at most 50
  finished: FinishedTask[];
  today: PerformanceRow;
}

export interface NestDto {
  parentLpn: string;
}

// Creating containers: `count` new LPNs, optionally inside a pallet.
export interface NewContainersDto {
  // PALLET, CASE, TOTE or CARTON
  containerType: string;
  // 1 to 100; 1 when left out
  count?: number | null;
  // Put them in this pallet
  parentLpn?: string | null;
  warehouseId: number;
}

// Opens a draft: a copy of the published version, or of the version named.
export interface NewDraftDto {
  fromVersionId?: number | null;
}

export interface NewTenantDto {
  // The tenant's first admin, who gets an invitation to set a password
  adminEmail: string;
  // 1-32 lowercase letters, digits or dashes; what users type as their organization
  code: string;
  // A SQLite URL; empty: a new file `<code>.db` in TENANT_DATA_DIR
  databaseUrl?: string | null;
  name: string;
}

// A new user (`POST /api/users`).
export interface NewUserDto {
  emailAddress: string;
  firstName: string;
  lastName: string;
  password: string;
  role: string;
  username: string;
}

// An entry in the in-app feed.
export interface Notification {
  code: number;
  createdAt?: string | null;
  exceptionId: number;
  id: number;
  level: number;
  message: string;
  readAt?: string | null;
  warehouseId: number;
}

// The feed: the latest entries and how many are unread.
export interface NotificationFeed {
  items: Notification[];
  unread: number;
}

// A layout object's locations rolled up: a ratio for occupancy and replenishment, the lowest
// for expiry, otherwise the sum.
export interface ObjectOverlay {
  label: string;
  // The worst level among its locations (for OCCUPANCY, from the object's overall percentage)
  level: Level;
  // How many of its locations have a value
  locations: number;
  objectKey: string;
  value: number;
}

export interface OnTimeReport {
  from: string;
  // carrier, vendor or week
  groupBy: string;
  rows: OnTimeRow[];
  to: string;
  total: OnTimeRow;
}

export interface OnTimeRow {
  appointments: number;
  early: number;
  key: string;
  label: string;
  late: number;
  noShow: number;
  onTime: number;
  // Early or on time, of those that came or didn't (cancelled left out), percent
  onTimePct?: number | null;
}

export interface OpenCartonDto {
  // Absent: a carton of no standard type (enter its size when closing)
  cartonTypeId?: number | null;
  orderId: number;
}

// A receiving load at a dock, with its pallets still to receive.
export interface OpenLoad {
  dockName?: string | null;
  loadId: number;
  pallets: OpenPallet[];
  referenceNumber?: string | null;
  status: string;
}

// A pallet still to receive, for labelling.
export interface OpenPallet {
  // E.g. "10 × 1000-1000-01, 5 × 2000-2000-02"
  contents: string;
  loadId: number;
  palletId: number;
  // Its code now (may be blank or a vendor's code that won't scan)
  scanCode?: string | null;
  units: number;
}

export interface Order {
  carrierCompanyId?: number | null;
  // The carrier's name, for display
  carrierName?: string | null;
  createdAt?: string | null;
  customerCompanyId?: number | null;
  // The customer's name, for display
  customerName?: string | null;
  customerPo?: string | null;
  deliveryInstructions?: string | null;
  holdReason?: string | null;
  id: number;
  notes?: string | null;
  orderNumber: string;
  // 1 (most urgent) to 5
  priority: number;
  qtyAllocated: number;
  // Sum over the lines, in base units
  qtyOrdered: number;
  // In closed or loaded cartons
  qtyPacked: number;
  qtyPicked: number;
  qtyPlanned: number;
  qtyShipped: number;
  requestedDeliveryDate?: string | null;
  requestedShipDate?: string | null;
  serviceLevel?: string | null;
  // LTL, FTL, PARCEL or PICKUP
  shipMethod?: string | null;
  shipToAddress1?: string | null;
  shipToAddress2?: string | null;
  shipToCity?: string | null;
  shipToCountry?: string | null;
  shipToEmail?: string | null;
  shipToName?: string | null;
  shipToPhone?: string | null;
  shipToPostalCode?: string | null;
  shipToState?: string | null;
  // NEW, ALLOCATED, PICKING, PICKED, PARTIALLY_SHIPPED, SHIPPED, ON_HOLD or CANCELLED
  status: string;
  updatedAt?: string | null;
  warehouseId: number;
}

// Hold, release or cancel an order.
export interface OrderActionDto {
  // HOLD, RELEASE or CANCEL
  action: string;
  // Why (kept with a hold)
  reason?: string | null;
}

export interface OrderDetail {
  lines: OrderLine[];
  loads: OrderLoad[];
  order: Order;
}

// A new order, or the full new state of one being edited.
export interface OrderDto {
  // A company that is a carrier
  carrierCompanyId?: number | null;
  // A company that is a customer
  customerCompanyId?: number | null;
  customerPo?: string | null;
  // For the carrier, printed on the bill of lading (design.md §17.7)
  deliveryInstructions?: string | null;
  lines: OrderLineDto[];
  notes?: string | null;
  // Unique per warehouse; sending the same number again is a 409, so an ERP can resend safely
  orderNumber: string;
  // 1 (most urgent) to 5; default 3
  priority?: number | null;
  requestedDeliveryDate?: string | null;
  requestedShipDate?: string | null;
  serviceLevel?: string | null;
  // LTL, FTL, PARCEL or PICKUP
  shipMethod?: string | null;
  shipToAddress1?: string | null;
  shipToAddress2?: string | null;
  shipToCity?: string | null;
  shipToCountry?: string | null;
  shipToEmail?: string | null;
  shipToName?: string | null;
  shipToPhone?: string | null;
  shipToPostalCode?: string | null;
  shipToState?: string | null;
  warehouseId: number;
}

export interface OrderLine {
  id: number;
  lineNumber: number;
  // Only this lot (scan code) may be picked
  lotScanCode?: string | null;
  // Only lots with at least this many days before their best-by date may be picked
  minDaysToExpiry?: number | null;
  // The item's name
  name?: string | null;
  orderId: number;
  // In pending or picked picks
  qtyAllocated: number;
  // The ordered quantity in the item's units, e.g. "2 PL + 6 CS"
  qtyDisplay?: string | null;
  // In the item's base unit
  qtyOrdered: number;
  // In closed or loaded cartons (design.md §17.4)
  qtyPacked: number;
  qtyPicked: number;
  // On open or completed shipping loads (a completed load counts what it shipped)
  qtyPlanned: number;
  // Picked onto loads that have completed
  qtyShipped: number;
  sku: string;
}

export interface OrderLineDto {
  // A GTIN instead of the SKU (gives the item and the unit)
  gtin?: string | null;
  lotScanCode?: string | null;
  minDaysToExpiry?: number | null;
  // In `uom`, or the item's base unit
  qty: number;
  // May be left empty when `gtin` is given
  sku?: string;
  // A unit of the item (e.g. CS); absent means the base unit
  uom?: string | null;
}

// A load an order is planned onto.
export interface OrderLoad {
  expectedDelivery: string;
  loadId: number;
  // How much of the order is planned onto this load
  qty: number;
  referenceNumber: string;
  status: string;
}

// A queued webhook delivery.
export interface OutboxEntry {
  attempts: number;
  createdAt?: string | null;
  event: string;
  id: number;
  lastError?: string | null;
  nextAttemptAt?: string | null;
  // PENDING, SENT or DEAD
  status: string;
  webhookId: number;
  webhookName: string;
}

// One overlay for a warehouse.
export interface Overlay {
  generatedAt: string;
  kind: string;
  // Locations with something to show (every location with a capacity, for OCCUPANCY)
  locations: LocationOverlay[];
  // The largest location value, to scale a heat map
  max: number;
  objects: ObjectOverlay[];
  period?: string | null;
  // What `value` counts: "%", "days", "picks", "items", "lots" or "currency"
  unit: string;
}

export interface PackItemDto {
  // How many of what was scanned; default 1
  qty?: number | null;
  // The SKU, a GTIN of the item (its units count) or a lot code
  scan: string;
}

// An order line's picked stock and how much of it is packed.
export interface PackLine {
  lineNumber: number;
  name?: string | null;
  orderLineId: number;
  qtyOrdered: number;
  // In cartons (open or closed)
  qtyPacked: number;
  // Picked, on loads not shipped or cancelled
  qtyPicked: number;
  qtyToPack: number;
  sku: string;
}

// An order found at the packing station.
export interface PackableOrder {
  orderId: number;
  orderNumber: string;
  status: string;
  warehouseId: number;
}

export interface PackingList {
  cartonCount: number;
  cartons: PackingListCarton[];
  customerPo?: string | null;
  deliveryInstructions?: string | null;
  lines: PackingListLine[];
  loadId?: number | null;
  loadReference?: string | null;
  // Picked but not in a carton (shipped on the pallet)
  loose: PackingListItem[];
  orderId: number;
  orderNumber: string;
  shipFrom?: ManifestAddress | null;
  shipTo: ManifestAddress;
  totalUnits: number;
}

export interface PackingListCarton {
  contents: PackingListItem[];
  height?: number | null;
  length?: number | null;
  // 1, 2, … of `cartonCount`
  number: number;
  sscc?: string | null;
  trackingNumber?: string | null;
  weight?: number | null;
  width?: number | null;
}

export interface PackingListItem {
  bestBy?: string | null;
  lotScanCode?: string | null;
  name?: string | null;
  qty: number;
  sku: string;
}

export interface PackingListLine {
  lineNumber: number;
  name?: string | null;
  qtyOrdered: number;
  // On this list
  qtyShipped: number;
  sku: string;
}

export interface PackingView {
  cartons: Carton[];
  lines: PackLine[];
  orderId: number;
  orderNumber: string;
  shipToName?: string | null;
  status: string;
  // Cartons suggested for what is still to pack; the packer may choose others
  suggested: SuggestedCarton[];
  // SKUs with no size or weight, so the suggestion and weight check can't count them
  unmeasuredSkus: string[];
  warehouseId: number;
}

export interface Pallet {
  // METADATA: Active flag
  active?: boolean | null;
  // METADATA: Created at timestamp
  createdAt?: string | null;
  // METADATA: Created by user id
  createdBy?: number | null;
  // Always set on a stored row: the schema says so, for the clients (design.md §24.4)
  id: number;
  loadId?: number | null;
  scanCode: string;
  // METADATA: Updated at timestamp
  updatedAt?: string | null;
  // METADATA: Updated by user id
  updatedBy?: number | null;
  warehouseId?: number | null;
}

export interface PalletDto {
  // Always set in a response (design.md §24.4)
  id: number;
  loadId?: number | null;
  lots: LotDto[];
  scanCode: string;
  warehouseId?: number | null;
}

// A pallet's label (design.md §19.4).
export interface PalletLabel {
  // Top to bottom
  barcodes: LabelBarcode[];
  bestBy?: string | null;
  // PALLET, CASE, TOTE or CARTON
  containerType: string;
  count?: number | null;
  countUom?: string | null;
  // GS1_128 or CODE128 (CODE128 when the LPN isn't an SSCC)
  format: string;
  // 14 digits; with `gtinAi` 01 (the pallet is one trade unit) or 02 (with `count` of them)
  gtin?: string | null;
  gtinAi?: string | null;
  itemName?: string | null;
  lines: LabelLine[];
  loadId?: number | null;
  loadReference?: string | null;
  // When every lot on it has the same one
  lotCode?: string | null;
  // The pallet's scan code
  lpn: string;
  message: string;
  palletId: number;
  // Base units in all
  qty: number;
  // E.g. "4 CS" or "2 CS + 3 EA", when the pallet holds one item
  qtyDisplay?: string | null;
  // The code the new LPN replaced, when it was relabelled now
  replacedCode?: string | null;
  // The item, when the pallet holds one
  sku?: string | null;
  // The LPN when it is an SSCC-18
  sscc?: string | null;
  vendorName?: string | null;
  warehouseId?: number | null;
  warehouseName?: string | null;
}

// A ship-from or ship-to address, as the provider takes it.
export interface ParcelAddress {
  city?: string | null;
  country?: string | null;
  email?: string | null;
  name?: string | null;
  phone?: string | null;
  state?: string | null;
  street1?: string | null;
  street2?: string | null;
  zip?: string | null;
}

export interface ParcelManifest {
  carrier: string;
  count: number;
  manifestId: string;
  // The form the driver scans, from the provider
  manifestUrl?: string | null;
  trackingNumbers: string[];
}

// A carton's parcel shipment (without the label file).
export interface ParcelShipment {
  carrier?: string | null;
  cartonId: number;
  createdAt?: string | null;
  currency?: string | null;
  deliveredAt?: string | null;
  deliveryDate?: string | null;
  hasLabel: boolean;
  id: number;
  loadId?: number | null;
  manifestUrl?: string | null;
  manifestedAt?: string | null;
  orderId: number;
  orderNumber: string;
  provider: string;
  rate?: number | null;
  service?: string | null;
  sscc?: string | null;
  // RATED, LABELED, VOIDED, MANIFESTED or DELIVERED
  status: string;
  trackingNumber?: string | null;
  trackingStatus?: string | null;
  warehouseId: number;
}

// A point of the Pareto curve: after the SKUs up to this rank, this share of the basis.
export interface ParetoPoint {
  abcClass: string;
  // % of the basis taken by SKUs up to this one
  cumulativePct: number;
  rank: number;
  sku: string;
}

// A new password for the caller (`PUT /api/me/password`): the current one proves it's them.
export interface PasswordChangeDto {
  currentPassword: string;
  newPassword: string;
}

// A new password set by an admin (`PUT /api/users/{id}/password`).
export interface PasswordResetDto {
  password: string;
}

export interface PerformanceReport {
  from: string;
  // worker, team, kind or day
  groupBy: string;
  rows: PerformanceRow[];
  to: string;
  total: PerformanceRow;
}

// Productivity of one worker, team, kind of work or day.
export interface PerformanceRow {
  // Seconds clocked in; none when grouped by kind
  clockedSeconds?: number | null;
  // Seconds spent on the timed tasks
  directSeconds: number;
  // Standard seconds earned by the timed tasks
  earnedSeconds: number;
  indirectSeconds?: number | null;
  // The user id, shift number, task kind or date
  key: string;
  label: string;
  lines: number;
  linesPerHour?: number | null;
  // Earned ÷ direct, as a percentage; 100 is at standard
  performance?: number | null;
  // Scans the server refused while confirming (a wrong location, item or pallet)
  refusedScans: number;
  // Tasks that ended short
  shorts: number;
  tasks: number;
  tasksPerHour?: number | null;
  // Tasks timed on a handheld, the ones performance is measured on
  timedTasks: number;
  // Clocked time that is neither a task nor an indirect activity
  unaccountedSeconds?: number | null;
  units: number;
  // Per hour clocked in (per hour on tasks when grouped by kind)
  unitsPerHour?: number | null;
  // Direct ÷ clocked, as a percentage
  utilization?: number | null;
}

export type Permission = 'MANAGE_USERS' | 'MANAGE_SETTINGS' | 'MANAGE_INTEGRATIONS' | 'MANAGE_OPERATIONS' | 'RESOLVE_EXCEPTIONS' | 'MANAGE_COUNTS' | 'MANAGE_MAINTENANCE' | 'MANAGE_WORKFORCE' | 'VIEW_FINANCIALS' | 'FLOOR_WORK' | 'APPROVE_ADJUSTMENTS' | 'MANAGE_QUALITY' | 'BOOK_APPOINTMENTS' | 'MANAGE_RETURNS';

export interface Pick {
  // Who has the task
  assignedToName?: string | null;
  // Made from stock cross-docked from receiving (design.md §17.8)
  crossDocked: boolean;
  // The pallet the lot is on now (before the pick, the source pallet)
  fromPalletScanCode?: string | null;
  id: number;
  itemBestByDate?: string | null;
  loadId: number;
  loadLineId: number;
  lotId: number;
  // The outbound pallet, once picked
  palletScanCode?: string | null;
  pickedAt?: string | null;
  qty: number;
  sku: string;
  // PENDING, PICKED or CANCELLED
  status: string;
  // Where to pick from
  storageName?: string | null;
  storageScanCode?: string | null;
  // The pick's task on the handheld (design.md §17.3)
  taskId?: number | null;
  // OPEN, ASSIGNED, IN_PROGRESS, DONE, SHORT or CANCELLED
  taskStatus?: string | null;
}

// A pick face with its fill level.
export interface PickFace {
  active: boolean;
  // On hand less pending picks
  available: number;
  id: number;
  itemName?: string | null;
  maxQty: number;
  // Base units
  minQty: number;
  // Stored in the face now
  onHand: number;
  // Replenished in whole units of this (e.g. CASE); empty = base units
  replenishUom?: string | null;
  sku: string;
  storageId: number;
  storageName: string;
  storageScanCode: string;
  // The live REPLENISH task, if any
  taskId?: number | null;
  taskQty?: number | null;
  taskStatus?: string | null;
  warehouseId: number;
}

// Creating or changing a pick face. Quantities are in `uom` (base units when left out).
export interface PickFaceDto {
  active?: boolean | null;
  maxQty: number;
  minQty: number;
  replenishUom?: string | null;
  sku: string;
  storageId: number;
  // The unit min and max are entered in
  uom?: string | null;
}

// A pick task with everything a picker needs to see.
export interface PickTask {
  assignedTo?: number | null;
  assignedToName?: string | null;
  bestBy?: string | null;
  finishedAt?: string | null;
  // BATCH: the tasks picked together share the lead task's id
  groupId?: number | null;
  groupOrders?: number | null;
  // BATCH: the total to pick for the group, and how many orders it is for
  groupQty?: number | null;
  id: number;
  itemName?: string | null;
  loadExpected?: string | null;
  loadId: number;
  loadReference?: string | null;
  lotId: number;
  // The lot's own code, when it has one
  lotScanCode?: string | null;
  orderId?: number | null;
  // The order the pick is for, if any
  orderNumber?: string | null;
  // The pallet the lot is on
  palletScanCode?: string | null;
  pickId: number;
  // 1 (most urgent) to 5
  priority: number;
  // Base units to pick
  qty: number;
  // The quantity in the item's units, e.g. "1 PL + 2 CS"
  qtyDisplay?: string | null;
  // NONE, OUTBOUND or FULL: scan one serial per unit when not NONE (design.md §16.8)
  serialTracking?: string | null;
  shortQty?: number | null;
  shortReason?: string | null;
  sku: string;
  startedAt?: string | null;
  // OPEN, ASSIGNED, IN_PROGRESS, DONE, SHORT or CANCELLED
  status: string;
  // Where to pick from: a storage location, or (for stock not yet put away) the pallet
  storageId?: number | null;
  storageName?: string | null;
  storageRegion?: string | null;
  storageScanCode?: string | null;
  // CLUSTER: the tote this order's picks go into
  toteScanCode?: string | null;
  warehouseId: number;
  // The wave the task was released in (design.md §17.6)
  waveId?: number | null;
  waveName?: string | null;
  // DISCRETE, BATCH, CLUSTER or ZONE
  waveStrategy?: string | null;
}

// Where an arriving trailer was put.
export interface Placement {
  dockId?: number | null;
  // "Dock #1", "Spot S1" or "Not placed (no spot free)"
  location: string;
  // EMPTY or LOADED
  state: string;
  trailerId: number;
  trailerNumber: string;
  yardSpotId?: number | null;
}

export interface PlanLineDto {
  orderLineId: number;
  // In base units; at most what isn't planned yet
  qty: number;
}

// Suggest (and optionally create) loads for a day's open orders.
export interface PlanLoadsDto {
  // Orders due to ship on or before this day (YYYY-MM-DD) are planned
  date: string;
  // carrier, customer or ship_method
  groupBy: string;
  // Only these orders, whatever their ship date (e.g. "put this order on a new load")
  orderIds?: number[];
  // true: only show the groups; false: create a SCHEDULED load for each
  preview?: boolean;
  warehouseId: number;
}

// Plan whole orders, or chosen lines and quantities, onto a shipping load.
export interface PlanOrdersDto {
  // Lines to plan in part (a partial shipment)
  lines?: PlanLineDto[];
  // Orders to plan in full (whatever isn't planned yet)
  orderIds?: number[];
}

// A group of orders that goes on one load.
export interface PlannedLoad {
  // The carrier, customer or ship method shared by the group ("–" when unset)
  group: string;
  // The new load, unless previewing
  loadId?: number | null;
  orderIds: number[];
  orderNumbers: string[];
  // Base units still to plan
  qty: number;
}

export interface PlatformLoginDto {
  // The 6-digit code from their authenticator app
  code: string;
  password: string;
  username: string;
}

export interface PlatformSession {
  // Seconds until it expires
  expiresIn: number;
  token: string;
  username: string;
}

// A problem the check found. Errors block publishing; warnings don't.
export interface Problem {
  // e.g. OVERLAP, OFF_FLOOR, NARROW_AISLE, DOCK_BLOCKED, NO_NAMING_TEMPLATE, DUPLICATE_NAME
  code: string;
  message: string;
  // The objects concerned
  objectKeys: string[];
  // ERROR or WARNING
  severity: string;
}

// The caller's own name and email (`PUT /api/me`).
export interface ProfileUpdateDto {
  emailAddress: string;
  firstName: string;
  lastName: string;
}

// Where a recall stands, in base units.
export interface Progress {
  // Everything the ledger says came in under the recalled lots
  affected: number;
  disposed: number;
  inTransit: number;
  onHand: number;
  recovered: number;
  sentToVendor: number;
  shipped: number;
  // Shipped, not recovered and not written off
  withCustomers: number;
}

// What publishing did.
export interface PublishResult {
  added: number;
  changed: number;
  removed: number;
  version: LayoutVersion;
  // Locations given a walk order (`pick_sequence`) from the aisles; 0 without aisles
  walkOrder: number;
}

export interface PunchTimeDto {
  clockInTime: string;
  clockOutTime?: string | null;
  id: number;
  timeWorked: number;
}

// The app's push token for this device (the `X-Device-Id` header).
export interface PushDeviceDto {
  // ANDROID or IOS
  platform: string;
  // The FCM registration token
  pushToken: string;
}

// What the user wants pushed to their devices.
export interface PushPreferences {
  // Errors (level 0) on exceptions they subscribe to
  exceptions: boolean;
  // Their print jobs failing
  printJobs: boolean;
  // Tasks a supervisor assigns to them
  tasks: boolean;
}

// Whether the server can push, and what the user chose.
export interface PushSettings {
  // False when the server has no FCM credentials: nothing is pushed
  enabled: boolean;
  preferences: PushPreferences;
}

// The storage location a pallet was put in.
export interface PutawayDto {
  // The scan code of the storage location
  storageScanCode: string;
}

// The result of a putaway.
export interface PutawayResult {
  // How many lots were stored
  lots: number;
  palletId: number;
  storage: StorageLocation;
}

export interface PutawaySuggestion {
  lotId: number;
  scanCode: string;
  storageId: number;
  storageName: string;
}

export interface QcInspection {
  // The QUALITY_REJECT adjustment a failed REJECT rule made
  adjustmentId?: number | null;
  hasPhoto: boolean;
  holdId?: number | null;
  id: number;
  inspectedAt: string;
  inspectedBy: number;
  inspectedByName?: string | null;
  lotId: number;
  lotScanCode?: string | null;
  note?: string | null;
  qcRuleId?: number | null;
  // PASS or FAIL
  result: string;
  results: CheckResult[];
  sampleQty: number;
  sku: string;
  warehouseId: number;
}

// A lot waiting for its QC inspection.
export interface QcPending {
  checklist: string[];
  holdId: number;
  itemName?: string | null;
  lotId: number;
  lotScanCode?: string | null;
  // HOLD or REJECT
  onFail: string;
  // Waiting longer than `qc_overdue_hours`
  overdue: boolean;
  palletId?: number | null;
  palletScanCode?: string | null;
  qty: number;
  ruleId?: number | null;
  ruleName?: string | null;
  // Units to inspect
  sampleQty: number;
  sku: string;
  storageName?: string | null;
  waitingSince: string;
  warehouseId: number;
}

export interface QcRule {
  active?: boolean;
  // What the inspector checks, one line each
  checklist?: string[];
  // RECEIPT (inspect on receipt, the default) or RETURN (the checklist of a return's
  // disposition, design.md §18.2)
  context?: string;
  id?: number;
  name: string;
  // HOLD: a failed lot stays held (QC_FAILED). REJECT: it is removed with a QUALITY_REJECT adjustment.
  onFail?: string;
  // ...or this percentage of the lot (at least 1 unit)
  samplePct?: number | null;
  // Inspect this many units...
  sampleQty?: number | null;
  // SKU, VENDOR (the item's preferred vendor) or ALL
  scopeType: string;
  sku?: string | null;
  // A company id
  vendorId?: number | null;
  vendorName?: string | null;
  // 0 = every warehouse
  warehouseId?: number;
}

// A carrier service's price for the parcel.
export interface Rate {
  carrier: string;
  currency: string;
  deliveryDate?: string | null;
  deliveryDays?: number | null;
  // The provider's rate id; buy a label with it
  id: string;
  rate: number;
  service: string;
}

// A quoted rate and how it fits the order.
export interface RateOption {
  carrier: string;
  currency: string;
  deliveryDate?: string | null;
  deliveryDays?: number | null;
  // The provider's rate id; buy a label with it
  id: string;
  // The order's service level, if it names one, is this service
  matchesService: boolean;
  // Null when the order has no requested delivery date, or the carrier gives no date
  meetsDate?: boolean | null;
  rate: number;
  service: string;
}

// Rates for a closed carton.
export interface RateQuote {
  address: AddressCheck;
  cartonId: number;
  // Why the recommendation can't do what the order asks
  note?: string | null;
  // The quote; buy a label with one of its rates
  parcelShipmentId: number;
  // Cheapest first
  rates: RateOption[];
  recommendedRateId?: string | null;
  requestedDeliveryDate?: string | null;
  serviceLevel?: string | null;
}

export interface Recall {
  closeNote?: string | null;
  closedAt?: string | null;
  closedByName?: string | null;
  createdAt?: string | null;
  customers: RecallCustomer[];
  // What recalled stock becomes: QUARANTINE, RETURN_TO_VENDOR or DISPOSE
  disposition: string;
  externalRef?: string | null;
  id: number;
  itemName?: string | null;
  note?: string | null;
  openedAt?: string | null;
  openedByName?: string | null;
  progress?: Progress | null;
  reason: string;
  // RCL-00001
  recallNumber: string;
  scopes: RecallScope[];
  // CLASS_I, CLASS_II, CLASS_III or WITHDRAWAL
  severity: string;
  sku: string;
  // VENDOR, REGULATOR or INTERNAL
  source: string;
  // DRAFT, ACTIVE, RECOVERING or CLOSED
  status: string;
  // 0 = every warehouse
  warehouseId: number;
}

// A customer line of a recall: what an order line received, and what came back.
export interface RecallCustomer {
  customerId?: number | null;
  customerName?: string | null;
  id: number;
  note?: string | null;
  notifiedAt?: string | null;
  orderId?: number | null;
  orderLineId?: number | null;
  orderNumber?: string | null;
  qtyRecovered: number;
  qtyShipped: number;
  rmaId?: number | null;
  rmaNumber?: string | null;
  // TO_NOTIFY, NOTIFIED, RECOVERED or WRITTEN_OFF
  status: string;
}

// A customer line's follow-up (`PUT /recalls/{id}/customers/{lineId}`).
export interface RecallCustomerDto {
  note?: string | null;
  // They were told
  notified?: boolean | null;
  // What's left with them won't come back
  writtenOff?: boolean | null;
}

// A new or changed recall (`POST /recalls`, `PUT /recalls/{id}` while DRAFT).
export interface RecallDto {
  // QUARANTINE (the default), RETURN_TO_VENDOR or DISPOSE
  disposition?: string | null;
  externalRef?: string | null;
  note?: string | null;
  reason: string;
  scopes: RecallScope[];
  severity: string;
  sku: string;
  source: string;
  // One warehouse, or 0 / absent for every warehouse
  warehouseId?: number | null;
}

// One part of what a recall covers.
export interface RecallScope {
  // BEST_BY and RECEIVED: YYYY-MM-DD, both included
  dateFrom?: string | null;
  dateTo?: string | null;
  id?: number;
  // LOT_CODES, BEST_BY, RECEIVED or SERIALS
  scopeType: string;
  // LOT_CODES and SERIALS: the codes
  values?: string[];
}

// A status change (`PUT /recalls/{id}/status`): ACTIVE (activates a draft) or CLOSED.
export interface RecallStatusDto {
  // CLOSED with customer lines still open: close anyway (needs a note)
  force?: boolean;
  note?: string | null;
  status: string;
}

// A return receipt (`POST /rmas/{id}/receipts`). Floor work.
export interface ReceiptDto {
  lines: ReceiptLineDto[];
}

// One line of a return receipt.
export interface ReceiptLineDto {
  // SEALED, OPENED or DAMAGED
  condition: string;
  // The lot code on the units: chooses the lot they shipped from when several did
  lotCode?: string | null;
  qty: number;
  rmaLineId: number;
  // One per unit, for serial-tracked items
  serials?: string[] | null;
  // A RETURNS or QUARANTINE location to put it in now (else it waits on its pallet)
  toStorageScanCode?: string | null;
  // The unit `qty` is in (the base unit when left out)
  uom?: string | null;
}

// A receiving load's receipt report.
export interface ReceiptReport {
  acknowledgedAt?: string | null;
  arrivedAt?: string | null;
  carrierName?: string | null;
  completedAt?: string | null;
  // Why the email was skipped, or the last error
  emailNote?: string | null;
  // NONE, PENDING, SENT, FAILED or SKIPPED
  emailStatus: string;
  extras: ReportExtra[];
  id: number;
  lines: ReportLine[];
  loadId: number;
  note?: string | null;
  photos: ReportPhoto[];
  referenceNumber: string;
  schemaVersion: number;
  sentAt?: string | null;
  sentTo?: string | null;
  // OPEN, SENT or ACKNOWLEDGED
  status: string;
  totals: Totals;
  vendorCompanyId?: number | null;
  vendorName?: string | null;
  warehouseId: number;
  warehouseName?: string | null;
}

// A receipt report without its lines.
export interface ReceiptReportSummary {
  completedAt?: string | null;
  discrepancy: boolean;
  emailStatus: string;
  id: number;
  lines: number;
  linesAsExpected: number;
  loadId: number;
  referenceNumber: string;
  sentAt?: string | null;
  status: string;
  unitsDamaged: number;
  unitsExpected: number;
  unitsExtra: number;
  unitsOver: number;
  unitsReceived: number;
  unitsShort: number;
  vendorCompanyId?: number | null;
  vendorName?: string | null;
  warehouseId: number;
}

// What a receipt did.
export interface ReceiptResult {
  // The receipts made now
  receiptIds: number[];
  rma: Rma;
}

// What a pallet's receipt counted, lot by lot. Lots left out are received as expected.
export interface ReceiveDto {
  lots?: LotCountDto[] | null;
}

export interface RecentException {
  code: number;
  createdAt?: string | null;
  id: number;
  level: number;
  message: string;
  warehouseId: number;
}

// A handheld or other API client sends its refresh token in the body; the web app's is a cookie.
export interface RefreshDto {
  refreshToken?: string | null;
}

// Finishing a refurbish (`PUT /returns/refurbish/{lotId}/complete`).
export interface RefurbishDoneDto {
  note?: string | null;
  // RESTOCK, DISPOSE or RETURN_TO_VENDOR
  outcome: string;
  vendorId?: number | null;
}

// Registering serials on a FULL item's lot: EXPECTED on an incoming lot, else IN_STOCK.
export interface RegisterSerialsDto {
  lotId: number;
  serials: string[];
}

export interface RegisterUserDto {
  email: string;
  firstName: string;
  lastName: string;
  password: string;
  username: string;
}

export interface Registered {
  registered: number;
}

export interface ReleaseDto {
  note?: string | null;
}

export interface ReleasedWave {
  // What couldn't be allocated
  shortages: Shortage[];
  wave: WaveDetail;
}

// What a replenishment run did.
export interface ReplenishmentRun {
  // REPLENISH tasks created
  created: number[];
  // Faces below min with no reserve stock to refill them
  noReserve: PickFace[];
}

export interface ReportColumn {
  key: string;
  // text, int, number, money, percent (0–100), fraction (0–1), date, datetime or bool
  kind: string;
  label: string;
}

export interface ReportEmailDto {
  // Where the vendor wants receipt reports, or null to use its contact email
  receivingReportEmail?: string | null;
}

// Stock that arrived without being on the ASN.
export interface ReportExtra {
  bestBy?: string | null;
  itemName?: string | null;
  lotCode?: string | null;
  lotId: number;
  note?: string | null;
  palletId: number;
  palletScanCode: string;
  qty: number;
  sku: string;
}

// A registered report, as the report library lists it.
export interface ReportInfo {
  category: string;
  columns: ReportColumn[];
  description: string;
  id: string;
  name: string;
  params: ReportParam[];
  permission?: Permission | null;
}

// One expected lot in the report.
export interface ReportLine {
  // Within tolerance and nothing damaged
  asExpected: boolean;
  damageReason?: string | null;
  damaged: number;
  damagedLotId?: number | null;
  expected: number;
  itemName?: string | null;
  lotCode?: string | null;
  lotId: number;
  // The pallet never arrived
  neverArrived: boolean;
  note?: string | null;
  over: number;
  palletId: number;
  palletScanCode: string;
  // Good units received
  received: number;
  short: number;
  sku: string;
}

export interface ReportParam {
  // A date, or a relative day such as today-29 or month_start
  default: string;
  key: string;
  // date, warehouse, select, bool or text
  kind: string;
  label: string;
  options: string[];
  required: boolean;
}

// A pallet's photo: `GET /api/loads/{loadId}/receive/{palletId}/photo`.
export interface ReportPhoto {
  palletId: number;
  palletScanCode: string;
}

// Someone a schedule can be sent to: names only, never their email address.
export interface ReportRecipient {
  // They may run the report (when one was asked about); otherwise they would be skipped
  allowed: boolean;
  // They have an email address to send to
  hasEmail: boolean;
  id: number;
  name: string;
}

// A report's rows (`GET /reports/{id}/run`).
export interface ReportResult {
  // The columns shown, in order
  columns: ReportColumn[];
  name: string;
  // The parameters it ran with, relative days worked out
  params: Record<string, unknown>;
  report: string;
  // Objects keyed by the column keys
  rows: (Record<string, unknown>)[];
  total: number;
}

// One run of a schedule.
export interface ReportRun {
  attempt: number;
  error?: string | null;
  id: number;
  ranAt?: string | null;
  rowsCount: number;
  scheduleId: number;
  // JSON array of user ids
  sentTo: string;
  // JSON array of user ids not allowed to see the report, inactive or without an email
  skipped: string;
  status: string;
}

export interface ReportSchedule {
  active: boolean;
  // CSV or XLSX
  format: string;
  // DAILY, WEEKLY or MONTHLY
  frequency: string;
  id: number;
  lastRunAt?: string | null;
  // SENT, PARTIAL, FAILED or EMPTY
  lastStatus?: string | null;
  // MONTHLY: 1–28
  monthDay?: number | null;
  nextRunAt?: string | null;
  ownerId: number;
  // User ids
  recipients: number[];
  reportId: string;
  // HH:MM in the warehouse's time zone
  runTime: string;
  timeZone: string;
  viewId: number;
  viewName: string;
  warehouseId: number;
  // WEEKLY: 1 = Monday … 7 = Sunday
  weekday?: number | null;
}

export interface ReportScheduleDto {
  active?: boolean;
  // CSV (default) or XLSX
  format?: string | null;
  frequency: string;
  monthDay?: number | null;
  recipients: number[];
  // HH:MM (default 07:00)
  runTime?: string | null;
  viewId: number;
  // Whose time zone (0 = the global one)
  warehouseId?: number;
  weekday?: number | null;
}

export interface ReportStatusDto {
  note?: string | null;
  // OPEN, SENT or ACKNOWLEDGED (the vendor accepted it)
  status: string;
}

export interface ReportView {
  // Column keys in order (empty = every column)
  columns: string[];
  id: number;
  // The caller owns it
  mine: boolean;
  name: string;
  ownerId: number;
  ownerName?: string | null;
  params: Record<string, unknown>;
  reportId: string;
  reportName: string;
  shared: boolean;
  sortColumn?: string | null;
  sortDesc: boolean;
  updatedAt?: string | null;
}

export interface ReportViewDto {
  columns?: string[];
  name: string;
  params?: Record<string, unknown>;
  reportId: string;
  shared?: boolean;
  sortColumn?: string | null;
  sortDesc?: boolean;
}

export interface ReportingColumn {
  // The SQLite declared type (may be empty for computed columns)
  dataType: string;
  name: string;
}

// What a BI tool can read (`GET /reporting/$metadata`).
export interface ReportingMetadata {
  // The live KPIs: GET /api/reporting/kpis
  kpis: KpiDefinition[];
  pageSize: number;
  views: ReportingView[];
}

// One page of a view.
export interface ReportingPage {
  // The next page, when this one is full
  nextPage?: number | null;
  page: number;
  pageSize: number;
  rows: (Record<string, unknown>)[];
  view: string;
}

export interface ReportingView {
  byWarehouse: boolean;
  columns: ReportingColumn[];
  description: string;
  // Rows come in this column's order
  key: string;
  name: string;
  // `since` reads this column
  sinceColumn: string;
}

// A change: another time, dock or length, or other details.
export interface RescheduleDto {
  contactEmail?: string | null;
  dockId?: number | null;
  // Staff only
  minutes?: number | null;
  note?: string | null;
  reference?: string | null;
  startsAt?: string | null;
}

export interface ResolveAction {
  actionId: number;
  refId: number;
  text: string;
}

export interface ResolveActionResponse {
  actionId: number;
  note?: string | null;
  refId: number;
}

export interface ResolveMantainanceIssueDto {
  note: string;
  resolver: number;
}

export interface ReturnArrival {
  customerId?: number | null;
  customerName?: string | null;
  // REFUSED or RMA_CREATED
  decision: string;
  // Its exception 22, while open
  exceptionId?: number | null;
  hasPhoto: boolean;
  id: number;
  note?: string | null;
  orderNumber?: string | null;
  recordedAt: string;
  recordedByName?: string | null;
  rmaId?: number | null;
  rmaNumber?: string | null;
  trackingNumber?: string | null;
  warehouseId: number;
}

// A decision recorded.
export interface ReturnDisposition {
  adjustmentId?: number | null;
  // PENDING_APPROVAL, POSTED or REJECTED
  adjustmentStatus?: string | null;
  checklist: CheckResult[];
  decidedAt: string;
  decidedByName?: string | null;
  disposition: string;
  // The outcome of a refurbish
  followup: boolean;
  gradedSku?: string | null;
  hasPhoto: boolean;
  // The hold the units are on now (none once restocked)
  holdReason?: string | null;
  id: number;
  lotCode?: string | null;
  lotId: number;
  moveTaskId?: number | null;
  note?: string | null;
  palletScanCode?: string | null;
  qty: number;
  rmaId: number;
  rmaNumber: string;
  rmaReceiptId: number;
  sku: string;
  value?: number | null;
  vendorId?: number | null;
  vendorName?: string | null;
}

// Returns work in hand (KI-128)
export interface ReturnKpis {
  // Returned lots waiting for a disposition decision
  awaitingDisposition: number;
  // RMAs open or partly received
  openRmas: number;
  // Recalls in force (active or recovering), the warehouse's and every warehouse's
  recalls: number;
}

// A returned lot waiting for its disposition.
export interface ReturnPending {
  // Can it be restocked? (not a recall's return, nor under a recall hold)
  canRestock: boolean;
  checklist: string[];
  // SEALED, OPENED or DAMAGED
  condition: string;
  customerName?: string | null;
  // Graded items it may be restocked as
  gradedSkus: string[];
  holdId: number;
  itemName?: string | null;
  lineNumber: number;
  lotCode?: string | null;
  lotId: number;
  // The lot it shipped from isn't known
  originUnknown: boolean;
  // Waiting longer than `return_disposition_overdue_hours`
  overdue: boolean;
  palletId?: number | null;
  palletScanCode?: string | null;
  qty: number;
  receiptId: number;
  receivedAt: string;
  returnReason: string;
  rmaId: number;
  rmaNumber: string;
  // CUSTOMER or RECALL: a recall's returns are never restocked
  rmaType: string;
  // The return-context QC rule that applies, if any: its checklist must be answered
  ruleName?: string | null;
  // The serials in the lot
  serials: string[];
  sku: string;
  storageName?: string | null;
  // The item's preferred vendor, the default for RETURN_TO_VENDOR
  vendorId?: number | null;
  vendorName?: string | null;
  warehouseId: number;
}

export interface ReturnReason {
  active?: boolean;
  code: string;
  description: string;
  // On an RMA line: it can't be retired
  inUse?: boolean;
}

// What an order shipped and can still be returned, by line, with the lots that shipped.
export interface ReturnableLine {
  itemName?: string | null;
  lineNumber: number;
  lots: ReturnableLot[];
  orderLineId: number;
  // On other RMAs
  qtyAuthorized: number;
  qtyReturnable: number;
  qtyShipped: number;
  sku: string;
}

export interface ReturnableLot {
  bestBy?: string | null;
  loadId: number;
  lotCode?: string | null;
  // The lot that left on the load
  lotId: number;
  qty: number;
}

// A row of the returns report (`GET /reports/returns`).
export interface ReturnsReportRow {
  // The reason code, disposition, customer, or SKU
  key: string;
  label?: string | null;
  returnRate?: number | null;
  // For `groupBy=sku`: units shipped in the same period, and returned ÷ shipped
  shipped?: number | null;
  units: number;
  // At the cost the units came back at
  value: number;
}

// A return authorization.
export interface Rma {
  closedAt?: string | null;
  createdAt?: string | null;
  createdByName?: string | null;
  customerId?: number | null;
  customerName?: string | null;
  customerPo?: string | null;
  customerReference?: string | null;
  expiresAt?: string | null;
  id: number;
  lines: RmaLine[];
  // The receiving load a bulk return arrives on
  loadId?: number | null;
  note?: string | null;
  orderId?: number | null;
  orderNumber?: string | null;
  // Base units, all lines
  qtyAuthorized: number;
  // Given a disposition (§18.2)
  qtyDecided: number;
  // Units received whose original lot isn't known: a recall by lot code won't cover them
  qtyOriginUnknown: number;
  qtyReceived: number;
  recallId?: number | null;
  receipts: RmaReceipt[];
  // RMA-00012: the label's barcode
  rmaNumber: string;
  // CUSTOMER or RECALL
  rmaType: string;
  // OPEN, PARTIALLY_RECEIVED, RECEIVED, CLOSED, CANCELLED or EXPIRED
  status: string;
  // Made at the dock for a return that came without one (exception 22)
  unauthorized: boolean;
  warehouseId: number;
}

// A new RMA (`POST /rmas`).
export interface RmaDto {
  // A company that is a customer; the order's when left out
  customerId?: number | null;
  customerReference?: string | null;
  lines: RmaLineDto[];
  note?: string | null;
  // The order returned from; without one, any SKU of the warehouse may be authorized
  orderId?: number | null;
  warehouseId: number;
}

export interface RmaLine {
  expectedLotCode?: string | null;
  id: number;
  itemName?: string | null;
  lineNumber: number;
  orderLineId?: number | null;
  // Base units
  qtyAuthorized: number;
  qtyDecided: number;
  qtyReceived: number;
  returnReason: string;
  // The serial tracking of the item: NONE, OUTBOUND or FULL
  serialTracking: string;
  serials: string[];
  sku: string;
}

// A line of a new RMA: an order line (its SKU), or a SKU of the warehouse.
export interface RmaLineDto {
  expectedLotCode?: string | null;
  // For a SKU scanned as a GTIN
  gtin?: string | null;
  // The order line returned; its SKU is the line's
  orderLineId?: number | null;
  qty: number;
  // A return reason code, e.g. DEFECTIVE
  returnReason: string;
  // For serial-tracked items: the serials expected back
  serials?: string[] | null;
  sku?: string | null;
  // The unit `qty` is in (the base unit when left out)
  uom?: string | null;
}

// Attaching an RMA to a receiving load (`PUT /rmas/{id}/load`).
export interface RmaLoadDto {
  loadId: number;
}

export interface RmaReceipt {
  // SEALED, OPENED or DAMAGED
  condition: string;
  hasPhoto: boolean;
  id: number;
  lineNumber: number;
  lotCode?: string | null;
  // The new lot the units became
  lotId: number;
  // The lot they shipped from, when known
  originalLotId?: number | null;
  // More than the line authorized (allowed by `returns_allow_over_receipt`)
  overReceipt: boolean;
  palletScanCode?: string | null;
  qty: number;
  // Units given a disposition
  qtyDecided: number;
  // Units still waiting for one (on the RETURN_PENDING hold)
  qtyPending: number;
  receivedAt: string;
  receivedByName?: string | null;
  rmaLineId: number;
  sku: string;
  storageName?: string | null;
}

// A status change (`PUT /rmas/{id}/status`): CANCELLED (nothing received) or CLOSED.
export interface RmaStatusDto {
  note?: string | null;
  status: string;
}

export interface RoleChangeDto {
  role: string;
}

// A role and what it may do.
export interface RoleInfo {
  description: string;
  permissions: Permission[];
  role: string;
}

// The stops in the order to visit them, and the walk.
export interface Route {
  // The walk's length in millimetres, between the stops on the plan
  length: number;
  // The points walked through, in floor millimetres, from the first stop to the last
  path: number[][];
  // In walking order; stops not on the plan come last, in walk order
  stops: RouteStop[];
  // Whether the walk follows aisles (false: straight lines, as the published layout has none)
  usesAisles: boolean;
  // The same stops visited in the current walk order (region, pick sequence, name), for comparison
  walkOrderLength: number;
}

// What to route: one of a wave (its open pick tasks), some tasks, or some locations.
export interface RouteDto {
  storageIds?: number[] | null;
  taskIds?: number[] | null;
  waveId?: number | null;
}

// A location to visit, with the tasks there.
export interface RouteStop {
  name: string;
  storageId: number;
  taskIds: number[];
  // Where it is reached from, in floor millimetres (none when it isn't on the plan)
  x?: number | null;
  y?: number | null;
}

// Stock that could go back to a vendor.
export interface RtvCandidate {
  // On an RTV_PENDING hold since
  heldSince: string;
  // What it is held for: RTV_PENDING, QC_FAILED, DAMAGE or RECALL
  holdReason: string;
  itemName?: string | null;
  lotCode?: string | null;
  lotId: number;
  palletScanCode?: string | null;
  qty: number;
  // The line reason it would take
  reason: string;
  sku: string;
  sourceRef?: string | null;
  storageName?: string | null;
  unitCost?: number | null;
  value?: number | null;
  // Who it would go back to: the disposition's vendor, else the item's preferred vendor
  vendorId?: number | null;
  vendorName?: string | null;
}

// What a rules run did.
export interface RulesRunResult {
  durationMs: number;
  // Open exceptions after the run
  openExceptions: number;
  // Settings reloaded before the run
  settings: number;
}

export interface RunDto {
  warehouseId: number;
}

// A pallet found by its scan code, with its lots and load.
export interface ScannedPallet {
  crossDock?: CrossDockPlan | null;
  // When stock on it is held, what the floor should know, e.g. "QC hold: take it to quarantine" (design.md §16.4)
  holdNote?: string | null;
  // Always set in a response (design.md §24.4)
  id: number;
  loadId?: number | null;
  loadStatus?: string | null;
  loadType?: string | null;
  lots: LotDto[];
  // RECEIVE, PUTAWAY, CROSS_DOCK or NONE: what the floor should do with the pallet next
  nextStep: string;
  scanCode: string;
  storage?: StorageLocation | null;
  warehouseId?: number | null;
}

// The schedule for each worker
export interface Schedule {
  // METADATA: Active flag
  active?: boolean | null;
  // METADATA: Created at timestamp
  createdAt?: string | null;
  // METADATA: Created by user id
  createdBy?: number | null;
  // Optional end date - otherwise use the shift-ids end date and default shift end time
  endDate?: string | null;
  id?: number | null;
  // YYYY-MM-DD-ShiftNumber
  shiftId: string;
  // Optional start date - otherwise use the shift-ids start date and default shift start time
  startDate?: string | null;
  // METADATA: Updated at timestamp
  updatedAt?: string | null;
  // METADATA: Updated by user id
  updatedBy?: number | null;
  // The warehouse id
  warehouseId: number;
  // The worker id
  workerId: number;
}

// Counts to schedule.
export interface ScheduleCountsDto {
  // YYYY-MM-DD; today when left out
  scheduledFor?: string | null;
  storageIds: number[];
  warehouseId: number;
}

export interface ScheduleDto {
  // METADATA: Active flag
  active?: boolean | null;
  // METADATA: Created at timestamp
  createdAt?: string | null;
  // METADATA: Created by user id
  createdBy?: number | null;
  // Optional end date - otherwise use the shift-ids end date and default shift end time
  endDate?: string | null;
  id?: number | null;
  // YYYY-MM-DD-ShiftNumber
  shiftId: string;
  // Optional start date - otherwise use the shift-ids start date and default shift start time
  startDate?: string | null;
  // METADATA: Updated at timestamp
  updatedAt?: string | null;
  // METADATA: Updated by user id
  updatedBy?: number | null;
  // The warehouse id
  warehouseId: number;
  // The worker id
  workerId: number;
}

// What was scheduled.
export interface ScheduledCounts {
  created: number[];
  // Locations skipped because they already have a pending count
  skipped: number[];
}

// One unit of work given to one worker.
export interface ScheduledWork {
  dockId?: number | null;
  endTime: string;
  id: number;
  loadId: number;
  // The pallet, when the unit is a pallet
  palletId?: number | null;
  // `shifts.id`
  shiftId: number;
  // The worker's assignment to the shift (`shift_workers.id`)
  shiftWorkerId: number;
  startTime: string;
  workerId: number;
}

// A serial: where it is, or the customer it went to, and its history.
export interface Serial {
  customer?: string | null;
  id: number;
  loadId?: number | null;
  lotCode?: string | null;
  lotId?: number | null;
  orderId?: number | null;
  orderNumber?: string | null;
  palletLpn?: string | null;
  receivedAt?: string | null;
  serial: string;
  shippedAt?: string | null;
  sku: string;
  // EXPECTED, IN_STOCK, PICKED, SHIPPED, RETURNED or SCRAPPED
  status: string;
  storageName?: string | null;
  warehouseId?: number | null;
}

export interface SerialCount {
  counted: number;
  expected: number;
  // Should be there but weren't scanned
  missing: string[];
  // Scanned but not expected there
  unexpected: string[];
}

// A serial count of a lot or a location: every unit scanned, compared with what should be there.
export interface SerialCountDto {
  lotId?: number | null;
  serials: string[];
  storageId?: number | null;
}

export interface SerialEvent {
  createdAt?: string | null;
  createdBy?: number | null;
  event: string;
  lotId?: number | null;
  refId?: number | null;
  refType?: string | null;
}

export interface SerialHistory {
  events: SerialEvent[];
  serial: Serial;
}

export interface SerialTrackingDto {
  // NONE, OUTBOUND or FULL
  serialTracking: string;
}

// The server's version, and the oldest handheld app build it accepts.
export interface ServerVersion {
  // The handheld asks to be updated when its build number is below this
  minMobileBuild: number;
  version: string;
}

export interface Setting {
  id?: number | null;
  name: string;
  value: string;
  warehouseId: number;
}

// A setting to save: global (`warehouseId` 0) or a warehouse's override.
export interface SettingDto {
  name: string;
  value: string;
  warehouseId?: number;
}

// A shift with its loads.
export interface ShiftLoadSchedule {
  endTime: string;
  loads: LoadSchedule[];
  // `YYYY-MM-DD-N`
  shiftCode: string;
  shiftId: number;
  startTime: string;
  warehouseId: number;
  // How many workers are assigned to the shift
  workers: number;
}

// A shift: what it needs against what it has.
export interface ShiftPlan {
  baselineHours: number;
  // The schedule day the shift belongs to (from its id)
  date: string;
  endTime: string;
  // Scheduled less needed: negative is short
  gapHours: number;
  // Workers assigned less people needed: negative is short
  gapPeople: number;
  // Working hours a worker gives the shift: its length less the break
  hoursPerWorker: number;
  // The shift's id (`shifts.id`)
  id: number;
  kinds: KindPlan[];
  // The larger of the known work and the baseline
  neededHours: number;
  // 1, 2 or 3
  number: number;
  // People the needed hours take
  peopleNeeded: number;
  // Known work
  requiredHours: number;
  scheduledHours: number;
  // e.g. 2026-12-18-1 (its day, then its number; a night shift starts after midnight)
  shiftId: string;
  startTime: string;
  warehouseId: number;
  // Workers assigned
  workers: number;
}

export interface ShipmentNotice {
  carrierCompanyId?: number | null;
  carrierName?: string | null;
  loadId: number;
  orders: ShippedOrder[];
  // What shipped on load lines without an order
  otherLines: ShippedLine[];
  referenceNumber?: string | null;
  schemaVersion: number;
  sealNumber?: string | null;
  shippedAt?: string | null;
  // From the truck's gate visit, if it was checked in
  trailerNumber?: string | null;
  warehouseId: number;
}

export interface ShippedCarton {
  contents: ShippedCartonItem[];
  height?: number | null;
  length?: number | null;
  // The parcel carrier and service, when the carton has a parcel label (design.md §17.9)
  parcelCarrier?: string | null;
  parcelService?: string | null;
  sscc?: string | null;
  trackingNumber?: string | null;
  weight?: number | null;
  width?: number | null;
}

export interface ShippedCartonItem {
  lotId: number;
  qty: number;
  sku: string;
}

export interface ShippedLine {
  lineNumber?: number | null;
  lots: ShippedLot[];
  // Null for a load line without an order
  orderLineId?: number | null;
  qtyOrdered?: number | null;
  // Base units on this load
  qtyShipped: number;
  // Shipped on this and earlier loads
  qtyShippedTotal?: number | null;
  sku: string;
}

export interface ShippedLot {
  bestBy?: string | null;
  lotId: number;
  lotScanCode?: string | null;
  qty: number;
}

export interface ShippedOrder {
  cartons: ShippedCarton[];
  customerPo?: string | null;
  lines: ShippedLine[];
  orderId: number;
  orderNumber: string;
  // The order's status after this shipment: SHIPPED, or PARTIALLY_SHIPPED
  status: string;
}

export interface ShortPickResult {
  // How much was found and picked
  foundQty: number;
  // New picks (and tasks) for the missing quantity from other lots
  reallocated: Pick[];
  // How much was missing
  shortQty: number;
  // What still couldn't be allocated on the load
  stillShort: number;
  task: PickTask;
}

// Less was found than the task asks for.
export interface ShortTaskDto {
  // The location's scan code, checked as for a confirm
  locationScan: string;
  // Base units found and picked (0 to one less than the task's quantity)
  qty: number;
  // Why (e.g. "Location empty", "Damaged")
  reason: string;
  // Also schedule a count of the location today
  recount?: boolean;
  // For a serialized item: the serials of the units found
  serials?: string[];
  // Where the found quantity goes; needed when `qty` is above 0
  toScanCode?: string | null;
}

export interface Shortage {
  // The line was shortened to what was allocated; the rest of the order line can be planned again
  backordered: boolean;
  loadLineId: number;
  // The order the line is for, if any
  orderId?: number | null;
  orderNumber?: string | null;
  // How much of the line couldn't be allocated
  qty: number;
  // Why nothing was allocated, when it isn't simply a lack of stock (e.g. the order is on hold)
  reason?: string | null;
  sku: string;
}

// A SKU's ledger: balances per warehouse and the latest rows (newest first) with the running
// balance in their warehouse after each.
export interface SkuLedger {
  balances: LedgerBalance[];
  sku: string;
  transactions: InventoryTransaction[];
}

// Where a generated location sits in its object.
export interface SlotRef {
  bay: number;
  level: number;
  position: number;
}

// The settings a run uses.
export interface SlotSettings {
  goldenZoneMax: number;
  // Shelf heights from `goldenZoneMin` to `goldenZoneMax` are the golden zone (waist height)
  goldenZoneMin: number;
  // Travel cost added per unit of height outside the golden zone
  goldenZoneWeight: number;
  // Items heavier than this (per base unit) only go at or below the golden zone
  heavyItemWeight: number;
  maxMoves: number;
  // A run is refused when fewer of the candidate locations have a travel cost
  minCoveragePct: number;
  // Moves saving less (picks × travel) are left out
  minSaving: number;
}

// A proposed (or done) move.
export interface SlottingMove {
  abcClass?: string | null;
  doneTasks: number;
  faceId?: number | null;
  fromCost: number;
  fromName: string;
  fromStorageId: number;
  id: number;
  itemName?: string | null;
  // Its MOVE tasks still to do
  openTasks: number;
  phase?: string | null;
  qty: number;
  reason: string;
  runId: number;
  skipReason?: string | null;
  sku: string;
  // PROPOSED, ACCEPTED, REJECTED, TASKED, DONE or SKIPPED
  status: string;
  swapWithMoveId?: number | null;
  toCost: number;
  toName: string;
  toStorageId: number;
  // Picks × travel saved over a velocity window (on the faster of a swap pair)
  travelSaving: number;
  // Pick lines in the velocity window
  velocity: number;
  viaName?: string | null;
  // The temporary location a swap goes through
  viaStorageId?: number | null;
}

// A slotting run.
export interface SlottingRun {
  appliedAt?: string | null;
  // … if every proposed move is made
  costAfter?: number | null;
  // Average travel cost per pick, weighted by velocity
  costBefore?: number | null;
  // MAP or SEQUENCE
  costMode: string;
  createdAt: string;
  createdByName?: string | null;
  expectedSaving: number;
  goldenAAfter?: number | null;
  // % of A picks from golden zone locations
  goldenABefore?: number | null;
  id: number;
  moves: number;
  movesDone: number;
  movesTasked: number;
  note?: string | null;
  proposed: SlottingMove[];
  // PICK_FACES or ALL
  scope: string;
  settings?: SlotSettings | null;
  // DRAFT, APPLIED or DISCARDED
  status: string;
  warehouseId: number;
}

export interface SlottingRunDto {
  // PICK_FACES (default) or ALL
  scope?: string | null;
  warehouseId: number;
}

export interface SnapshotDto {
  warehouseId: number;
}

export interface SnapshotResult {
  // REGION_NEARLY_FULL exceptions raised
  alerts: number;
  // Region and type rows stored for today
  rows: number;
}

// A day of the trend.
export interface SpaceDay {
  cubeCapacity: number;
  cubePct?: number | null;
  cubeUnknownUnits: number;
  cubeUsed: number;
  locations: number;
  locationsEmpty: number;
  positionsCapacity: number;
  positionsPct?: number | null;
  positionsUsed: number;
  snapshotOn: string;
  weightUsed: number;
}

// Use summed over a group of locations.
export interface SpaceGroup {
  cubeCapacity: number;
  // % of cube used; null when no location has a known size
  cubePct?: number | null;
  cubeUnknownUnits: number;
  // Stock volume in the locations whose size is known
  cubeUsed: number;
  // The region, the type, or the location's name, by `groupBy`; null for the warehouse
  key?: string | null;
  locations: number;
  locationsEmpty: number;
  // Locations without a shelf size (left out of `cubeCapacity`)
  locationsUnknownSize: number;
  positionsCapacity: number;
  // % of positions used; null without capacity
  positionsPct?: number | null;
  positionsUsed: number;
  weightUnknownUnits: number;
  weightUsed: number;
}

// Whether single sign-on is on, for the login page.
export interface SsoConfig {
  enabled: boolean;
  label?: string | null;
}

export interface StartClusterDto {
  // The empty totes on the cart, in order; one order goes into each
  totes: string[];
  warehouseId: number;
}

export interface Storage {
  active?: boolean | null;
  // How many pallets the space holds (default 1)
  capacity?: number;
  createdAt?: string | null;
  createdBy?: number | null;
  id?: number | null;
  // Height of the shelf floor above the ground, in the shelf sizes' units (slotting's golden zone, design.md §20.3)
  levelHeight?: number | null;
  mapHeight?: number | null;
  mapWidth?: number | null;
  // Where the space is drawn on the warehouse map, in inches from the top-left corner
  mapX?: number | null;
  mapY?: number | null;
  // The most weight the location takes; none means not checked
  maxWeight?: number | null;
  name: string;
  scanCode: string;
  shelfDepth?: number | null;
  shelfHeight?: number | null;
  shelfWidth?: number | null;
  // False keeps slotting from using the location (default true)
  slottable?: boolean | null;
  spaceType: string;
  // The putaway region this space belongs to
  storageRegion?: string | null;
  temperture?: number | null;
  updatedAt?: string | null;
  updatedBy?: number | null;
  warehouseId: number;
}

// A storage space and how full it is.
export interface StorageLocation {
  // How many pallets it holds
  capacity: number;
  id: number;
  name: string;
  // How many pallets are stored in it now
  occupied: number;
  scanCode: string;
  // SHELF, RACK, FLOOR, CROSS_DOCK or QUARANTINE
  spaceType?: string | null;
  storageRegion?: string | null;
  temperature?: number | null;
  warehouseId: number;
}

// A submitted count: every lot in the location, counted.
export interface SubmitCountDto {
  lines: CountedLotDto[];
  notes?: string | null;
}

// A user's subscription.
export interface Subscription {
  // IN_APP, EMAIL or WEBHOOK
  channel: string;
  id: number;
  // The last email or webhook delivery: SENT or FAILED, and why
  lastDelivery?: string | null;
  // 0 = errors only, 1 = errors and warnings
  maxLevel: number;
  // The email address or webhook URL
  target?: string | null;
  userId: number;
  // 0 = every warehouse
  warehouseId: number;
}

// A new subscription.
export interface SubscriptionDto {
  channel: string;
  maxLevel?: number;
  target?: string | null;
  warehouseId?: number;
}

export interface SuggestedCarton {
  // None when one unit is too big for every carton type
  cartonTypeId?: number | null;
  cartonTypeName?: string | null;
  items: SuggestedItem[];
  // Items plus the box, when every item has a weight
  weight?: number | null;
}

export interface SuggestedItem {
  qty: number;
  sku: string;
}

// A piece of floor work, of any kind.
export interface Task {
  assignedTo?: number | null;
  assignedToName?: string | null;
  claimedAt?: string | null;
  createdAt?: string | null;
  cycleCountId?: number | null;
  dueAt?: string | null;
  // What happened to it, oldest first (`GET /tasks/{id}` only)
  events: TaskEvent[];
  finishedAt?: string | null;
  fromLocation?: string | null;
  fromScanCode?: string | null;
  fromStorageId?: number | null;
  // BATCH: the tasks picked together share the lead task's id
  groupId?: number | null;
  // Paused by a supervisor: not handed out
  held: boolean;
  id: number;
  // PICK, MOVE, REPLENISH, RECEIVE, PUTAWAY, COUNT or YARD_MOVE
  kind: string;
  // Past its due time
  late: boolean;
  loadId?: number | null;
  loadReference?: string | null;
  lotId?: number | null;
  lotScanCode?: string | null;
  move?: MoveTask | null;
  note?: string | null;
  orderId?: number | null;
  orderNumber?: string | null;
  palletId?: number | null;
  palletScanCode?: string | null;
  pick?: PickTask | null;
  pickId?: number | null;
  // 1 (most urgent) to 5
  priority: number;
  // Base units
  qty?: number | null;
  refId?: number | null;
  // PICK_FACE (replenishment), KIT_WORK_ORDER or CROSS_DOCK (clearing a lane)
  refType?: string | null;
  shortQty?: number | null;
  shortReason?: string | null;
  sku?: string | null;
  startedAt?: string | null;
  // OPEN, ASSIGNED, IN_PROGRESS, DONE, SHORT or CANCELLED
  status: string;
  // What to do, e.g. "Pick 12 x 1000-1000-01" or "Count A-01-1"
  title: string;
  toDockId?: number | null;
  // The destination: a location, or for YARD_MOVE "Dock #1" or "Spot S1"
  toLocation?: string | null;
  // What to scan at the destination
  toScanCode?: string | null;
  toStorageId?: number | null;
  toYardSpotId?: number | null;
  // CLUSTER: the tote this pick goes into
  toteScanCode?: string | null;
  trailerFrom?: string | null;
  // YARD_MOVE: the trailer, its destination and where it was (design.md §19.3)
  trailerId?: number | null;
  trailerNumber?: string | null;
  warehouseId: number;
  waveId?: number | null;
  waveName?: string | null;
  // The storage region of its first location
  zone?: string | null;
}

// Something that happened to a task.
export interface TaskEvent {
  at: string;
  detail?: string | null;
  // CREATED, CLAIMED, STARTED, SKIPPED, PAUSED, RESUMED, REASSIGNED, REPRIORITIZED, HELD, RELEASED, DONE, SHORT or CANCELLED
  event: string;
  userId?: number | null;
  userName?: string | null;
}

// Open floor work by kind (design.md §21.1).
export interface TaskKindKpis {
  inProgress: number;
  kind: string;
  // Live and past their due time
  late: number;
  // Minutes the oldest waiting task has waited
  oldestMinutes?: number | null;
  // Waiting in the queue or for the worker it is assigned to
  waiting: number;
}

export interface TaskPriorityDto {
  // 1 (most urgent) to 5
  priority: number;
}

// A tenant as the platform console shows it: counts, not data.
export interface TenantInfo {
  code: string;
  createdAt?: string | null;
  databaseBytes?: number | null;
  // Without any password
  databaseUrl: string;
  // The latest sign-in or token refresh
  lastActivity?: string | null;
  name: string;
  // ACTIVE or SUSPENDED
  status: string;
  // Active users
  users?: number | null;
}

export interface TimesheetDayDto {
  date: string;
  normalTimeWorked: number;
  overtimeWorked: number;
  punchTimes: PunchTimeDto[];
  totalTimeHours: number;
}

export interface TimesheetDto {
  days: TimesheetDayDto[];
  fullName: string;
  normalTimeWorked: number;
  overtimeWorked: number;
  totalTimeHours: number;
  userId: number;
  username: string;
}

// The totals of a receipt.
export interface Totals {
  // A line is outside tolerance or damaged, or something unexpected arrived
  discrepancy: boolean;
  lines: number;
  linesAsExpected: number;
  unitsDamaged: number;
  unitsExpected: number;
  unitsExtra: number;
  unitsOver: number;
  unitsReceived: number;
  unitsShort: number;
}

export interface Trace {
  handled: TraceHandled[];
  inTransit: TraceLot[];
  // Kit lots on hand built from recalled lots (shipped kits are under shipped)
  kits: TraceLot[];
  onHand: TraceLot[];
  progress: Progress;
  shipped: TraceShipment[];
}

export interface TraceHandled {
  at?: string | null;
  // RETURNED, SENT_TO_VENDOR or DISPOSED
  kind: string;
  lotCode?: string | null;
  lotId: number;
  qty: number;
  // The RMA, vendor return or adjustment
  reference?: string | null;
}

export interface TraceLot {
  bestBy?: string | null;
  // Under a hold of this recall
  held: boolean;
  // A kit built from a recalled lot
  kit: boolean;
  lotCode?: string | null;
  lotId: number;
  palletScanCode?: string | null;
  qty: number;
  sku: string;
  status: string;
  storageName?: string | null;
  // In transit: the transfer or load
  transferId?: number | null;
  value?: number | null;
  warehouse?: string | null;
  warehouseId?: number | null;
}

export interface TraceShipment {
  customerId?: number | null;
  customerName?: string | null;
  kit: boolean;
  loadId: number;
  lotCode?: string | null;
  lotId: number;
  orderId?: number | null;
  orderLineId?: number | null;
  orderNumber?: string | null;
  qty: number;
  serials: string[];
  shipDate?: string | null;
  sku: string;
}

// Changes what is known about a trailer.
export interface TrailerDto {
  note?: string | null;
  sealNumber?: string | null;
  // EMPTY, LOADED or PARTIAL
  state?: string | null;
}

// A load on a trailer.
export interface TrailerLoad {
  id: number;
  // RECEIVING, SHIPPING or TRANSFER
  loadType: string;
  referenceNumber?: string | null;
  status: string;
}

// A transfer between warehouses.
export interface Transfer {
  carrier?: string | null;
  createdAt?: string | null;
  expectedDate?: string | null;
  fromWarehouseId: number;
  fromWarehouseName?: string | null;
  id: number;
  lines: TransferLine[];
  note?: string | null;
  // Past its expected date and not yet received
  overdue: boolean;
  receivedAt?: string | null;
  // The load it is received from in the other warehouse
  receivingLoadId?: number | null;
  shipDate?: string | null;
  shippedAt?: string | null;
  // The load it is picked onto in the sending warehouse
  shippingLoadId?: number | null;
  // DRAFT, PICKING, IN_TRANSIT, RECEIVED or CANCELLED
  status: string;
  toWarehouseId: number;
  toWarehouseName?: string | null;
}

// The result of a status change.
export interface TransferChange {
  // What couldn't be allocated, when picking starts
  shortages: Shortage[];
  transfer: Transfer;
}

// A new transfer (`POST /transfers`).
export interface TransferDto {
  carrier?: string | null;
  expectedDate?: string | null;
  fromWarehouseId: number;
  lines: TransferLineDto[];
  note?: string | null;
  shipDate?: string | null;
  toWarehouseId: number;
}

export interface TransferLine {
  // Allocated on the shipping load
  allocated: number;
  id: number;
  name?: string | null;
  // Picked onto the shipping load
  picked: number;
  // Base units asked for
  qty: number;
  sku: string;
}

// A line of a new transfer.
export interface TransferLineDto {
  qty: number;
  sku: string;
  // The unit `qty` is in (the base unit when left out)
  uom?: string | null;
}

// A status change (`PUT /transfers/{id}/status`): PICKING, IN_TRANSIT or CANCELLED.
export interface TransferStatusDto {
  status: string;
}

// A load still to book.
export interface UnbookedLoad {
  carrierCompanyId?: number | null;
  carrierName?: string | null;
  dockId?: number | null;
  dockName?: string | null;
  expectedDelivery: string;
  id: number;
  numberOfPallets?: number | null;
  referenceNumber: string;
  status: string;
  type: string;
}

// Where a picked pick's stock goes back (KI-67).
export interface UnpickDto {
  // The storage location it goes back to
  toStorageScanCode: string;
}

export interface UpcomingLoad {
  dockName?: string | null;
  expectedDelivery: string;
  id: number;
  loadType: string;
  referenceNumber?: string | null;
  status: string;
}

export interface User {
  // METADATA: Active flag
  active?: boolean | null;
  // METADATA: Created at timestamp
  createdAt?: string | null;
  // METADATA: Created by user id
  createdBy?: number | null;
  emailAddress: string;
  firstName?: string | null;
  id: number;
  lastName?: string | null;
  password?: string | null;
  role: string;
  // METADATA: Updated at timestamp
  updatedAt?: string | null;
  // METADATA: Updated by user id
  updatedBy?: number | null;
  username: string;
}

// A user as the Users page shows them, with when they last logged in and whether they are
// locked out after too many failed logins.
export interface UserAccount {
  active: boolean;
  createdAt?: string | null;
  emailAddress: string;
  firstName?: string | null;
  id: number;
  lastLoginAt?: string | null;
  lastName?: string | null;
  locked: boolean;
  role: string;
  username: string;
}

// Disable or enable a user (`PUT /api/users/{id}/active`).
export interface UserActiveDto {
  active: boolean;
}

// A user's name and email (`PUT /api/users/{id}`).
export interface UserDetailsDto {
  emailAddress: string;
  firstName: string;
  lastName: string;
}

// Utilization now.
export interface Utilization {
  // `space_alert_pct`
  alertPct: number;
  groupBy: string;
  groups: SpaceGroup[];
  // Each location, for the floor map; only with groupBy=location
  locations: LocationSpace[];
  total: SpaceGroup;
  warehouseId: number;
}

export interface Valuation {
  // Items with stock but no unit cost (left out of the total value)
  itemsWithoutCost: number;
  rows: ValuationRow[];
  totalQty: number;
  totalValue: number;
}

// One item's (or, by lot, one lot's) on-hand stock (received, stored or picked) in a
// warehouse, and its value under the warehouse's costing method (design.md §16.10).
export interface ValuationRow {
  // By lot only
  lotId?: number | null;
  // STANDARD, FIFO or AVERAGE
  method: string;
  name: string;
  qty: number;
  sku: string;
  // Value ÷ quantity; `None` when some of the stock has no cost
  unitCost?: number | null;
  value?: number | null;
  warehouse: string;
  warehouseId: number;
}

// A page of velocity rows.
export interface VelocityPage {
  page: number;
  pageSize: number;
  rows: VelocityRow[];
  total: number;
}

// A SKU's velocity and class.
export interface VelocityRow {
  // A, B, C or N (no picks in the window)
  abcClass: string;
  avgDailyUnits: number;
  basis: string;
  classLocked: boolean;
  computedAt: string;
  // The class the numbers give (differs when locked)
  computedClass: string;
  itemName?: string | null;
  orders: number;
  pickLines: number;
  rank: number;
  // The share (%) of the basis taken by the SKUs ranked above it
  shareBefore: number;
  sku: string;
  units: number;
  // Only with VIEW_FINANCIALS
  value?: number | null;
  warehouseId: number;
  windowDays: number;
}

// What a run did.
export interface VelocityRun {
  a: number;
  b: number;
  basis: string;
  c: number;
  // SKUs whose class changed
  changed: number;
  computedAt: string;
  n: number;
  skus: number;
  warehouseId: number;
  windowDays: number;
}

export interface VelocityRunDto {
  warehouseId: number;
}

// A vendor's receipts in a month.
export interface VendorAccuracy {
  // Lines as expected, in percent of lines (100 with no lines)
  lineAccuracyPct: number;
  lines: number;
  linesAsExpected: number;
  // YYYY-MM
  month: string;
  shipments: number;
  // Shipments with no difference
  shipmentsAsExpected: number;
  unitsDamaged: number;
  unitsExpected: number;
  unitsExtra: number;
  unitsOver: number;
  unitsReceived: number;
  unitsShort: number;
  vendorCompanyId?: number | null;
  vendorName: string;
}

// The packing list of a vendor return: what goes back, by lot, with the vendor's RMA number.
export interface VendorPackingList {
  shipFrom?: ManifestAddress | null;
  shipTo?: ManifestAddress | null;
  vendorReturn: VendorReturn;
}

export interface VendorReturn {
  carrierId?: number | null;
  carrierName?: string | null;
  closedAt?: string | null;
  createdAt?: string | null;
  // The credit the vendor gave, entered on close
  creditAmount?: number | null;
  id: number;
  lines: VendorReturnLine[];
  // The shipping load it is picked onto
  loadId?: number | null;
  note?: string | null;
  qty: number;
  // RTV-00004
  rtvNumber: string;
  shipDate?: string | null;
  shippedAt?: string | null;
  // DRAFT, PICKING, SHIPPED, CLOSED or CANCELLED
  status: string;
  // At the lots' cost
  value: number;
  vendorId: number;
  vendorName?: string | null;
  // The vendor's own authorization
  vendorRmaNumber?: string | null;
  warehouseId: number;
}

// A new vendor return (`POST /vendor-returns`).
export interface VendorReturnDto {
  carrierId?: number | null;
  lines: VendorReturnLineDto[];
  note?: string | null;
  shipDate?: string | null;
  // A company that is a vendor
  vendorId: number;
  vendorRmaNumber?: string | null;
  warehouseId: number;
}

export interface VendorReturnLine {
  id: number;
  itemName?: string | null;
  lotCode?: string | null;
  lotId: number;
  note?: string | null;
  pickId?: number | null;
  // PENDING, PICKED or CANCELLED
  pickStatus?: string | null;
  qty: number;
  // RETURN, QC_FAILED, RECALL, DAMAGE, EXPIRED or OTHER
  reason: string;
  // The serials shipped, once it left
  serials: string[];
  sku: string;
  sourceRef?: string | null;
  storageName?: string | null;
  unitCost?: number | null;
}

export interface VendorReturnLineDto {
  lotId: number;
  // Why stock that isn't held goes back (overstock), required for it
  note?: string | null;
  // Base units (the whole lot when left out)
  qty?: number | null;
  // RETURN, QC_FAILED, RECALL, DAMAGE, EXPIRED or OTHER (from the lot's hold when left out)
  reason?: string | null;
}

// A status change (`PUT /vendor-returns/{id}/status`): PICKING, SHIPPED, CLOSED or CANCELLED.
export interface VendorReturnStatusDto {
  // On CLOSED: the credit the vendor gave (the WMS posts nothing for it)
  creditAmount?: number | null;
  status: string;
}

export interface VendorReturnsReport {
  rows: VendorReturnsReportRow[];
  // Stock waiting on an RTV_PENDING hold, not yet on a vendor return
  waitingUnits: number;
  waitingValue: number;
}

// A row of the vendor returns report (`GET /reports/vendor-returns`).
export interface VendorReturnsReportRow {
  // Credits confirmed on the closed returns
  creditReceived: number;
  reason: string;
  returns: number;
  units: number;
  // What was sent, at its cost (the RTV rows)
  valueShipped: number;
  vendorId: number;
  vendorName?: string | null;
}

export interface Warehouse {
  active?: boolean | null;
  addressId?: number | null;
  createdAt?: string | null;
  createdBy?: number | null;
  // Always set on a stored row: the schema says so, for the clients (design.md §24.4)
  id: number;
  name: string;
  updatedAt?: string | null;
  updatedBy?: number | null;
}

export interface WarehouseDockSettings {
  // Closures not yet over
  closures: DockClosure[];
  docks: DockSettings[];
  timeZone: string;
  warehouseId: number;
}

export interface WarehouseDto {
  active?: boolean | null;
  address?: AddressDto | null;
  createdAt?: string | null;
  createdBy?: number | null;
  // Always set on a stored row: the schema says so, for the clients (design.md §24.4)
  id: number;
  name: string;
  updatedAt?: string | null;
  updatedBy?: number | null;
}

// A warehouse's floor map: its size, and every storage space and dock (placed or not).
export interface WarehouseLayout {
  docks: DockView[];
  layoutHeight?: number | null;
  // The published layout version the size comes from
  layoutVersionId?: number | null;
  // `None` until the layout size is set
  layoutWidth?: number | null;
  storage: MapStorage[];
  warehouseId: number;
}

export interface WarehouseSummary {
  active?: boolean | null;
  address: string;
  addressId?: number | null;
  createdAt?: string | null;
  createdBy?: number | null;
  id: number;
  name: string;
  updatedAt?: string | null;
  updatedBy?: number | null;
}

export interface Wave {
  clusterSize: number;
  createdAt?: string | null;
  cutoffAt?: string | null;
  finishedAt?: string | null;
  id: number;
  name: string;
  orders: number;
  releasedAt?: string | null;
  releasedByName?: string | null;
  // PLANNED, RELEASED, PICKING, DONE or CANCELLED
  status: string;
  strategy: string;
  tasksDone: number;
  // Open, assigned or in progress
  tasksLeft: number;
  tasksShort: number;
  tasksTotal: number;
  templateId?: number | null;
  warehouseId: number;
}

export interface WaveDetail {
  byPicker: WaveProgress[];
  byZone: WaveProgress[];
  orders: WaveOrderProgress[];
  wave: Wave;
}

export interface WaveDto {
  // Totes per picker for CLUSTER; default the template's, else 4
  clusterSize?: number | null;
  // When the wave must be picked by (WAVE_AT_RISK before it); default: the template's cutoff today
  cutoffAt?: string | null;
  // Default: the template's name and the time
  name?: string | null;
  rules?: WaveRules | null;
  // Default: the template's, else DISCRETE
  strategy?: string | null;
  templateId?: number | null;
}

// An order a wave would take, with what is left to pick of it on open loads.
export interface WaveOrder {
  carrierName?: string | null;
  customerName?: string | null;
  // Load lines with something left to pick
  lines: number;
  orderId: number;
  orderNumber: string;
  priority: number;
  // Base units left to pick
  qty: number;
  requestedShipDate?: string | null;
  shipMethod?: string | null;
  status: string;
}

export interface WaveOrderProgress {
  orderId: number;
  orderNumber: string;
  status: string;
  tasksLeft: number;
  tasksTotal: number;
  toteScanCode?: string | null;
}

export interface WavePreview {
  // At least one task per line; more where a line takes several lots
  estimatedTasks: number;
  lines: number;
  orders: WaveOrder[];
  qty: number;
}

// Task counts of a wave for one zone or one picker.
export interface WaveProgress {
  done: number;
  // The storage region, or the picker's name; null: no region, or not assigned
  key?: string | null;
  left: number;
  short: number;
  total: number;
}

// Which orders a wave takes. Every rule left out matches everything.
export interface WaveRules {
  carrierCompanyId?: number | null;
  // Stop adding orders before the wave passes this many lines
  maxLines?: number | null;
  maxOrders?: number | null;
  // Orders of this priority or more urgent (1 is most urgent)
  maxPriority?: number | null;
  // Only these orders (still checked to be pickable)
  orderIds?: number[] | null;
  // Orders due to ship on or before this day
  shipBy?: string | null;
  shipMethod?: string | null;
  warehouseId: number;
}

export interface WaveTemplate {
  carrierCompanyId?: number | null;
  clusterSize?: number | null;
  // HH:MM on the warehouse's clock (its `time_zone`)
  cutoffTime?: string | null;
  id: number;
  maxLines?: number | null;
  maxOrders?: number | null;
  maxPriority?: number | null;
  name: string;
  shipMethod?: string | null;
  shipWithinDays?: number | null;
  strategy: string;
  warehouseId: number;
}

export interface WaveTemplateDto {
  carrierCompanyId?: number | null;
  clusterSize?: number | null;
  cutoffTime?: string | null;
  maxLines?: number | null;
  maxOrders?: number | null;
  maxPriority?: number | null;
  name: string;
  shipMethod?: string | null;
  shipWithinDays?: number | null;
  strategy?: string;
  warehouseId: number;
}

export interface Webhook {
  createdAt?: string | null;
  // Comma-separated event names, or `*`
  events: string;
  id: number;
  lastDetail?: string | null;
  // The last delivery's status (SENT or FAILED)
  lastStatus?: string | null;
  name: string;
  url: string;
}

export interface WebhookDto {
  // Event names (see `GET /api/integrations/events`); empty or `["*"]` for all
  events?: string[];
  name: string;
  url: string;
}

// What a work order needs at its assembly location, and what is there.
export interface WorkOrderLine {
  // Stored at the assembly location now
  atAssembly: number;
  needed: number;
  sku: string;
}

// A piece of floor work.
export interface WorkTask {
  countId?: number | null;
  detail: string;
  // `KIND:id`, to skip it in the next request
  key: string;
  // PICK, MOVE, REPLENISH, RECEIVE, PUTAWAY, COUNT or YARD_MOVE
  kind: string;
  loadId?: number | null;
  // Where to go
  location?: string | null;
  palletId?: number | null;
  pickId?: number | null;
  // What to scan first: a pallet, lot or storage location
  scanCode?: string | null;
  // ASSIGNED (claimed, not started) or IN_PROGRESS (started; resume it)
  status: string;
  // The stored task (`/tasks/{id}`)
  taskId?: number | null;
  title: string;
  // CLUSTER: the tote the pick goes into (design.md §17.6)
  toteScanCode?: string | null;
}

export interface Worker {
  // METADATA: Active flag
  active?: boolean | null;
  addressId?: number | null;
  // METADATA: Created at timestamp
  createdAt?: string | null;
  // METADATA: Created by user id
  createdBy?: number | null;
  // Default shift number for the worker (1 = morning, 2 = swing, 3 = overnite)
  defaultShiftNumber: number;
  defaultWarehouseId: number;
  id?: number | null;
  phoneNumber?: string | null;
  // Comma-separated list of skills (e.g. forklift, pallet jack, etc)
  skills: string;
  // METADATA: Updated at timestamp
  updatedAt?: string | null;
  // METADATA: Updated by user id
  updatedBy?: number | null;
  userId: number;
}

export interface WorkerKpis {
  // Clocked in with a task in progress or on indirect work
  busy: number;
  // Users clocked in now
  clockedIn: number;
  // Clocked in with nothing going on (design.md §21.2)
  idle: number;
  // Workers assigned to a shift running now
  onShift: number;
}

export interface WorkerPin {
  // The worker's badge code (the QR code on their badge). Optional: a worker without a badge
  // gets a new random code. If given, it must match the badge the worker already has.
  badgeCode?: string | null;
  // 4 to 8 digits. Stored as an Argon2 hash.
  badgePin: string;
  // The id the mobile app shows in its Settings screen. Badge logins are accepted only from
  // this device; registering again moves the badge to the new device.
  deviceId: string;
}

export interface WorkerSummary {
  // METADATA: Active flag
  active?: boolean | null;
  addressId?: number | null;
  // Badge (QR) code for the worker
  badgeCode?: string | null;
  city?: string | null;
  country?: string | null;
  // METADATA: Created at timestamp
  createdAt?: string | null;
  // METADATA: Created by user id
  createdBy?: number | null;
  defaultShiftNumber: number;
  defaultWarehouseId: number;
  emailAddress: string;
  firstName?: string | null;
  id: number;
  lastName?: string | null;
  phoneNumber?: string | null;
  postalCode?: string | null;
  region?: string | null;
  role?: string | null;
  shift: string;
  skills: string;
  state?: string | null;
  street1?: string | null;
  street2?: string | null;
  // METADATA: Updated at timestamp
  updatedAt?: string | null;
  // METADATA: Updated by user id
  updatedBy?: number | null;
  userId: number;
  username: string;
  warehouse: string;
}

// What a worker may be given (`PUT /tasks/workers/{id}`).
export interface WorkerTasksDto {
  // The kinds, in the order they get them; empty: by their role
  kinds?: string[];
  // The storage regions they work; empty: all
  zones?: string[];
}

// A worker's own details (`PUT /api/workers/{id}`). Their name and email are the user account's.
export interface WorkerUpdateDto {
  // 1 = morning, 2 = swing, 3 = overnight
  defaultShiftNumber: number;
  defaultWarehouseId: number;
  phoneNumber?: string | null;
  // Comma-separated list of skills
  skills?: string;
}

// The yard at a warehouse: its spots, its docks with the trailer on each, and the trailers.
export interface Yard {
  docks: YardDock[];
  spots: YardSpot[];
  trailers: YardTrailer[];
  warehouseId: number;
}

// A dock and the trailer at it.
export interface YardDock {
  // INBOUND, OUTBOUND or BOTH
  direction: string;
  id: number;
  mapHeight?: number | null;
  mapWidth?: number | null;
  mapX?: number | null;
  mapY?: number | null;
  name: string;
  scanCode?: string | null;
  trailerId?: number | null;
  trailerNumber?: string | null;
}

// A yard move to make: to a spot or a dock.
export interface YardMoveDto {
  note?: string | null;
  // 1 (most urgent) to 5; default 3
  priority?: number | null;
  toDockId?: number | null;
  toSpotId?: number | null;
  trailerId: number;
}

// A place in the yard, with the trailer on it.
export interface YardSpot {
  id: number;
  mapHeight?: number | null;
  mapWidth?: number | null;
  mapX?: number | null;
  mapY?: number | null;
  name: string;
  // What the jockey scans (the name when not set)
  scanCode?: string | null;
  // PARKING, STAGING or DROP
  spotType: string;
  trailerId?: number | null;
  trailerNumber?: string | null;
  warehouseId: number;
}

// A new or changed yard spot.
export interface YardSpotDto {
  mapHeight?: number | null;
  mapWidth?: number | null;
  mapX?: number | null;
  mapY?: number | null;
  // Up to 32 characters, unique in the warehouse
  name: string;
  scanCode?: string | null;
  // PARKING (default), STAGING or DROP
  spotType?: string | null;
}

// A trailer on site (or one that has left), with where it is, its loads and its clocks.
export interface YardTrailer {
  arrivedAt: string;
  arrivedVisitId?: number | null;
  carrierCompanyId?: number | null;
  carrierName?: string | null;
  departedAt?: string | null;
  // The visit that hooked it to take it away (set before it leaves)
  departedVisitId?: number | null;
  // Minutes past the free time (0 within it)
  detentionMinutes: number;
  dockId?: number | null;
  dockName?: string | null;
  // Minutes since it arrived (to its departure, once gone)
  dwellMinutes: number;
  // The carrier's free time before detention
  freeHours: number;
  id: number;
  loads: TrailerLoad[];
  // "Dock #1", "Spot S1", or "Not placed"
  location: string;
  // The live yard move, if any
  moveTaskId?: number | null;
  // Where the live yard move takes it
  moveTo?: string | null;
  movedAt?: string | null;
  note?: string | null;
  sealNumber?: string | null;
  spotName?: string | null;
  // EMPTY, LOADED or PARTIAL
  state: string;
  trailerNumber: string;
  warehouseId: number;
  yardSpotId?: number | null;
}
