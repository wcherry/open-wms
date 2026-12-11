use utoipa::OpenApi;

use crate::auth::domain::User;
use crate::auth::dto::*;
use crate::dto::*;
use crate::auth;
use crate::companies;
use crate::exceptions;
use crate::inventory;
use crate::loads;
use crate::settings;
use crate::warehouses;

#[derive(OpenApi)]
#[openapi(
    paths(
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

        loads::scan_pallet_for_load,
        loads::get_all_loads,
        loads::create_load,
        
        settings::get_all_settings,
        settings::get_all_settings_group_by_warehouse,
        
        warehouses::get_all_schedules,
        warehouses::create_worker,
        warehouses::get_all_workers_for_warehouse,
        warehouses::get_all_warehouses,
        warehouses::get_all_warehouses_summary,
        warehouses::get_all_storages,
        warehouses::get_storage,
        warehouses::post_storage,
        warehouses::put_storage,
        warehouses::create_warehouse,
        warehouses::patch_worker,        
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
