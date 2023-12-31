use utoipa::OpenApi;

use crate::auth;
use crate::auth::dto::*;
use crate::exceptions;
use crate::loads;
use crate::inventory;
use crate::model::*;
use crate::warehouses;

#[derive(OpenApi)]
#[openapi(
    paths(
    // Auth
        // auth::register_user_handler, 
        auth::login_user_handler,
        auth::logout_handler,
    // Warehouse
        // exceptions::create_exception,
        // exceptions::update_exception,
        exceptions::get_all_exceptions,
        warehouses::get_all_warehouses,
        loads::get_all_loads,
        loads::scan_pallet_for_load,
        inventory::get_inventory,
        inventory::get_inventory_for_item,
        loads::create_load,
        exceptions::get_resolve_actions,
        inventory::create_item,
    ),
    components(
        schemas(
            RegisterUserDto,
            LoginRequestDto,
            LoginResponseDto,
            // UserDto,
            // ExceptionDto,
            User,
            Exception,
            Warehouse,
            Load,
        ),
    ),
    security(
        ("api_key" = ["cookie token"]),
    ),
    tags(
        (name = "rust_actix_web_mysql::api", description = "rust_actix_web_mysql API"),
    ),
    external_docs(url = "http://more.about.our.apis", description = "More about our APIs")
)]
pub struct ApiDoc;
