# Reporting views

The documented, stable views a BI tool reads through the reporting API (agent_docs/design.md §22.3,
decision D5). They are made by migration `0043_reporting_views.sql`.

**Stability.** A column may be added to a view; none is renamed or removed, and its meaning doesn't change, without a new
view name. `src/tests/reporting.rs` checks this file against the views' columns, so the two can't drift apart.

## Reading them

- Create an API key with role **reporting** (Integrations → API keys). It may call `/api/reporting/...` and nothing else.
- `GET /api/reporting/$metadata`: every view with its columns, key and `since` column, and the KPI definitions.
- `GET /api/reporting/{view}?warehouseId=&since=&page=&format=csv`: up to 10,000 rows a page, in the key's order. `nextPage`
  (or the `X-Next-Page` header for CSV) names the next page while pages are full. `since` (a date or `YYYY-MM-DDTHH:MM:SSZ`) keeps
  rows whose since column is at or after it, for incremental loads; rows can change after they are read, so reload from your
  last read time.
- `GET /api/reporting/kpis?warehouseId=&from=&to=&grain=`: the live KPIs (§22.1), as `GET /api/kpis`.
- Send the key in the `X-API-Key` header. Each key may make `reporting_requests_per_minute` requests a minute (default 60;
  0 = no limit); past it the answer is 429.
- Times are UTC; dates are as stored. Booleans are 0 or 1.

For Power BI or Excel, use *Get data → Web* with the CSV URL and the header; page by `page`. Pages are read whole, not streamed
(KI-129).

## rpt_inventory

One row per lot on hand (status RECEIVED, STORED or PICKED, quantity above 0).
Key `lot_id`; `since` reads `updated_at`.

| Column | Type | Meaning |
|---|---|---|
| `lot_id` | INTEGER | Lot id |
| `warehouse_id` | BIGINT | Warehouse id |
| `warehouse` | VARCHAR(256) | Warehouse name |
| `sku` | VARCHAR(64) | Item SKU |
| `item_name` | VARCHAR(128) | Item name |
| `status` | VARCHAR(16) | Status |
| `qty` | BIGINT | Quantity |
| `uom` | VARCHAR(64) | Unit of measure |
| `lot_code` | VARCHAR(64) | Lot scan code |
| `best_by` | computed | Best-by date |
| `pallet_id` | BIGINT | Pallet id |
| `pallet_lpn` | VARCHAR(64) | Pallet scan code (LPN) |
| `storage_id` | BIGINT | Location id |
| `location` | VARCHAR(256) | Location name |
| `region` | VARCHAR(64) | Storage region |
| `space_type` | VARCHAR(16) | Location type |
| `holds` | computed | Hold reasons on the lot, comma-separated |
| `unit_cost` | computed | Unit cost (the lot's, else the item's) |
| `value` | computed | qty × unit_cost |
| `created_at` | computed | Created (UTC, `YYYY-MM-DD HH:MM:SS`) |
| `updated_at` | computed | Last changed (UTC) |

## rpt_ledger

One row per inventory ledger entry: every receipt, putaway, move, pick, ship, adjustment, count and status change.
Key `transaction_id`; `since` reads `created_at`.

| Column | Type | Meaning |
|---|---|---|
| `transaction_id` | INTEGER | Ledger entry id |
| `warehouse_id` | BIGINT | Warehouse id |
| `warehouse` | VARCHAR(256) | Warehouse name |
| `txn_type` | VARCHAR(24) | RECEIVE, PUTAWAY, MOVE, PICK, SHIP, ADJUST, COUNT, STATUS, … |
| `sku` | VARCHAR(64) | Item SKU |
| `lot_id` | BIGINT | Lot id |
| `qty` | BIGINT | Quantity |
| `qty_delta` | BIGINT | Change to on-hand units (0 for a move) |
| `from_storage_id` | BIGINT | From location id |
| `from_location` | VARCHAR(256) | From location name |
| `to_storage_id` | BIGINT | To location id |
| `to_location` | VARCHAR(256) | To location name |
| `from_status` | VARCHAR(16) | Lot status before |
| `to_status` | VARCHAR(16) | Lot status after |
| `reason_code` | VARCHAR(32) | Adjustment or hold reason |
| `ref_type` | VARCHAR(24) | What the entry was for (LOAD, PALLET, ORDER, ADJUSTMENT, …) |
| `ref_id` | BIGINT | Its id |
| `note` | VARCHAR(255) | Note |
| `unit_cost` | REAL | Unit cost (the lot's, else the item's) |
| `extended_cost` | REAL | Units × unit cost |
| `created_at` | computed | Created (UTC, `YYYY-MM-DD HH:MM:SS`) |
| `created_by` | BIGINT | User id |
| `created_by_name` | computed | User name |

