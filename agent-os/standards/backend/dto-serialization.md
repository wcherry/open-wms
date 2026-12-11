# DTO Serialization

Any struct that appears at an API boundary (request or response) must:

```rust
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct MyDto {
    pub warehouse_id: i64,    // serialized as "warehouseId"
    pub item_name: String,    // serialized as "itemName"
}
```

- `#[serde(rename_all = "camelCase")]` is required on all API-facing structs
- Standard derives: `Debug, Clone, Serialize, Deserialize, ToSchema`
- Domain structs (`domain.rs`) also need this if returned directly from a handler
