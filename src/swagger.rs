use utoipa::OpenApi;

use crate::auth::domain::User;
use crate::auth::dto::*;
use crate::dto::*;
use crate::auth;
use crate::companies;
use crate::exceptions;
use crate::inventory;
use crate::loads;
use crate::maintenance;
use crate::mobile;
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

        inventory::get_all_inventory,
        inventory::get_all_inventory_for_item,
        inventory::post_item,
        inventory::patch_items,

        loads::get_all_loads,
        loads::create_load,
        loads::scan_pallet_for_load,
        loads::put_load_receive_pallet,
        loads::get_all_pallets_for_load,

        maintenance::get_all_maintenance_issues,
        maintenance::post_create_maintenance_issue,
        maintenance::put_assign_maintenance_issue,
        maintenance::put_resolve_maintenance_issue,

        mobile::get_mobile_worker,
        mobile::get_mobile_worker_shifts,
        mobile::get_worker_timecard,
        mobile::put_worker_timecard,

        settings::get_all_settings,
        settings::get_all_settings_group_by_warehouse,
        settings::post_reload_settings,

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
