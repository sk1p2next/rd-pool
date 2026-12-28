//! Parsing and validation for imported machine lists (CSV / TSV / JSON / TXT).

use crate::models::{
    clean_name, clean_remark, clean_username, normalize_ipv4, validate_password, MAX_IMPORT_BYTES,
    MAX_MACHINES,
};
use serde::Serialize;
use serde_json::Value;
use std::collections::{HashMap, HashSet};

const IP_ALIASES: &[&str] = &[
    "ip", "ipaddress", "ipaddr", "host", "hostname", "address", "server", "ip地址", "地址", "主机",
    "主机ip", "机器ip", "服务器",
];
const USER_ALIASES: &[&str] = &[
    "username", "user", "account", "login", "用户名", "账号", "帐号", "用户", "登录名", "登陆名",
];
const PASS_ALIASES: &[&str] = &["password", "pass", "pwd", "passwd", "密码", "口令"];
const NAME_ALIASES: &[&str] = &["name", "alias", "label", "title", "名称", "别名", "备注名", "机器名"];
const REMARK_ALIASES: &[&str] = &[
    "remark", "note", "notes", "comment", "description", "desc", "备注", "说明",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RowStatus {
    Ok,
    Invalid,
    DuplicateInFile,
    DuplicateExisting,
}

#[derive(Debug, Clone)]
pub struct ParsedRow {
    pub index: usize,
    pub line: usize,
    pub name: String,
    pub ip: String,
    pub username: String,
    pub password: String,
    pub remark: String,
    pub status: RowStatus,
    pub message: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ParsedImport {
    pub format: &'static str,
    pub rows: Vec<ParsedRow>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportPreviewRow {
    pub index: usize,
    pub line: usize,
    pub name: String,
    pub ip: String,
    pub username: String,
    pub has_password: bool,
    pub remark: String,
    pub status: RowStatus,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportPreview {
    pub format: String,
    pub rows: Vec<ImportPreviewRow>,
    pub total: usize,
    /// Importable rows: new + already existing (the latter depend on the chosen mode).
    pub valid: usize,
    pub invalid: usize,
    pub new_count: usize,
    pub existing_count: usize,
    pub duplicate_in_file_count: usize,
}

#[derive(Debug, Clone)]
struct RawRow {
    line: usize,
    ip: String,
    username: String,
    password: String,
    name: String,
    remark: String,
    pre_error: Option<String>,
}

impl RawRow {
    fn empty(line: usize) -> Self {
        Self {
            line,
            ip: String::new(),
            username: String::new(),
            password: String::new(),
            name: String::new(),
            remark: String::new(),
            pre_error: None,
        }
    }
}

/// Decode UTF-8 (with optional BOM) and fall back to GB18030/GBK for files saved by Excel.
pub fn decode_text(bytes: &[u8]) -> Result<String, String> {
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    if let Ok(text) = std::str::from_utf8(bytes) {
        return Ok(text.to_string());
    }
    let (decoded, _, had_errors) = encoding_rs::GB18030.decode(bytes);
    if had_errors {
        return Err("无法识别文件编码，请将文件另存为 UTF-8 或 GBK 编码".into());
    }
    Ok(decoded.into_owned())
}

pub fn parse_import(text: &str) -> Result<ParsedImport, String> {
    if text.len() > MAX_IMPORT_BYTES {
        return Err("导入内容过大（最多 5 MB）".into());
    }
    let text = text.trim_start_matches('\u{feff}');
    if text.trim().is_empty() {
        return Err("导入内容为空".into());
    }
    let trimmed = text.trim_start();
    let (format, raw) = if trimmed.starts_with('[') || trimmed.starts_with('{') {
        ("JSON", parse_json(text)?)
    } else {
        parse_delimited(text)?
    };
    finalize(format, raw)
}

pub fn build_preview(parsed: &ParsedImport, existing_ips: &HashSet<String>) -> ImportPreview {
    let mut rows = Vec::with_capacity(parsed.rows.len());
    let mut new_count = 0usize;
    let mut existing_count = 0usize;
    let mut invalid = 0usize;
    let mut duplicate_in_file_count = 0usize;

    for row in &parsed.rows {
        let (status, message) = if row.status == RowStatus::Ok && existing_ips.contains(&row.ip) {
            (
                RowStatus::DuplicateExisting,
                Some("已存在相同 IP，导入时可选择跳过或覆盖".to_string()),
            )
        } else {
            (row.status, row.message.clone())
        };
        match status {
            RowStatus::Ok => new_count += 1,
            RowStatus::DuplicateExisting => existing_count += 1,
            RowStatus::Invalid => invalid += 1,
            RowStatus::DuplicateInFile => duplicate_in_file_count += 1,
        }
        rows.push(ImportPreviewRow {
            index: row.index,
            line: row.line,
            name: row.name.clone(),
            ip: row.ip.clone(),
            username: row.username.clone(),
            has_password: !row.password.is_empty(),
            remark: row.remark.clone(),
            status,
            message,
        });
    }

    ImportPreview {
        format: parsed.format.to_string(),
        rows,
        total: parsed.rows.len(),
        valid: new_count + existing_count,
        invalid,
        new_count,
        existing_count,
        duplicate_in_file_count,
    }
}

fn finalize(format: &'static str, raw: Vec<RawRow>) -> Result<ParsedImport, String> {
    if raw.is_empty() {
        return Err("未找到可导入的机器记录".into());
    }
    if raw.len() > MAX_MACHINES {
        return Err(format!("单次最多导入 {MAX_MACHINES} 条记录"));
    }

    let mut rows = Vec::with_capacity(raw.len());
    let mut seen: HashMap<String, usize> = HashMap::new();

    for (i, r) in raw.into_iter().enumerate() {
        let index = i + 1;
        let ip_raw = r.ip.trim().to_string();
        let username = r.username.trim().to_string();
        let name = r.name.trim().to_string();
        let remark = r.remark.trim().to_string();
        let password = r.password;

        if let Some(err) = r.pre_error {
            rows.push(ParsedRow {
                index,
                line: r.line,
                name,
                ip: ip_raw,
                username,
                password,
                remark,
                status: RowStatus::Invalid,
                message: Some(err),
            });
            continue;
        }

        let checked = (|| -> Result<String, String> {
            let ip = normalize_ipv4(&ip_raw)?;
            clean_username(&username)?;
            validate_password(&password)?;
            clean_name(Some(&name))?;
            clean_remark(Some(&remark))?;
            Ok(ip)
        })();

        match checked {
            Ok(ip) => {
                if let Some(first_line) = seen.get(&ip) {
                    rows.push(ParsedRow {
                        index,
                        line: r.line,
                        name,
                        ip,
                        username,
                        password,
                        remark,
                        status: RowStatus::DuplicateInFile,
                        message: Some(format!("与第 {first_line} 行的记录 IP 重复，已忽略")),
                    });
                } else {
                    seen.insert(ip.clone(), r.line);
                    rows.push(ParsedRow {
                        index,
                        line: r.line,
                        name,
                        ip,
                        username,
                        password,
                        remark,
                        status: RowStatus::Ok,
                        message: None,
                    });
                }
            }
            Err(err) => rows.push(ParsedRow {
                index,
                line: r.line,
                name,
                ip: ip_raw,
                username,
                password,
                remark,
                status: RowStatus::Invalid,
                message: Some(err),
            }),
        }
    }

    Ok(ParsedImport { format, rows })
}

fn norm_key(key: &str) -> String {
    key.trim()
        .trim_start_matches('\u{feff}')
        .to_lowercase()
        .chars()
        .filter(|c| !matches!(c, ' ' | '\t' | '_' | '-' | '.' | '　'))
        .collect()
}

fn find_header_col(headers: &[String], aliases: &[&str]) -> Option<usize> {
    let wanted: HashSet<String> = aliases.iter().map(|a| norm_key(a)).collect();
    headers.iter().position(|h| wanted.contains(&norm_key(h)))
}

fn parse_json(text: &str) -> Result<Vec<RawRow>, String> {
    let value: Value = serde_json::from_str(text).map_err(|e| format!("JSON 解析失败：{e}"))?;
    let items: Vec<&Value> = match &value {
        Value::Array(arr) => arr.iter().collect(),
        Value::Object(obj) => {
            let normalized: HashMap<String, &Value> = obj.iter().map(|(k, v)| (norm_key(k), v)).collect();
            let list = ["machines", "list", "items", "data", "servers", "records"]
                .iter()
                .find_map(|k| normalized.get(*k).and_then(|v| v.as_array()));
            if let Some(arr) = list {
                arr.iter().collect()
            } else if ["ip", "ipaddress", "host", "ip地址", "地址"]
                .iter()
                .any(|k| normalized.contains_key(*k))
            {
                vec![&value]
            } else {
                return Err("JSON 需为机器对象数组，或包含 machines 数组的对象".into());
            }
        }
        _ => return Err("JSON 需为机器对象数组，或包含 machines 数组的对象".into()),
    };

    let mut rows = Vec::with_capacity(items.len());
    for (i, item) in items.iter().enumerate() {
        let line = i + 1;
        let Some(obj) = item.as_object() else {
            let mut row = RawRow::empty(line);
            row.pre_error = Some("JSON 数组项应为对象".into());
            rows.push(row);
            continue;
        };
        let map: HashMap<String, &Value> = obj.iter().map(|(k, v)| (norm_key(k), v)).collect();
        let pick = |aliases: &[&str]| -> String {
            aliases
                .iter()
                .find_map(|a| map.get(&norm_key(a)))
                .map(|v| match v {
                    Value::String(s) => s.clone(),
                    Value::Number(n) => n.to_string(),
                    Value::Bool(b) => b.to_string(),
                    _ => String::new(),
                })
                .unwrap_or_default()
        };
        let mut row = RawRow::empty(line);
        row.ip = pick(IP_ALIASES);
        row.username = pick(USER_ALIASES);
        row.password = pick(PASS_ALIASES);
        row.name = pick(NAME_ALIASES);
        row.remark = pick(REMARK_ALIASES);
        if row.ip.trim().is_empty()
            && row.username.trim().is_empty()
            && row.password.is_empty()
            && row.name.trim().is_empty()
            && row.remark.trim().is_empty()
        {
            continue;
        }
        rows.push(row);
    }
    Ok(rows)
}

fn parse_delimited(text: &str) -> Result<(&'static str, Vec<RawRow>), String> {
    let first_line = text
        .lines()
        .map(|l| l.trim_start_matches('\u{feff}'))
        .find(|l| {
            let t = l.trim();
            !t.is_empty() && !t.starts_with('#')
        })
        .unwrap_or("");

    let delimiter = if first_line.contains('\t') {
        Some(b'\t')
    } else if first_line.contains(',') {
        Some(b',')
    } else if first_line.contains(';') {
        Some(b';')
    } else {
        None
    };

    let Some(delim) = delimiter else {
        return Ok(("TXT", parse_whitespace(text)));
    };

    let mut reader = csv::ReaderBuilder::new()
        .delimiter(delim)
        .has_headers(false)
        .flexible(true)
        .comment(Some(b'#'))
        .from_reader(text.as_bytes());

    let mut records: Vec<(usize, Vec<String>)> = Vec::new();
    for result in reader.records() {
        let record = result.map_err(|e| format!("文件解析失败：{e}"))?;
        let fields: Vec<String> = record.iter().map(|s| s.to_string()).collect();
        if fields.iter().all(|f| f.trim().is_empty()) {
            continue;
        }
        let line = record
            .position()
            .map(|p| p.line() as usize)
            .unwrap_or(records.len() + 1);
        records.push((line, fields));
    }

    let format = if delim == b'\t' { "TSV" } else { "CSV" };
    if records.is_empty() {
        return Ok((format, Vec::new()));
    }

    let headers: Vec<String> = records[0].1.clone();
    let ip_col = find_header_col(&headers, IP_ALIASES);
    let user_col = find_header_col(&headers, USER_ALIASES);
    let pass_col = find_header_col(&headers, PASS_ALIASES);
    let has_header = ip_col.is_some() && (user_col.is_some() || pass_col.is_some());

    if has_header {
        let user_col = user_col.ok_or_else(|| {
            "表头缺少用户名列（可用列名：username / user / 用户名 / 账号）".to_string()
        })?;
        let pass_col = pass_col
            .ok_or_else(|| "表头缺少密码列（可用列名：password / pwd / 密码）".to_string())?;
        let ip_col = ip_col.unwrap_or(0);
        let name_col = find_header_col(&headers, NAME_ALIASES);
        let remark_col = find_header_col(&headers, REMARK_ALIASES);

        let mut rows = Vec::new();
        for (line, fields) in records.into_iter().skip(1) {
            let get = |col: Option<usize>| -> &str {
                col.and_then(|c| fields.get(c)).map(|s| s.as_str()).unwrap_or("")
            };
            let mut row = RawRow::empty(line);
            row.ip = get(Some(ip_col)).trim().to_string();
            row.username = get(Some(user_col)).trim().to_string();
            row.password = get(Some(pass_col)).to_string();
            row.name = get(name_col).trim().to_string();
            row.remark = get(remark_col).trim().to_string();
            rows.push(row);
        }
        Ok((format, rows))
    } else {
        let mut rows = Vec::new();
        for (line, fields) in records {
            let get = |idx: usize| -> &str { fields.get(idx).map(|s| s.as_str()).unwrap_or("") };
            let mut row = RawRow::empty(line);
            row.ip = get(0).trim().to_string();
            row.username = get(1).trim().to_string();
            row.password = get(2).to_string();
            row.name = get(3).trim().to_string();
            row.remark = get(4).trim().to_string();
            if fields.len() < 3 {
                row.pre_error = Some("列数不足（需要 IP、用户名、密码）".into());
            }
            rows.push(row);
        }
        Ok((format, rows))
    }
}

fn parse_whitespace(text: &str) -> Vec<RawRow> {
    let mut rows = Vec::new();
    for (idx, raw_line) in text.lines().enumerate() {
        let line_no = idx + 1;
        let line = raw_line.trim().trim_start_matches('\u{feff}');
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let parts: Vec<&str> = line.split_whitespace().collect();
        let mut row = RawRow::empty(line_no);
        if parts.len() < 3 {
            row.ip = parts.first().copied().unwrap_or("").to_string();
            row.username = parts.get(1).copied().unwrap_or("").to_string();
            row.pre_error = Some("列数不足（需要 IP、用户名、密码）".into());
        } else {
            row.ip = parts[0].to_string();
            row.username = parts[1].to_string();
            row.password = parts[2].to_string();
            row.name = parts.get(3).copied().unwrap_or("").to_string();
            row.remark = if parts.len() > 4 {
                parts[4..].join(" ")
            } else {
                String::new()
            };
        }
        rows.push(row);
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn statuses(parsed: &ParsedImport) -> Vec<RowStatus> {
        parsed.rows.iter().map(|r| r.status).collect()
    }

    #[test]
    fn csv_with_headers_reordered_columns_and_quoted_password() {
        let text = "name,password,备注,ip,username\n\
                    跳板 A,\"P@ss,word\",研发,192.0.2.10,Administrator\n\
                    跳板 B,Example-Pass-02,,192.0.2.11,DOMAIN\\alice\n";
        let parsed = parse_import(text).unwrap();
        assert_eq!(parsed.format, "CSV");
        assert_eq!(parsed.rows.len(), 2);
        assert_eq!(statuses(&parsed), vec![RowStatus::Ok, RowStatus::Ok]);
        assert_eq!(parsed.rows[0].password, "P@ss,word");
        assert_eq!(parsed.rows[0].name, "跳板 A");
        assert_eq!(parsed.rows[0].remark, "研发");
        assert_eq!(parsed.rows[1].username, "DOMAIN\\alice");
    }

    #[test]
    fn csv_chinese_headers() {
        let text = "IP地址,用户名,密码,别名,说明\n192.0.2.10,Administrator,Example-Pass-01,跳板A,测试\n";
        let parsed = parse_import(text).unwrap();
        assert_eq!(statuses(&parsed), vec![RowStatus::Ok]);
        assert_eq!(parsed.rows[0].name, "跳板A");
        assert_eq!(parsed.rows[0].remark, "测试");
    }

    #[test]
    fn csv_without_headers_uses_positional_columns() {
        let text = "192.0.2.10,Administrator,Example-Pass-01,跳板A,备注一\n192.0.2.11,Administrator,Example-Pass-02\n";
        let parsed = parse_import(text).unwrap();
        assert_eq!(parsed.rows.len(), 2);
        assert_eq!(parsed.rows[0].name, "跳板A");
        assert_eq!(parsed.rows[0].remark, "备注一");
        assert_eq!(parsed.rows[1].name, "");
    }

    #[test]
    fn whitespace_txt_with_comments() {
        let text = "# comment\n\n192.0.2.10 Administrator Example-Pass-01 跳板A 备注 可以带空格\n192.0.2.11 Administrator Example-Pass-02\n";
        let parsed = parse_import(text).unwrap();
        assert_eq!(parsed.format, "TXT");
        assert_eq!(parsed.rows.len(), 2);
        assert_eq!(parsed.rows[0].remark, "备注 可以带空格");
        assert_eq!(parsed.rows[0].line, 3);
    }

    #[test]
    fn json_array_and_object_wrapper() {
        let arr = r#"[
            {"ip":"192.0.2.10","username":"Administrator","password":"p1","name":"A"},
            {"host":"192.0.2.11","user":"Administrator","pass":123456,"remark":"数字密码"}
        ]"#;
        let parsed = parse_import(arr).unwrap();
        assert_eq!(parsed.format, "JSON");
        assert_eq!(statuses(&parsed), vec![RowStatus::Ok, RowStatus::Ok]);
        assert_eq!(parsed.rows[1].password, "123456");
        assert_eq!(parsed.rows[1].ip, "192.0.2.11");

        let wrapped = r#"{"machines":[{"ip":"192.0.2.10","username":"u","password":"p"}]}"#;
        assert_eq!(parse_import(wrapped).unwrap().rows.len(), 1);
    }

    #[test]
    fn invalid_rows_and_duplicates_are_flagged() {
        let text = "ip,username,password\n\
                    bad-ip,u,p\n\
                    192.0.2.10,u,p\n\
                    192.0.2.10,u2,p2\n\
                    192.0.2.11,,p\n\
                    192.0.2.12,u,\n";
        let parsed = parse_import(text).unwrap();
        assert_eq!(
            statuses(&parsed),
            vec![
                RowStatus::Invalid,
                RowStatus::Ok,
                RowStatus::DuplicateInFile,
                RowStatus::Invalid,
                RowStatus::Invalid,
            ]
        );
        assert_eq!(parsed.rows[0].message.as_deref(), Some("IP 地址格式不正确（示例：192.0.2.10）"));
        assert_eq!(parsed.rows[3].message.as_deref(), Some("缺少用户名"));
        assert_eq!(parsed.rows[4].message.as_deref(), Some("缺少密码"));
    }

    #[test]
    fn preview_marks_existing_machines() {
        let parsed = parse_import("ip,username,password\n192.0.2.10,u,p\n192.0.2.11,u,p\n").unwrap();
        let existing: HashSet<String> = ["192.0.2.11".to_string()].into_iter().collect();
        let preview = build_preview(&parsed, &existing);
        assert_eq!(preview.total, 2);
        assert_eq!(preview.new_count, 1);
        assert_eq!(preview.existing_count, 1);
        assert_eq!(preview.valid, 2);
        assert_eq!(preview.invalid, 0);
        assert_eq!(preview.rows[1].status, RowStatus::DuplicateExisting);
        assert!(preview.rows[0].has_password);
    }

    #[test]
    fn gbk_bytes_are_decoded() {
        let (encoded, _, _) = encoding_rs::GBK.encode("ip,用户名,密码\n192.0.2.10,管理员,密码123\n");
        let text = decode_text(&encoded).unwrap();
        assert!(text.contains("管理员"));
        let parsed = parse_import(&text).unwrap();
        assert_eq!(parsed.rows[0].username, "管理员");
        assert_eq!(parsed.rows[0].password, "密码123");
    }

    #[test]
    fn tab_and_semicolon_delimiters() {
        let tsv = "ip\tusername\tpassword\n192.0.2.10\tu\tp\n";
        assert_eq!(parse_import(tsv).unwrap().format, "TSV");
        let semi = "ip;username;password\n192.0.2.10;u;p\n";
        let parsed = parse_import(semi).unwrap();
        assert_eq!(parsed.format, "CSV");
        assert_eq!(parsed.rows.len(), 1);
    }

    #[test]
    fn header_without_password_column_is_rejected() {
        let text = "ip,username\n192.0.2.10,u\n";
        let err = parse_import(text).unwrap_err();
        assert!(err.contains("密码列"));
    }

    #[test]
    fn empty_input_is_rejected() {
        assert!(parse_import("  \n\n").is_err());
        assert!(parse_import("# only comments\n").is_err());
    }
}
