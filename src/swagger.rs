use utoipa::OpenApi;

use crate::auth::dto::*;
use crate::model::*;
use crate::dto::*;
use crate::auth;
use crate::exceptions;
use crate::inventory;
use crate::loads;
use crate::settings;
use crate::warehouses;


#[derive(OpenApi)]
#[openapi(
    paths(
        auth::login_user_handler,
        auth::logout_handler,
        auth::get_all_users, 

        exceptions::get_all_exceptions,
        exceptions::get_resolve_actions,

        inventory::create_item,
        inventory::get_inventory,
        inventory::get_inventory_for_item,

        loads::create_load,
        loads::get_all_loads,
        loads::scan_pallet_for_load,

        settings::get_all_settings,
        settings::get_all_settings_group_by_warehouse,

        warehouses::create_worker,
        warehouses::get_all_schedules,
        warehouses::get_all_warehouses,
        warehouses::get_all_workers_for_warehouse,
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
            Exception,
            Warehouse,
            Load,
            Schedule,
            Worker,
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
