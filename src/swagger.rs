use utoipa::OpenApi;

use crate::auth;
use crate::exceptions;
use crate::warehouses;
use crate::loads;
use crate::auth::dto::*;
use crate::model::*;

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
    ),
    components(
        schemas(
            RegisterUserDto, 
            LoginRequestDto, 
            LoginResponseDto,
            // UserDto,
            // ExceptionDto,
            AuthUser,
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