## rpt_orders

One row per active customer order.
Key `order_id`; `since` reads `updated_at`.

| Column | Type | Meaning |
|---|---|---|
| `order_id` | INTEGER | Order id |
| `warehouse_id` | BIGINT | Warehouse id |
| `warehouse` | VARCHAR(256) | Warehouse name |
| `order_number` | VARCHAR(64) | Order number |
| `customer_id` | BIGINT | Customer company id |
| `customer` | VARCHAR(256) | Customer name |
| `customer_po` | VARCHAR(64) | Customer PO |
| `status` | VARCHAR(20) | Status |
| `priority` | TINYINT | Priority |
| `requested_ship_date` | computed | Requested ship date |
| `requested_delivery_date` | computed | Requested delivery date |
| `ship_method` | VARCHAR(16) | Ship method |
| `ship_to_name` | VARCHAR(256) | Ship-to name |
| `ship_to_city` | VARCHAR(128) | Ship-to city |
| `ship_to_state` | VARCHAR(64) | Ship-to state |
| `ship_to_country` | VARCHAR(64) | Ship-to country |
| `shipped_at` | computed | When the last of its stock left on a completed shipping load (UTC) |
| `created_at` | computed | Created (UTC, `YYYY-MM-DD HH:MM:SS`) |
| `updated_at` | computed | Last changed (UTC) |

## rpt_order_lines

One row per active order line, with what was picked and shipped against it.
Key `order_line_id`; `since` reads `updated_at`.

| Column | Type | Meaning |
|---|---|---|
| `order_line_id` | INTEGER | Order line id |
| `order_id` | BIGINT | Order id |
| `order_number` | VARCHAR(64) | Order number |
| `warehouse_id` | BIGINT | Warehouse id |
| `line_number` | INTEGER | Line number |
| `sku` | VARCHAR(64) | Item SKU |
| `item_name` | VARCHAR(128) | Item name |
| `qty_ordered` | BIGINT | Units ordered |
| `qty_picked` | computed | Units picked |
| `qty_shipped` | computed | Units on completed shipping loads |
| `created_at` | computed | Created (UTC, `YYYY-MM-DD HH:MM:SS`) |
| `updated_at` | computed | Last changed (UTC) |

## rpt_shipments

One row per active shipping load.
Key `load_id`; `since` reads `updated_at`.

| Column | Type | Meaning |
|---|---|---|
| `load_id` | INTEGER | Load id |
| `warehouse_id` | BIGINT | Warehouse id |
| `warehouse` | VARCHAR(256) | Warehouse name |
| `reference_number` | VARCHAR(256) | Load reference |
| `status` | VARCHAR(16) | Status |
| `carrier_id` | BIGINT | Carrier company id |
| `carrier` | VARCHAR(256) | Carrier name |
| `dock_id` | BIGINT | Dock id |
| `scheduled_at` | computed | Expected (UTC) |
| `completed_at` | computed | Completed (UTC) |
| `order_lines` | computed | Order lines picked onto it |
| `units` | computed | Units |
| `transfer_id` | BIGINT | Transfer id, for a transfer between warehouses |
| `vendor_return_id` | BIGINT | Vendor return id, for a return to vendor |
| `created_at` | computed | Created (UTC, `YYYY-MM-DD HH:MM:SS`) |
| `updated_at` | computed | Last changed (UTC) |

## rpt_receipts

One row per receipt line of a receiving load: expected against received.
Key `receipt_line_id`; `since` reads `received_at`.

