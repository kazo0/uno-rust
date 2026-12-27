use crate::NumberPage;
use std::cell::RefCell;

thread_local! {
    /// Every write of `BindBack`, as the name of the target and its number.
    pub static NUMBERS: RefCell<Vec<(&'static str, f64)>> = const { RefCell::new(Vec::new()) };
}

#[derive(Default)]
pub struct NumberPageCode {
    pub count: f64,
    pub amount: f64,
}

impl NumberPage {
    pub fn show(&self, value: f64) -> f64 {
        value
    }

    pub fn save_amount(&self, value: f64) {
        NUMBERS.with_borrow_mut(|numbers| numbers.push(("Recorded", value)));
    }

    pub fn save_late(&self, value: f64) {
        NUMBERS.with_borrow_mut(|numbers| numbers.push(("Late", value)));
    }
}
