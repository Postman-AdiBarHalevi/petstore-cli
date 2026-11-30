use crate::config::ClientConfig;
use std::sync::RwLock;
use std::time::Duration;

fn read_or_recover<T>(lock: &RwLock<T>) -> std::sync::RwLockReadGuard<'_, T> {
    lock.read().unwrap_or_else(|e| e.into_inner())
}

fn write_or_recover<T>(lock: &RwLock<T>) -> std::sync::RwLockWriteGuard<'_, T> {
    lock.write().unwrap_or_else(|e| e.into_inner())
}

pub struct ConfigManager {
    pet: RwLock<ClientConfig>,
    store: RwLock<ClientConfig>,
    user: RwLock<ClientConfig>,
}

#[allow(dead_code)]
impl ConfigManager {
    pub fn new(config: ClientConfig) -> Self {
        Self {
            pet: RwLock::new(config.clone()),
            store: RwLock::new(config.clone()),
            user: RwLock::new(config),
        }
    }

    pub fn get_pet_config(&self) -> ClientConfig {
        read_or_recover(&self.pet).clone()
    }

    pub fn get_store_config(&self) -> ClientConfig {
        read_or_recover(&self.store).clone()
    }

    pub fn get_user_config(&self) -> ClientConfig {
        read_or_recover(&self.user).clone()
    }

    pub fn set_base_url(&self, base_url: impl Into<String>) {
        let val = base_url.into();
        write_or_recover(&self.pet).base_url = val.clone();
        write_or_recover(&self.store).base_url = val.clone();
        write_or_recover(&self.user).base_url = val.clone();
    }

    pub fn set_timeout(&self, timeout: Duration) {
        let val = timeout;
        write_or_recover(&self.pet).timeout = val.clone();
        write_or_recover(&self.store).timeout = val.clone();
        write_or_recover(&self.user).timeout = val.clone();
    }

    pub fn set_access_token(&self, access_token: impl Into<String>) {
        let val = Some(access_token.into());
        write_or_recover(&self.pet).access_token = val.clone();
        write_or_recover(&self.store).access_token = val.clone();
        write_or_recover(&self.user).access_token = val.clone();
    }

    pub fn set_api_key(&self, api_key: impl Into<String>) {
        let val = Some(api_key.into());
        write_or_recover(&self.pet).api_key = val.clone();
        write_or_recover(&self.store).api_key = val.clone();
        write_or_recover(&self.user).api_key = val.clone();
    }

    pub(crate) fn set_pet_base_url(&self, base_url: impl Into<String>) {
        write_or_recover(&self.pet).base_url = base_url.into();
    }

    pub(crate) fn set_pet_timeout(&self, timeout: Duration) {
        write_or_recover(&self.pet).timeout = timeout;
    }

    pub(crate) fn set_pet_access_token(&self, access_token: impl Into<String>) {
        write_or_recover(&self.pet).access_token = Some(access_token.into());
    }

    pub(crate) fn set_pet_api_key(&self, api_key: impl Into<String>) {
        write_or_recover(&self.pet).api_key = Some(api_key.into());
    }

    pub(crate) fn set_store_base_url(&self, base_url: impl Into<String>) {
        write_or_recover(&self.store).base_url = base_url.into();
    }

    pub(crate) fn set_store_timeout(&self, timeout: Duration) {
        write_or_recover(&self.store).timeout = timeout;
    }

    pub(crate) fn set_store_access_token(&self, access_token: impl Into<String>) {
        write_or_recover(&self.store).access_token = Some(access_token.into());
    }

    pub(crate) fn set_store_api_key(&self, api_key: impl Into<String>) {
        write_or_recover(&self.store).api_key = Some(api_key.into());
    }

    pub(crate) fn set_user_base_url(&self, base_url: impl Into<String>) {
        write_or_recover(&self.user).base_url = base_url.into();
    }

    pub(crate) fn set_user_timeout(&self, timeout: Duration) {
        write_or_recover(&self.user).timeout = timeout;
    }

    pub(crate) fn set_user_access_token(&self, access_token: impl Into<String>) {
        write_or_recover(&self.user).access_token = Some(access_token.into());
    }

    pub(crate) fn set_user_api_key(&self, api_key: impl Into<String>) {
        write_or_recover(&self.user).api_key = Some(api_key.into());
    }
}
