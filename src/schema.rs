table! {
  warehouses (id) {
    id -> Nullable<Integer>,
    name -> VarChar,
    active -> Nullable<Bool>,
    created_at -> Nullable<Datetime>,
    updated_at -> Nullable<Datetime>,
    created_by -> Nullable<Integer>,
    updated_by -> Nullable<Integer>,
  }
}

table! {
  exceptions (id) {
    id -> Nullable<Integer>,
    status -> VarChar,
    message -> VarChar,
    warehouse_id -> Integer,
    active -> Nullable<Bool>,
    created_at -> Nullable<Datetime>,
    updated_at -> Nullable<Datetime>,
    created_by -> Nullable<Integer>,
    updated_by -> Nullable<Integer>,
  }
}



table! {
  auth_users (id) {
    id -> Integer,
    name -> Text,
    email_address -> Text,
    password -> Text,
    active -> Bool,
    created_at -> Datetime,
    updated_at -> Datetime,
    created_by -> Integer,
    updated_by -> Integer,
  }
}
