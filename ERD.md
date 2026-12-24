# Entity Relationship Diagram

```mermaid
erDiagram
    addresses {
        int id PK
        varchar street1
        varchar street2
        varchar city
        varchar state
        varchar country
        varchar postal_code
        decimal latitude
        decimal longitude
        varchar contact_name
        varchar contact_phone
        varchar contact_email
        varchar contact_fax
        varchar contact_url
    }

    users {
        int id PK
        varchar username
        varchar password
        varchar email_address
        varchar first_name
        varchar last_name
        varchar role
    }

    workers {
        int id PK
        bigint user_id FK
        varchar phone_number
        bigint address_id FK
        int default_shift_number
        bigint default_warehouse_id
        varchar default_job
        varchar skills
    }

    user_devices {
        int id PK
        bigint user_id FK
        varchar badge_code
        varchar badge_pin
        varchar device_id
    }

    auth_events {
        int id PK
        bigint user_id FK
        varchar type
        bool mobile_sign_in
        decimal latitude
        decimal longitude
        varchar device_id
    }

    timeclock {
        int id PK
        bigint user_id FK
        timestamp clock_in
        timestamp clock_out
    }

    warehouses {
        int id PK
        varchar name
        bigint address_id FK
    }

    warehouse_layouts {
        int id PK
        bigint warehouse_id FK
        int layout_width
        int layout_height
    }

    layout_versions {
        int id PK
        bigint warehouse_id FK
        int version
        varchar status "DRAFT, PUBLISHED, ARCHIVED"
        varchar units "FT or M"
        int floor_width "mm"
        int floor_depth "mm"
        int clear_height "mm"
        int based_on FK
        int revision
        int published_by FK
    }

    layout_objects {
        int id PK
        int version_id FK
        varchar object_key "kept across versions"
        varchar kind
        varchar name
        int x "mm"
        int y "mm"
        int rotation
        int width
        int depth
        int height
        varchar region
        text props "JSON"
    }

    layout_templates {
        int id PK
        bigint warehouse_id FK
        varchar name
        varchar kind
        text props "JSON"
        boolean active
    }

    docks {
        int id PK
        varchar name
        varchar layout_object_key
        varchar direction "INBOUND, OUTBOUND, BOTH (0030)"
        varchar scan_code "what the yard jockey scans; the name when not set (0032)"
        bigint warehouse_id FK
    }

    dock_hours {
        int id PK
        bigint dock_id FK
        int weekday "0 = Monday"
        varchar opens "HH:MM local"
        varchar closes "HH:MM local; <= opens = next morning"
    }

    dock_closures {
        int id PK
        bigint warehouse_id FK
        bigint dock_id "0 = every dock"
        timestamp starts_at
        timestamp ends_at
        varchar reason
        bool active
    }

    dock_appointments {
        int id PK
        bigint warehouse_id FK
        bigint dock_id FK
        varchar direction
        timestamp starts_at
        timestamp ends_at
        bigint carrier_company_id FK
        bigint vendor_company_id
        bigint customer_company_id
        varchar reference
        varchar contact_email
        varchar status "BOOKED ARRIVED AT_DOCK DONE NO_SHOW CANCELLED"
        timestamp arrived_at
        int arrival_minutes "negative = early"
        bigint booked_by FK
    }

    appointment_loads {
        int id PK
        bigint appointment_id FK
        bigint load_id FK
    }

    user_invitations {
        int id PK
        bigint user_id FK
        varchar token_hash "SHA-256, unique"
        timestamp expires_at
        timestamp used_at
        timestamp accepted_at
        bigint created_by
    }

    receipt_lines {
        int id PK
        bigint load_id FK
        bigint pallet_id FK
        bigint lot_id FK "unique"
        bigint warehouse_id
        varchar sku
        varchar lot_code
        bigint qty_expected
        bigint qty_received "good units"
        bigint qty_damaged
        varchar damage_reason
        bigint damaged_lot_id FK "the split-off lot on a DAMAGE hold"
        varchar note
        bool never_arrived
        bigint received_by
        timestamp received_at
    }

    receipt_extras {
        int id PK
        bigint load_id FK
        bigint pallet_id FK "a new pallet"
        bigint lot_id FK
        bigint warehouse_id
        varchar sku
        bigint qty
        varchar lot_code
        timestamp best_by
        varchar note
        bigint created_by
        timestamp created_at
    }

    receipt_photos {
        bigint pallet_id PK
        bigint load_id FK
        varchar content_type
        blob data
        bigint created_by
        timestamp created_at
    }

    receipt_reports {
        int id PK
        bigint load_id FK "unique"
        bigint warehouse_id
        bigint vendor_company_id FK
        bigint lines
        bigint lines_as_expected
        bigint units_expected
        bigint units_received
        bigint units_damaged
        bigint units_short
        bigint units_over
        bigint units_extra
        bool discrepancy
        varchar status "OPEN, SENT, ACKNOWLEDGED"
        varchar note
        varchar email_status "NONE, PENDING, SENT, FAILED, SKIPPED"
        varchar email_note
        bigint email_attempts
        timestamp next_email_at
        timestamp sent_at
        varchar sent_to
        bigint acknowledged_by
        timestamp acknowledged_at
        timestamp created_at
        timestamp updated_at
        bigint updated_by
    }

    job_runs {
        varchar job PK "VELOCITY, SPACE"
        date last_run_on
        timestamp last_run_at
        text note
    }

    item_velocity {
        int id PK
        bigint warehouse_id FK "unique with sku"
        varchar sku
        int window_days
        bigint pick_lines
        bigint units
        real value
        bigint orders
        real avg_daily_units
        int rank
        real share_before
        varchar abc_class "A, B, C, N"
        varchar computed_class
        bool class_locked
        varchar basis
        timestamp computed_at
    }

    item_velocity_history {
        int id PK
        bigint warehouse_id FK
        varchar sku
        varchar old_class
        varchar new_class
        varchar source "RUN, MANUAL"
        timestamp changed_at
        bigint changed_by
    }

    space_snapshots {
        int id PK
        date snapshot_on "unique with warehouse, region, type"
        bigint warehouse_id FK
        varchar storage_region
        varchar space_type
        bigint locations
        bigint locations_empty
        bigint positions_capacity
        bigint positions_used
        real cube_capacity
        real cube_used
        bigint cube_unknown_units
        real weight_used
    }

    slotting_runs {
        int id PK
        bigint warehouse_id FK
        varchar scope "PICK_FACES, ALL"
        varchar status "DRAFT, APPLIED, DISCARDED"
        varchar cost_mode "MAP, SEQUENCE"
        bigint moves
        real expected_saving
        real cost_before
        real cost_after
        timestamp created_at
        timestamp applied_at
    }

    slotting_moves {
        int id PK
        bigint run_id FK
        varchar sku
        bigint face_id FK
        bigint from_storage_id FK
        bigint to_storage_id FK
        bigint swap_with_move_id FK
        bigint via_storage_id FK "a swap's temporary location"
        real travel_saving
        varchar status "PROPOSED, ACCEPTED, REJECTED, TASKED, DONE, SKIPPED"
        varchar phase
    }

    return_reasons {
        varchar code PK
        varchar description
        bool active
    }

    rmas {
        int id PK
        bigint warehouse_id FK
        varchar rma_number
        bigint customer_id FK
        bigint order_id FK
        varchar rma_type "CUSTOMER, RECALL"
        bigint recall_id FK
        bool unauthorized "made at the dock"
        varchar status "OPEN, PARTIALLY_RECEIVED, RECEIVED, CLOSED, CANCELLED, EXPIRED"
        timestamp expires_at
        varchar customer_reference
        bigint load_id FK "a bulk return's receiving load"
    }

    rma_lines {
        int id PK
        bigint rma_id FK
        int line_number
        varchar sku
        bigint qty_authorized
        bigint order_line_id FK
        varchar return_reason FK
        varchar expected_lot_code
        text serials
    }

    rma_receipts {
        int id PK
        bigint rma_line_id FK
        bigint lot_id FK "the returned lot"
        bigint qty
        varchar condition "SEALED, OPENED, DAMAGED"
        bigint original_lot_id FK "the lot it shipped from"
        bool over_receipt
        timestamp received_at
    }

    return_arrivals {
        int id PK
        bigint warehouse_id FK
        bigint customer_id FK
        varchar order_number
        varchar decision "REFUSED, RMA_CREATED"
        bigint rma_id FK
        timestamp recorded_at
    }

    return_dispositions {
        int id PK
        bigint rma_receipt_id FK
        bigint lot_id FK
        bigint qty
        varchar disposition "RESTOCK, QUARANTINE, REFURBISH, RETURN_TO_VENDOR, DISPOSE"
        varchar graded_sku
        bigint vendor_id FK
        bool followup "a refurbish completed"
        bigint adjustment_id FK
        bigint move_task_id FK
        timestamp decided_at
    }

    kpi_targets {
        bigint warehouse_id PK "0 = every warehouse"
        varchar kpi PK
        real target
        real warning
    }

    report_views {
        int id PK
        varchar report_id "a registered report"
        varchar name
        text params "JSON"
        text columns "JSON"
        bigint owner_id FK
        bool shared
    }

    report_schedules {
        int id PK
        bigint view_id FK
        varchar format "CSV, XLSX"
        varchar frequency "DAILY, WEEKLY, MONTHLY"
        varchar run_time "HH:MM local"
        text recipients "JSON user ids"
        bigint owner_id FK
        timestamp next_run_at
        timestamp retry_at
    }

    report_runs {
        int id PK
        bigint schedule_id FK
        int attempt
        varchar status "SENT, PARTIAL, FAILED, EMPTY"
    }

    report_downloads {
        varchar token PK
        bigint run_id FK
        blob data
        timestamp expires_at
    }

    vendor_returns {
        int id PK
        bigint warehouse_id FK
        varchar rtv_number
        bigint vendor_id FK
        varchar vendor_rma_number
        varchar status "DRAFT, PICKING, SHIPPED, CLOSED, CANCELLED"
        bigint load_id FK
        real credit_amount
        timestamp shipped_at
    }

    vendor_return_lines {
        int id PK
        bigint vendor_return_id FK
        bigint lot_id FK
        varchar sku
        bigint qty
        varchar reason "RETURN, QC_FAILED, RECALL, DAMAGE, EXPIRED, OTHER"
        bigint pick_id FK
    }

    recalls {
        int id PK
        varchar recall_number
        varchar sku
        bigint warehouse_id "0 = every warehouse"
        varchar source
        varchar severity
        varchar disposition "QUARANTINE, RETURN_TO_VENDOR, DISPOSE"
        varchar status "DRAFT, ACTIVE, RECOVERING, CLOSED"
        timestamp opened_at
        timestamp closed_at
    }

    recall_scopes {
        int id PK
        bigint recall_id FK
        varchar scope_type "LOT_CODES, BEST_BY, RECEIVED, SERIALS"
        text vals
        date date_from
        date date_to
    }

    recall_customers {
        int id PK
        bigint recall_id FK
        bigint customer_id FK
        bigint order_line_id FK
        bigint qty_shipped
        bigint qty_recovered
        bigint rma_id FK
        varchar status "TO_NOTIFY, NOTIFIED, RECOVERED, WRITTEN_OFF"
    }

    yard_spots {
        int id PK
        bigint warehouse_id FK
        varchar name "unique per warehouse while active"
        varchar spot_type "PARKING, STAGING, DROP"
        varchar scan_code
        real map_x
        real map_y
        real map_width
        real map_height
        bool active
    }

    yard_trailers {
        int id PK
        bigint warehouse_id FK
        varchar trailer_number "unique on site"
        bigint carrier_company_id FK
        varchar carrier_name
        varchar seal_number
        varchar state "EMPTY, LOADED, PARTIAL"
        bigint yard_spot_id FK "or dock_id, never both"
        bigint dock_id FK
        bigint arrived_visit_id FK
        bigint departed_visit_id FK "the visit that hooks it"
        timestamp arrived_at
        timestamp moved_at
        timestamp departed_at
        varchar note
    }

    yard_trailer_loads {
        bigint trailer_id PK
        bigint load_id PK
    }

    storage_space {
        int id PK
        varchar name
        varchar layout_object_key "with bay, level, position: a generated location's identity"
        int bay
        int level
        int position
        varchar storage_region
        varchar space_type
        varchar scan_code
        bigint warehouse_id FK
        decimal shelf_width
        decimal shelf_height
        decimal shelf_depth
        decimal temperture
        real level_height "shelf floor above the ground (slotting)"
        real max_weight
        bool slottable
    }

    shifts {
        int id PK
        bigint warehouse_id FK
        varchar shift_id
        timestamp start_time
        timestamp end_time
    }

    shift_workers {
        int id PK
        bigint shift_id FK
        bigint worker_id FK
        timestamp clock_in
        timestamp clock_out
    }

    schedules {
        int id PK
        bigint warehouse_id FK
        varchar shift_id
        bigint worker_id FK
        timestamp start_date
        timestamp end_date
    }

    schedule_pallets {
        int id PK
        bigint schedule_id FK
        bigint pallet_id FK
        bigint load_id FK
        bigint storage_id FK
        bigint dock_id FK
    }

    items {
        int id PK
        bigint prefered_warehouse_id FK
        varchar prefered_storage_region
        varchar sku
        varchar name
        varchar default_uom
        int safety_stock_qty
        int saftey_stock_reorder_qty
        bigint prefered_vendor_id
        decimal default_uom_weight
        decimal default_uom_height
        decimal default_uom_width
        decimal default_uom_depth
        decimal temperture_max
        decimal temperture_min
        varchar image_id
    }

    loads {
        int id PK
        varchar load_type
        varchar status
        bigint warehouse_id FK
        bigint customer_address_id
        bigint dock_id
        varchar reference_number
        timestamp expected_delivery
        timestamp actual_delivery
        timestamp completed_at
        bigint vendor_company_id FK "receiving loads (design.md §19.2)"
    }

    pallets {
        int id PK
        varchar scan_code
        bigint warehouse_id FK
        bigint load_id FK
        varchar container_type
        bigint parent_id FK
    }

    load_pallets {
        int id PK
        bigint load_id FK
        bigint pallet_id FK
    }

    lots {
        int id PK
        varchar status
        bigint warehouse_id FK
        varchar sku
        timestamp item_best_by_date
        bigint item_qty
        varchar scan_code
        bigint pallet_id FK
        bigint storage_id FK
        real unit_cost
    }

    average_costs {
        bigint warehouse_id PK
        varchar sku PK
        real avg_cost
    }

    companies {
        int id PK
        varchar name
        varchar company_type
        bigint address_id FK
        varchar contact_name
        varchar contact_phone
        varchar contact_email
        varchar contact_fax
        varchar contact_url
        bool is_carrier
        bool is_vendor
        bool is_customer
        varchar receiving_report_email "a vendor's receipt reports go here, else contact_email"
        int detention_free_hours "a carrier's free yard time before detention, default 2 (0032)"
    }

    container_details {
        int id PK
        varchar container_type
        varchar plate_number
        int number_of_containers
        varchar reference_number
        varchar carrier_name
        varchar carrier_reference_number
        bigint carrier_company_id
        varchar driver_name
        varchar driver_phone
        varchar driver_license
        varchar driver_license_state
        timestamp driver_license_expiration
    }

    container_loads {
        int id PK
        bigint container_id FK
        bigint load_id FK
    }

    exceptions {
        int id PK
        bigint warehouse_id FK
        varchar location_details
        varchar status
        int level
        int code
        bigint ref_id
        varchar message
        int resolve_action_id
        bigint resolve_ref_id
        varchar resolve_note
    }

    exception_resolve_actions {
        int id PK
        bigint exception_id FK
        bigint action_id
        varchar text
        bigint ref_id
    }

    maintenance_issues {
        int id PK
        bigint warehouse_id FK
        varchar issue_type
        varchar description
        varchar status
        varchar priority
        bigint assigned_to FK
        bigint assigned_by FK
        timestamp assigned_at
        bigint resolved_by FK
        timestamp resolved_at
        varchar resolved_notes
    }

    settings {
        int id PK
        bigint warehouse_id
        varchar name
        varchar value
    }

    transfers {
        int id PK
        int from_warehouse_id FK
        int to_warehouse_id FK
        varchar status
        datetime ship_date
        datetime expected_date
        varchar carrier
        int shipping_load_id FK
        int receiving_load_id FK
    }

    transfer_lines {
        int id PK
        int transfer_id FK
        varchar sku
        int qty
    }

    serials {
        int id PK
        varchar sku
        varchar serial
        int lot_id FK
        varchar status
        int order_id FK
        int load_id FK
    }

    serial_events {
        int id PK
        int serial_id FK
        varchar event
        int lot_id
        varchar ref_type
        int ref_id
    }

    kit_boms {
        int id PK
        varchar kit_sku
        datetime effective_from
    }

    kit_bom_lines {
        int id PK
        int bom_id FK
        varchar component_sku
        int qty
    }

    kit_work_orders {
        int id PK
        int warehouse_id FK
        varchar direction
        varchar kit_sku
        int bom_id FK
        int qty
        varchar status
        int assembly_storage_id FK
        int source_lot_id FK
        int result_lot_id FK
    }

    pick_faces {
        int id PK
        int warehouse_id FK
        int storage_id FK
        varchar sku
        int min_qty
        int max_qty
        varchar replenish_uom
        boolean active
    }

    %% Auth & Identity
    work_tasks {
        int id PK
        int warehouse_id FK
        varchar kind "PICK MOVE REPLENISH RECEIVE PUTAWAY COUNT YARD_MOVE"
        varchar status "OPEN ASSIGNED IN_PROGRESS DONE SHORT CANCELLED"
        int priority
        int assigned_to FK
        int pick_id FK
        int lot_id FK
        int load_id FK
        int pallet_id FK
        int cycle_count_id FK
        int from_storage_id FK
        int to_storage_id FK
        int trailer_id FK "YARD_MOVE (0032)"
        int from_yard_spot_id FK
        int from_dock_id FK
        int to_yard_spot_id FK
        int to_dock_id FK
        int order_id FK
        int wave_id FK
        int group_id
        varchar tote_scan_code
        timestamp claimed_at
        timestamp started_at
        timestamp finished_at
        timestamp due_at
        varchar zone
        bool held
        int done_by FK
        int units
        int lines
        real distance_m
        int standard_id FK
        real standard_seconds
        int actual_seconds
    }

    labor_standards {
        int id PK
        int warehouse_id "0 = all"
        varchar kind
        real base_seconds
        real per_unit_seconds
        real per_line_seconds
        real per_distance_seconds
        varchar source "ENGINEERED HISTORICAL"
        int samples
        timestamp effective_from
        timestamp ended_at
    }

    indirect_activities {
        int id PK
        int user_id FK
        int warehouse_id
        varchar activity
        timestamp started_at
        timestamp ended_at
        varchar note
    }

    work_task_events {
        int id PK
        int task_id FK
        varchar event
        int user_id FK
        timestamp at
        varchar detail
    }

    worker_task_kinds {
        int user_id PK
        varchar kind PK
        int rank
    }

    worker_zones {
        int user_id PK
        varchar region PK
    }

    users ||--o{ user_devices : "registered on"
    users ||--o{ auth_events : "generates"
    users ||--o{ timeclock : "tracked by"
    users ||--|| workers : "profile"

    %% Workers
    workers }o--o| addresses : "lives at"
    workers ||--o{ schedules : "assigned in"
    workers ||--o{ shift_workers : "works"
    workers ||--o{ maintenance_issues : "assigned_to"
    workers ||--o{ maintenance_issues : "assigned_by"
    workers ||--o{ maintenance_issues : "resolved_by"

    %% Addresses
    addresses ||--o{ warehouses : "location of"
    addresses ||--o{ companies : "location of"

    %% Warehouses
    warehouses ||--o{ warehouse_layouts : "has (superseded by layout_versions)"
    warehouses ||--o{ layout_versions : "has"
    layout_versions ||--o{ layout_objects : "contains"
    warehouses ||--o{ work_tasks : "has"
    users ||--o{ work_tasks : "assigned_to"
    work_tasks ||--o{ work_task_events : "what happened"
    pallets ||--o{ work_tasks : "RECEIVE, PUTAWAY, MOVE"
    cycle_counts ||--o| work_tasks : "COUNT"
    users ||--o{ worker_task_kinds : "may do"
    users ||--o{ worker_zones : "works in"
    labor_standards ||--o{ work_tasks : "measured against"
    users ||--o{ indirect_activities : "spends time on"
    warehouses ||--o{ layout_templates : "has"
    warehouses ||--o{ docks : "has"
    warehouses ||--o{ storage_space : "has"
    warehouses ||--o{ loads : "handles"
    warehouses ||--o{ pallets : "stores"
    warehouses ||--o{ schedules : "hosts"
    warehouses ||--o{ shifts : "defines"
    warehouses ||--o{ lots : "holds"
    warehouses ||--o{ exceptions : "raises"
    warehouses ||--o{ maintenance_issues : "has"
    warehouses ||--o{ items : "preferred for"

    %% Shifts & Scheduling
    shifts ||--o{ shift_workers : "staffed by"
    schedules ||--o{ schedule_pallets : "assigns"

    %% Loads & Pallets
    loads ||--o{ pallets : "contains"
    warehouses ||--o{ transfers : "sends"
    warehouses ||--o{ transfers : "receives"
    transfers ||--o{ transfer_lines : "lists"
    storage_space ||--o| pick_faces : "is a pick face"
    pallets ||--o{ pallets : "contains (parent_id)"
    lots ||--o{ serials : "holds"
    serials ||--o{ serial_events : "history"
    kit_boms ||--o{ kit_bom_lines : "lists"
    kit_boms ||--o{ kit_work_orders : "used by"
    storage_space ||--o{ kit_work_orders : "assembles"
    transfers ||--o| loads : "ships and receives on"
    loads ||--o{ load_pallets : "linked via"
    loads ||--o{ schedule_pallets : "referenced in"
    loads ||--o{ container_loads : "transported via"
    pallets ||--o{ load_pallets : "linked via"
    pallets ||--o{ schedule_pallets : "assigned in"
    pallets ||--o{ lots : "holds"

    %% Storage & Inventory
    storage_space ||--o{ lots : "stores"
    storage_space ||--o{ schedule_pallets : "targeted by"
    docks ||--o{ schedule_pallets : "used in"

    %% Exceptions
    exceptions ||--o{ exception_resolve_actions : "resolved by"

    %% Shipping & Carriers
    container_details ||--o{ container_loads : "carries"
    companies ||--o{ container_details : "operates"

    %% Dock appointments and carrier accounts (design.md §19.1)
    docks ||--o{ dock_hours : "open"
    docks ||--o{ dock_appointments : "booked for"
    dock_appointments ||--o{ appointment_loads : "brings"
    loads ||--o| appointment_loads : "booked in"
    companies ||--o{ dock_appointments : "carries"
    companies ||--o{ users : "carrier users (users.company_id)"
    users ||--o{ user_invitations : "invited by link"

    %% Receiving with discrepancies (design.md §19.2)
    companies ||--o{ loads : "vendor (loads.vendor_company_id)"
    loads ||--o{ receipt_lines : "counted"
    lots ||--o| receipt_lines : "as received"
    loads ||--o{ receipt_extras : "not on the ASN"
    pallets ||--o| receipt_photos : "photographed"
    loads ||--o| receipt_reports : "reported"
    companies ||--o{ receipt_reports : "vendor"

    %% Yard management (design.md §19.3)
    warehouses ||--o{ yard_spots : "has"
    yard_spots ||--o| yard_trailers : "holds"
    docks ||--o| yard_trailers : "at the door"
    companies ||--o{ yard_trailers : "carrier"
    container_details ||--o{ yard_trailers : "brought or hooked"
    yard_trailers ||--o{ yard_trailer_loads : "carries"
    loads ||--o{ yard_trailer_loads : "on"
    yard_trailers ||--o{ work_tasks : "YARD_MOVE"

    %% Slotting and space (design.md §20)
    warehouses ||--o{ item_velocity : "ranks"
    rmas ||--o{ rma_lines : "authorizes"
    rma_lines ||--o{ rma_receipts : "received as"
    rma_receipts ||--o{ return_dispositions : "decided"
    lots ||--o{ rma_receipts : "returned lot"
    return_arrivals |o--o| rmas : "made at the dock"
    vendor_returns ||--o{ vendor_return_lines : "sends"
    vendor_returns |o--o| loads : "ships on"
    lots ||--o{ vendor_return_lines : "goes back"
    recalls ||--o{ recall_scopes : "covers"
    recalls ||--o{ recall_customers : "reached"
    recalls ||--o{ rmas : "recovers through"
    warehouses ||--o{ space_snapshots : "measured"
    warehouses ||--o{ slotting_runs : "slotted"
    slotting_runs ||--o{ slotting_moves : "proposes"
    storage_space ||--o{ slotting_moves : "from, to, via"
    pick_faces ||--o{ slotting_moves : "follows"
    slotting_moves ||--o{ work_tasks : "SLOTTING_MOVE"

    %% Analytics and reporting (design.md §22)
    warehouses ||--o{ kpi_targets : "targets"
    users ||--o{ report_views : "owns"
    report_views ||--o{ report_schedules : "sent by"
    users ||--o{ report_schedules : "owns"
    report_schedules ||--o{ report_runs : "ran"
    report_runs ||--o{ report_downloads : "kept"
```
