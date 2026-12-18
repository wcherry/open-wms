mod inventory_rules;
pub(crate) mod loading_rules;
pub(crate) mod operations_rules;

use crate::common::AppState;
use log::info;

pub struct RulesEngine {
    pub app_state: AppState,
}

impl RulesEngine {
    pub async fn run_perodic_rules(&self) {
        info!("Running Perodic Rules");

        let res = tokio::try_join!(
            inventory_rules::inventory_rules(&self.app_state),
            loading_rules::loading_rules(&self.app_state),
            operations_rules::operations_rules(&self.app_state),
        );

        if res.is_err() {
            info!("processing failed; error = {:?}", res.err());
        }
    }
}
