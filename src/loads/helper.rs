use super::{Lot, LotDto};

pub fn filter_lots_by_pallet_id(pallet_id: u64, lots: &Vec<Lot>) -> Vec<LotDto> {
    lots.into_iter().filter(|lot| lot.pallet_id == pallet_id).map(|lot| LotDto::from(lot)).collect()
}