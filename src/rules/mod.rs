mod inventory_rules;
use crate::{common::AppState, inventory};
use log::info;

pub struct RulesEngine {
    pub app_state: AppState
}

impl RulesEngine {
    pub async fn run_perodic_rules(&self){
        info!("Running Perodic Rules");
        
        let result = inventory_rules::inventory_rules(&self.app_state).await;
        if result.is_err() {
            info!("Error: {:?}", result.err());
        }
    }
}