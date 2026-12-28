use crate::crypto;
use crate::importer::{build_preview, ImportPreview, ParsedImport, RowStatus};
use crate::models::{
    clean_name, clean_remark, clean_username, normalize_ipv4, now_ms, validate_password, MachineInput,
    MachineUpdate, MachineView, StoredMachine, MAX_MACHINES,
};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImportMode {
    Skip,
    Overwrite,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    pub total: usize,
    pub added: usize,
    pub updated: usize,
    pub skipped_existing: usize,
    pub skipped_invalid: usize,
    pub skipped_duplicate: usize,
    pub affected_ids: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
struct StoreFile {
    version: u32,
    machines: Vec<StoredMachine>,
}

pub struct Store {
    path: PathBuf,
    machines: Vec<StoredMachine>,
}

impl Store {
    pub fn load(path: PathBuf) -> Result<Self, String> {
        if !path.exists() {
            return Ok(Self {
                path,
                machines: Vec::new(),
            });
        }
        let data = fs::read_to_string(&path).map_err(|e| format!("读取数据文件失败：{e}"))?;
        match serde_json::from_str::<StoreFile>(&data) {
            Ok(file) => Ok(Self {
                path,
                machines: file.machines,
            }),
            Err(_) => {
                // Never silently destroy unreadable data: keep a timestamped copy and start clean.
                let backup = path.with_file_name(format!("machines.corrupt-{}.json", now_ms()));
                let _ = fs::rename(&path, &backup);
                Ok(Self {
                    path,
                    machines: Vec::new(),
                })
            }
        }
    }

    pub fn save(&self) -> Result<(), String> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("创建数据目录失败：{e}"))?;
        }
        let file = StoreFile {
            version: 1,
            machines: self.machines.clone(),
        };
        let json = serde_json::to_vec_pretty(&file).map_err(|e| format!("序列化数据失败：{e}"))?;
        let tmp = self.path.with_extension("json.tmp");
        fs::write(&tmp, &json).map_err(|e| format!("写入数据文件失败：{e}"))?;
        if let Err(first) = fs::rename(&tmp, &self.path) {
            // Windows may refuse to replace an existing file in some environments.
            if fs::remove_file(&self.path).is_ok() {
                fs::rename(&tmp, &self.path).map_err(|e| format!("保存数据文件失败：{e}"))?;
            } else {
                let _ = fs::remove_file(&tmp);
                return Err(format!("保存数据文件失败：{first}"));
            }
        }
        Ok(())
    }

    pub fn views(&self) -> Vec<MachineView> {
        self.machines.iter().map(MachineView::from).collect()
    }

    pub fn credentials(&self, id: &str) -> Result<(String, String, String), String> {
        let machine = self
            .machines
            .iter()
            .find(|m| m.id == id)
            .ok_or_else(|| "机器不存在或已被删除".to_string())?;
        let password = crypto::unprotect_b64(&machine.password_enc)?;
        Ok((machine.ip.clone(), machine.username.clone(), password))
    }

    pub fn add(&mut self, input: MachineInput) -> Result<MachineView, String> {
        if self.machines.len() >= MAX_MACHINES {
            return Err(format!("机器数量已达到上限（{MAX_MACHINES} 台）"));
        }
        let ip = normalize_ipv4(&input.ip)?;
        let username = clean_username(&input.username)?;
        validate_password(&input.password)?;
        let name = clean_name(input.name.as_deref())?;
        let remark = clean_remark(input.remark.as_deref())?;
        if self.machines.iter().any(|m| m.ip == ip) {
            return Err(format!("IP {ip} 已存在，请直接编辑已有机器"));
        }
        let password_enc = crypto::protect_b64(&input.password)?;
        let now = now_ms();
        let stored = StoredMachine {
            id: uuid::Uuid::new_v4().to_string(),
            name,
            ip,
            username,
            password_enc,
            remark,
            created_at: now,
            updated_at: now,
        };
        let view = MachineView::from(&stored);
        self.machines.push(stored);
        if let Err(e) = self.save() {
            self.machines.pop();
            return Err(e);
        }
        Ok(view)
    }

    pub fn update(&mut self, id: &str, input: MachineUpdate) -> Result<MachineView, String> {
        let idx = self
            .machines
            .iter()
            .position(|m| m.id == id)
            .ok_or_else(|| "机器不存在或已被删除".to_string())?;
        let ip = normalize_ipv4(&input.ip)?;
        let username = clean_username(&input.username)?;
        let name = clean_name(input.name.as_deref())?;
        let remark = clean_remark(input.remark.as_deref())?;
        if self.machines.iter().any(|m| m.id != id && m.ip == ip) {
            return Err(format!("IP {ip} 已被其他机器使用"));
        }
        let new_password_enc = match input.password.as_deref() {
            Some(p) if !p.is_empty() => {
                validate_password(p)?;
                Some(crypto::protect_b64(p)?)
            }
            _ => None,
        };
        let old = self.machines[idx].clone();
        let updated = StoredMachine {
            id: old.id.clone(),
            name,
            ip,
            username,
            password_enc: new_password_enc.unwrap_or_else(|| old.password_enc.clone()),
            remark,
            created_at: old.created_at,
            updated_at: now_ms(),
        };
        self.machines[idx] = updated.clone();
        if let Err(e) = self.save() {
            self.machines[idx] = old;
            return Err(e);
        }
        Ok(MachineView::from(&updated))
    }

    pub fn delete(&mut self, id: &str) -> Result<(), String> {
        let idx = self
            .machines
            .iter()
            .position(|m| m.id == id)
            .ok_or_else(|| "机器不存在或已被删除".to_string())?;
        let removed = self.machines.remove(idx);
        if let Err(e) = self.save() {
            self.machines.insert(idx, removed);
            return Err(e);
        }
        Ok(())
    }

    pub fn preview_import(&self, parsed: &ParsedImport) -> ImportPreview {
        let existing: HashSet<String> = self.machines.iter().map(|m| m.ip.clone()).collect();
        build_preview(parsed, &existing)
    }

    pub fn commit_import(&mut self, parsed: &ParsedImport, mode: ImportMode) -> Result<ImportResult, String> {
        let mut next = self.machines.clone();
        let mut result = ImportResult {
            total: parsed.rows.len(),
            ..Default::default()
        };

        for row in &parsed.rows {
            match row.status {
                RowStatus::Invalid => result.skipped_invalid += 1,
                RowStatus::DuplicateInFile => result.skipped_duplicate += 1,
                RowStatus::Ok | RowStatus::DuplicateExisting => {
                    let existing_idx = next.iter().position(|m| m.ip == row.ip);
                    if existing_idx.is_some() && matches!(mode, ImportMode::Skip) {
                        result.skipped_existing += 1;
                        continue;
                    }
                    let enc = crypto::protect_b64(&row.password)?;
                    let now = now_ms();
                    if let Some(idx) = existing_idx {
                        let existing = &mut next[idx];
                        existing.username = row.username.clone();
                        existing.password_enc = enc;
                        if !row.name.is_empty() {
                            existing.name = row.name.clone();
                        }
                        if !row.remark.is_empty() {
                            existing.remark = row.remark.clone();
                        }
                        existing.updated_at = now;
                        result.updated += 1;
                        result.affected_ids.push(existing.id.clone());
                    } else {
                        if next.len() >= MAX_MACHINES {
                            return Err(format!("机器数量已达到上限（{MAX_MACHINES} 台）"));
                        }
                        let id = uuid::Uuid::new_v4().to_string();
                        next.push(StoredMachine {
                            id: id.clone(),
                            name: row.name.clone(),
                            ip: row.ip.clone(),
                            username: row.username.clone(),
                            password_enc: enc,
                            remark: row.remark.clone(),
                            created_at: now,
                            updated_at: now,
                        });
                        result.added += 1;
                        result.affected_ids.push(id);
                    }
                }
            }
        }

        let old = std::mem::replace(&mut self.machines, next);
        if let Err(e) = self.save() {
            self.machines = old;
            return Err(e);
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::importer::parse_import;

    fn temp_store() -> Store {
        let dir = std::env::temp_dir().join(format!("rd-pool-test-{}", uuid::Uuid::new_v4()));
        Store::load(dir.join("machines.json")).unwrap()
    }

    fn sample_input(ip: &str, password: &str) -> MachineInput {
        MachineInput {
            name: Some("跳板 A".into()),
            ip: ip.into(),
            username: "Administrator".into(),
            password: password.into(),
            remark: Some("示例".into()),
        }
    }

    #[test]
    fn add_update_delete_and_encrypt_at_rest() {
        let mut store = temp_store();
        let view = store.add(sample_input("192.0.2.10", "Plain-Secret-01")).unwrap();
        assert!(view.has_password);
        assert_eq!(view.ip, "192.0.2.10");

        let raw = fs::read_to_string(&store.path).unwrap();
        assert!(!raw.contains("Plain-Secret-01"));
        assert!(raw.contains("passwordEnc"));

        let err = store.add(sample_input("192.0.2.10", "x")).unwrap_err();
        assert!(err.contains("已存在"));

        // Updating without a password keeps the existing secret.
        let updated = store
            .update(
                &view.id,
                MachineUpdate {
                    name: Some("跳板 B".into()),
                    ip: "192.0.2.11".into(),
                    username: "admin".into(),
                    password: None,
                    remark: Some("新备注".into()),
                },
            )
            .unwrap();
        assert_eq!(updated.name, "跳板 B");
        assert_eq!(updated.ip, "192.0.2.11");
        let (ip, user, pass) = store.credentials(&view.id).unwrap();
        assert_eq!((ip.as_str(), user.as_str(), pass.as_str()), ("192.0.2.11", "admin", "Plain-Secret-01"));

        // Updating with a new password replaces it.
        store
            .update(
                &view.id,
                MachineUpdate {
                    name: None,
                    ip: "192.0.2.11".into(),
                    username: "admin".into(),
                    password: Some("New-Secret-02".into()),
                    remark: None,
                },
            )
            .unwrap();
        assert_eq!(store.credentials(&view.id).unwrap().2, "New-Secret-02");

        store.delete(&view.id).unwrap();
        assert!(store.views().is_empty());
        assert!(store.delete(&view.id).is_err());

        let _ = fs::remove_dir_all(store.path.parent().unwrap());
    }

    #[test]
    fn import_skip_and_overwrite_modes() {
        let mut store = temp_store();
        store.add(sample_input("192.0.2.10", "Old-Pass")).unwrap();

        let parsed = parse_import(
            "ip,username,password,name\n\
             192.0.2.10,newuser,New-Pass,新名称\n\
             192.0.2.11,user2,Pass-2,跳板二\n",
        )
        .unwrap();
        let preview = store.preview_import(&parsed);
        assert_eq!(preview.new_count, 1);
        assert_eq!(preview.existing_count, 1);
        assert_eq!(preview.valid, 2);

        let skipped = store.commit_import(&parsed, ImportMode::Skip).unwrap();
        assert_eq!(skipped.added, 1);
        assert_eq!(skipped.updated, 0);
        assert_eq!(skipped.skipped_existing, 1);
        let first = store.views().into_iter().find(|m| m.ip == "192.0.2.10").unwrap();
        assert_eq!(first.username, "Administrator");
        assert_eq!(store.credentials(&first.id).unwrap().2, "Old-Pass");

        let overwritten = store.commit_import(&parsed, ImportMode::Overwrite).unwrap();
        // Both rows now exist (the second one was added by the skip import), so both are refreshed.
        assert_eq!(overwritten.updated, 2);
        assert_eq!(overwritten.added, 0);
        assert_eq!(overwritten.skipped_existing, 0);
        let first = store.views().into_iter().find(|m| m.ip == "192.0.2.10").unwrap();
        assert_eq!(first.username, "newuser");
        assert_eq!(first.name, "新名称");
        assert_eq!(store.credentials(&first.id).unwrap().2, "New-Pass");
        assert_eq!(store.views().len(), 2);

        let _ = fs::remove_dir_all(store.path.parent().unwrap());
    }

    #[test]
    fn corrupt_store_is_backed_up_and_reset() {
        let dir = std::env::temp_dir().join(format!("rd-pool-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("machines.json");
        fs::write(&path, "{ not valid json").unwrap();
        let store = Store::load(path.clone()).unwrap();
        assert!(store.views().is_empty());
        assert!(!path.exists());
        let backups: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().starts_with("machines.corrupt-"))
            .collect();
        assert_eq!(backups.len(), 1);
        let _ = fs::remove_dir_all(&dir);
    }
}
