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
use crate::orders;
use crate::tasks;
use crate::packing;
use crate::receiving;
use crate::schedules;
use crate::settings;
use crate::storage;
use crate::warehouses;
use crate::workers;
use crate::gate;
use crate::integrations;
use crate::sso;

#[derive(OpenApi)]
#[openapi(
    paths(
        crate::health_check,

        auth::get_all_users,
        auth::login_user_handler,
        auth::logout_handler,
        auth::pin_login_handler,
        auth::register_user_handler,
        auth::get_me,
        auth::get_roles,
        auth::put_user_role,
        auth::get_api_keys,
        auth::post_api_key,
        auth::delete_api_key,
        sso::get_sso_config,
        sso::get_sso_login,
        sso::get_sso_callback,
        integrations::get_events,
        integrations::get_webhooks,
        integrations::post_webhook,
        integrations::delete_webhook,
        integrations::get_deliveries,
        integrations::post_test_webhook,
        integrations::post_asn,
        integrations::get_carriers,
        integrations::put_load_carrier,
        gate::get_visits,
        gate::post_check_in,
        gate::put_check_out,
        mobile::work::get_next_task,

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

        inventory::get_inventory_transactions,
        inventory::get_item_uoms,
        inventory::put_item_uoms,
        inventory::get_gtin,
        inventory::get_sku_ledger,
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
        orders::get_orders,
        orders::get_order,
        orders::post_order,
        orders::post_import_orders,
        orders::put_order,
        orders::put_order_status,
        orders::post_plan_loads,
        orders::post_load_orders,
        orders::delete_load_order,
        tasks::get_pick_tasks,
        tasks::get_pickers,
        tasks::get_pick_task,
        tasks::put_start_task,
        tasks::put_confirm_task,
        tasks::put_short_task,
        tasks::put_assign_task,
        tasks::put_task_priority,
        packing::get_carton_types,
        packing::post_carton_type,
        packing::put_carton_type,
        packing::delete_carton_type_handler,
        packing::get_find_packable,
        packing::get_packing,
        packing::get_cartons,
        packing::post_carton,
        packing::get_carton_label,
        packing::put_carton_item,
        packing::delete_carton_item,
        packing::put_close_carton,
        packing::get_carton,
        packing::delete_carton,
        crate::shipping::get_shipment_notice,
        crate::integrations::get_outbox,
        crate::integrations::put_retry_outbox,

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
            crate::inventory::ledger::InventoryTransaction,
            crate::tasks::PickTask,
            crate::packing::CartonType,
            crate::shipping::ShipmentNotice,
            crate::integrations::OutboxEntry,
            crate::shipping::ShippedOrder,
            crate::shipping::ShippedLine,
            crate::shipping::ShippedLot,
            crate::shipping::ShippedCarton,
            crate::shipping::ShippedCartonItem,
            crate::packing::CartonTypeDto,
            crate::packing::Carton,
            crate::packing::service::CartonContent,
            crate::packing::CartonLabel,
            crate::packing::OpenCartonDto,
            crate::packing::PackItemDto,
            crate::packing::CloseCartonDto,
            crate::packing::PackingView,
            crate::packing::PackableOrder,
            crate::packing::service::PackLine,
            crate::packing::service::SuggestedCarton,
            crate::packing::service::SuggestedItem,
            crate::tasks::service::Picker,
            crate::tasks::ConfirmTaskDto,
            crate::tasks::ShortTaskDto,
            crate::tasks::ShortPickResult,
            crate::tasks::ConfirmedTask,
            crate::tasks::AssignTaskDto,
            crate::tasks::TaskPriorityDto,
            crate::orders::Order,
            crate::orders::OrderLine,
            crate::orders::OrderLoad,
            crate::orders::OrderDetail,
            crate::orders::OrderDto,
            crate::orders::OrderLineDto,
            crate::orders::OrderActionDto,
            crate::orders::PlanOrdersDto,
            crate::orders::PlanLineDto,
            crate::orders::PlanLoadsDto,
            crate::orders::PlannedLoad,
            crate::orders::ImportResult,
            crate::orders::ImportedOrder,
            crate::inventory::uom::ItemUom,
            crate::inventory::uom::ItemUomDto,
            crate::inventory::uom::GtinMatch,
            crate::inventory::ledger::SkuLedger,
            crate::inventory::ledger::LedgerBalance,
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
            crate::auth::rbac::Permission,
            crate::auth::rbac::RoleInfo,
            MeDto,
            RoleChangeDto,
            crate::auth::api_keys::ApiKey,
            crate::auth::api_keys::ApiKeyDto,
            crate::auth::api_keys::CreatedApiKey,
            sso::SsoConfig,
            integrations::Webhook,
            integrations::WebhookDto,
            integrations::CreatedWebhook,
            integrations::Delivery,
            integrations::AsnDto,
            integrations::AsnPalletDto,
            integrations::AsnLineDto,
            integrations::Carrier,
            integrations::LoadCarrierDto,
            gate::GateVisit,
            gate::CheckInDto,
            gate::CheckInResponse,
            mobile::work::WorkTask,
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
