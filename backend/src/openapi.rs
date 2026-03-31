use utoipa::OpenApi;

#[derive(OpenApi)]
#[openapi(
    info(
        title = "Upgrade API",
        version = "0.1.0",
        description = "Production-grade full-stack application API"
    ),
    paths(
        crate::routes::health::health_check,
        crate::routes::auth::register,
        crate::routes::auth::login,
        crate::routes::auth::me,
        crate::routes::auth::verify_email,
        crate::routes::items::list_items,
        crate::routes::items::get_item,
        crate::routes::items::create_item,
        crate::routes::items::update_item,
        crate::routes::items::delete_item,
        crate::routes::uploads::upload_file,
        crate::routes::uploads::list_uploads,
        crate::routes::uploads::delete_upload,
        crate::routes::admin::list_users,
        crate::routes::admin::update_user_role,
    ),
    components(schemas(
        crate::routes::auth::RegisterRequest,
        crate::routes::auth::LoginRequest,
        crate::routes::auth::AuthResponse,
        crate::routes::auth::UserDto,
        crate::routes::items::ItemDto,
        crate::routes::items::CreateItem,
        crate::routes::items::UpdateItem,
        crate::routes::uploads::UploadDto,
        crate::routes::admin::AdminUserDto,
        crate::routes::health::HealthResponse,
    ))
)]
pub struct ApiDoc;