| Column | Type | Meaning |
|---|---|---|
| `receipt_line_id` | INTEGER | Receipt line id |
| `load_id` | BIGINT | Load id |
| `reference_number` | VARCHAR(256) | Load reference |
| `warehouse_id` | BIGINT | Warehouse id |
| `vendor_id` | BIGINT | Vendor company id |
| `vendor` | VARCHAR(256) | Vendor name |
| `sku` | VARCHAR(64) | Item SKU |
| `lot_code` | VARCHAR(64) | Lot scan code |
| `qty_expected` | BIGINT | Units on the ASN |
| `qty_received` | BIGINT | Units received |
| `qty_damaged` | BIGINT | Units received damaged |
| `damage_reason` | VARCHAR(64) | Damage reason |
| `never_arrived` | BOOL | 1 when the line never arrived |
| `arrived_at` | computed | Load arrival (UTC) |
| `received_at` | computed | Line received (UTC) |

## rpt_tasks

One row per active floor task (Group F).
Key `task_id`; `since` reads `updated_at`.

| Column | Type | Meaning |
|---|---|---|
| `task_id` | INTEGER | Task id |
| `warehouse_id` | BIGINT | Warehouse id |
| `kind` | VARCHAR(16) | PICK, PUTAWAY, REPLENISH, MOVE, COUNT, … |
| `status` | VARCHAR(16) | Status |
| `priority` | TINYINT | Priority |
| `order_id` | BIGINT | Order id |
| `load_id` | BIGINT | Load id |
| `lot_id` | BIGINT | Lot id |
| `from_storage_id` | BIGINT | From location id |
| `to_storage_id` | BIGINT | To location id |
| `zone` | VARCHAR(64) | Zone |
| `done_by` | BIGINT | User id who did it |
| `done_by_name` | computed | Their name |
| `units` | BIGINT | Units |
| `lines` | INTEGER | Lines |
| `short_qty` | BIGINT | Units short |
| `distance_m` | REAL | Travel distance (m) |
| `standard_seconds` | REAL | Engineered standard (s) |
| `actual_seconds` | INTEGER | Timed seconds |
| `started_at` | computed | Started (UTC) |
| `finished_at` | computed | Finished (UTC) |
| `created_at` | computed | Created (UTC, `YYYY-MM-DD HH:MM:SS`) |
| `updated_at` | computed | Last changed (UTC) |

## rpt_items

One row per active item.
Key `item_id`; `since` reads `updated_at`.

| Column | Type | Meaning |
|---|---|---|
| `item_id` | INTEGER | Item id |
| `sku` | VARCHAR(64) | Item SKU |
| `name` | VARCHAR(128) | Name |
| `uom` | VARCHAR(64) | Unit of measure |
| `unit_cost` | DECIMAL | Unit cost (the lot's, else the item's) |
| `safety_stock_qty` | INTEGER | Safety stock |
| `vendor_id` | BIGINT | Vendor company id |
| `vendor` | VARCHAR(256) | Vendor name |
| `temperature_min` | DECIMAL | Lowest storage temperature |
| `temperature_max` | DECIMAL | Highest storage temperature |
| `hazmat` | BOOLEAN | 1 for hazardous material |
| `serial_tracking` | VARCHAR(8) | Serial tracking (NONE, OUTBOUND or FULL) |
| `graded_from_sku` | VARCHAR(64) | The SKU it is a graded version of |
| `created_at` | computed | Created (UTC, `YYYY-MM-DD HH:MM:SS`) |
| `updated_at` | computed | Last changed (UTC) |

## rpt_locations

One row per active storage location.
Key `location_id`; `since` reads `updated_at`.

| Column | Type | Meaning |
|---|---|---|
| `location_id` | INTEGER | Location id |
| `warehouse_id` | BIGINT | Warehouse id |
| `warehouse` | VARCHAR(256) | Warehouse name |
| `name` | VARCHAR(256) | Name |
| `scan_code` | VARCHAR(64) | Scan code |
| `region` | VARCHAR(64) | Storage region |
| `space_type` | VARCHAR(16) | Location type |
| `capacity` | INTEGER | Positions |
| `temperature` | DECIMAL | Temperature |
| `pick_sequence` | INTEGER | Pick path order |
| `shelf_width` | DECIMAL | Width |
| `shelf_height` | DECIMAL | Height |
| `shelf_depth` | DECIMAL | Depth |
| `max_weight` | REAL | Weight limit |
| `slottable` | BOOL | 1 when slotting may place items here |
| `created_at` | computed | Created (UTC, `YYYY-MM-DD HH:MM:SS`) |
| `updated_at` | computed | Last changed (UTC) |
