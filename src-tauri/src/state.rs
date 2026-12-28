use crate::rdp::ActiveSession;
use crate::store::Store;
use std::collections::HashMap;
use std::sync::Mutex;

pub struct AppState {
    pub store: Mutex<Store>,
    pub sessions: Mutex<HashMap<String, ActiveSession>>,
}

impl AppState {
    pub fn new(store: Store) -> Self {
        Self {
            store: Mutex::new(store),
            sessions: Mutex::new(HashMap::new()),
        }
    }
}
