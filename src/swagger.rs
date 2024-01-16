use utoipa::OpenApi;

use crate::auth::domain::User;
use crate::auth::dto::*;
use crate::dto::*;
use crate::auth;
use crate::exceptions;
use crate::inventory;
use crate::loads;
use crate::settings;
use crate::warehouses::*;

use crate::exceptions::*;

#[derive(OpenApi)]
#[openapi(
    paths(
        auth::get_all_users,
        auth::login_user_handler,
        auth::logout_handler,
        auth::pin_login_handler,
        auth::register_user_handler,

        exceptions::get_all_exceptions,
        exceptions::get_resolve_actions,
        exceptions::put_exception_resolve,
        
        inventory::get_inventory,
        inventory::get_inventory_for_item,
        inventory::post_item,

        loads::scan_pallet_for_load,
        loads::get_all_loads,
        loads::create_load,
        settings::get_all_settings,
        settings::get_all_settings_group_by_warehouse,
        
        get_all_schedules,
        create_worker,
        get_all_workers_for_warehouse,
        get_all_warehouses,
        get_all_warehouses_summary,
        get_all_storages,
        get_storage,
        post_storage,
        put_storage,
        create_warehouse,
        patch_worker,        
    ),
    components(
        schemas(
            CreateResponseDto, 
            RegisterUserDto,
            LoginRequestDto,
            LoginResponseDto,
            // UserDto,
            // ExceptionDto,
            User,
            ExceptionDto,
            // WarehouseDto,
            loads::LoadDto,
            ScheduleDto,
            CreateWarehouseDto,
            loads::CreateLoadDto,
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
