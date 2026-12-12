use utoipa::OpenApi;

use crate::auth::domain::User;
use crate::auth::dto::*;
use crate::dto::*;
use crate::auth;
use crate::companies;
use crate::cycle_counts;
use crate::dashboard;
use crate::history;
use crate::notifications;
use crate::reports;
use crate::docks;
use crate::exceptions;
use crate::inventory;
use crate::loads;
use crate::maintenance;
use crate::mobile;
use crate::picking;
use crate::receiving;
use crate::schedules;
use crate::settings;
use crate::storage;
use crate::warehouses;
use crate::workers;

#[derive(OpenApi)]
#[openapi(
    paths(
        crate::health_check,

        auth::get_all_users,
        auth::login_user_handler,
        auth::logout_handler,
        auth::pin_login_handler,
        auth::register_user_handler,

        companies::get_all_companies,

        exceptions::get_all_exceptions,
        exceptions::get_resolve_actions,
        exceptions::put_exception_resolve,
        exceptions::get_exception_codes,

        notifications::get_notifications,
        notifications::put_notification_read,
        notifications::put_notifications_read_all,
        notifications::get_subscriptions,
        notifications::post_subscription,
        notifications::delete_subscription,
        notifications::post_test_subscription,

        cycle_counts::get_cycle_counts,
        cycle_counts::get_cycle_count,
        cycle_counts::post_cycle_counts,
        cycle_counts::put_cycle_count,
        cycle_counts::delete_cycle_count,

        dashboard::get_dashboard,

        reports::get_inventory_valuation,
        reports::get_timesheet_export,
        reports::get_load_manifest,

        history::get_history,

        inventory::get_all_inventory,
        inventory::get_all_inventory_for_item,
        inventory::post_item,
        inventory::patch_items,

        loads::get_all_loads,
        loads::get_load,
        loads::create_load,
        loads::put_load_status,
        loads::scan_pallet_for_load,
        loads::put_load_receive_pallet,
        loads::get_all_pallets_for_load,

        picking::get_load_lines,
        picking::get_load_picks,
        picking::post_allocate_picks,
        picking::put_confirm_pick,
        picking::delete_pick,

        receiving::get_pallet_by_scan_code,
        receiving::get_putaway_suggestion,
        receiving::put_pallet_away,

        docks::get_docks,
        docks::post_dock,
        docks::put_dock,
        docks::delete_dock,
        docks::get_layout,
        docks::put_layout,

        schedules::get_load_schedule,
        schedules::post_build_load_schedule,
        schedules::put_assignment,
        schedules::post_copy_week,

        maintenance::get_all_maintenance_issues,
        maintenance::post_create_maintenance_issue,
        maintenance::put_assign_maintenance_issue,
        maintenance::put_resolve_maintenance_issue,
        maintenance::put_maintenance_photo,
        maintenance::get_maintenance_photo,

        mobile::get_mobile_worker,
        mobile::get_mobile_worker_shifts,
        mobile::get_worker_timecard,
        mobile::put_worker_timecard,

        settings::get_all_settings,
        settings::get_all_settings_group_by_warehouse,
        settings::post_reload_settings,
        settings::put_setting,
        settings::delete_setting,

        storage::get_all_storages,
        storage::get_storage,
        storage::post_storage,
        storage::put_storage,

        warehouses::get_warehouse,
        warehouses::get_all_warehouses,
        warehouses::get_all_warehouses_summary,
        warehouses::create_warehouse,
        warehouses::get_all_workers_for_warehouse,
        warehouses::create_worker,
        warehouses::patch_worker,
        warehouses::get_all_schedules,

        workers::get_all_timeclocks,
    ),
    components(
        schemas(
            CreateResponseDto, 
            RegisterUserDto,
            LoginRequestDto,
            LoginResponseDto,
            AddressDto,
            // UserDto,
            // ExceptionDto,
            User,
            exceptions::ExceptionDto,
            // WarehouseDto,
            loads::LoadDto,
            warehouses::ScheduleDto,
            warehouses::CreateWarehouseDto,
            loads::CreateLoadDto,
            companies::CompanyDto,
        ),
    ),
    security(
        ("api_key" = ["cookie token"]),
    ),
    tags(
        (name = "open-WMS::api", description = "The open-WMS API"),
    ),
    external_docs(url = "http://help.open-wms.com/apis", description = "More about our APIs")
)]
pub struct ApiDoc;
