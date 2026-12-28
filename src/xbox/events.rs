use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::Deserialize;
use serde_json::Value;

use crate::error::Error;
use crate::xbox::achievements::ProgressStatus;

const COLLECTOR_URL: &str = "https://v20.events.data.microsoft.com/OneCollector/1.0/";
const EVENTS_LIST_URL: &str = "https://api.github.com/repos/Achievement-Labs/achievement-labs/git/trees/main:Events?recursive=1";
const EVENTS_FILE_URL: &str =
    "https://raw.githubusercontent.com/Achievement-Labs/achievement-labs/main/Events/";
const PARALLEL_DOWNLOADS: usize = 16;
const USER_AGENT: &str = "unlokd";
const MANIFEST_FILE: &str = ".manifest.json";

struct TitleRecord {
    fully_supported: bool,
    template: String,
    achievements: serde_json::Map<String, Value>,
}

pub(crate) struct EventPlan {
    template: String,
    batches: Vec<Vec<Replacement>>,
}

struct Replacement {
    target: String,
    replacement: String,
}

static TITLES: Mutex<Option<HashMap<u64, TitleRecord>>> = Mutex::new(None);
static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

#[derive(Deserialize)]
struct Listing {
    tree: Vec<RemoteEntry>,
    truncated: bool,
}

#[derive(Deserialize)]
struct RemoteEntry {
    path: String,
    sha: String,
}

#[derive(Clone)]
struct RemoteFile {
    name: String,
    sha: String,
    url: String,
}

pub(crate) async fn sync() -> Result<(), Error> {
    let dir = crate::config::events_dir()?;
    let client = reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(Duration::from_secs(600))
        .build()?;
    let remote = fetch_listing(&client).await?;
    let mut manifest = load_manifest(&dir);
    let mut unchanged = 0usize;
    let mut pending = Vec::new();
    for file in &remote {
        let current = manifest.get(&file.name).map(String::as_str);
        if needs_download(current, &file.sha, dir.join(&file.name).is_file()) {
            pending.push(file.clone());
        } else {
            unchanged += 1;
        }
    }
    tracing::info!(pending = pending.len(), unchanged, "syncing event games");

    let slots = Arc::new(tokio::sync::Semaphore::new(PARALLEL_DOWNLOADS));
    let mut tasks = tokio::task::JoinSet::new();
    for file in pending {
        let client = client.clone();
        let dest = dir.join(&file.name);
        let slots = Arc::clone(&slots);
        tasks.spawn(async move {
            let _slot = slots.acquire_owned().await;
            write_download(&client, &file.url, &dest).await?;
            Ok::<RemoteFile, Error>(file)
        });
    }

    let mut updated = 0usize;
    let mut failed = 0usize;
    let mut first_error = None;
    while let Some(joined) = tasks.join_next().await {
        let err = match joined {
            Ok(Ok(file)) => {
                manifest.insert(file.name, file.sha);
                updated += 1;
                // Now and then, so closing the app does not start the download over.
                if updated.is_multiple_of(50) {
                    save_manifest(&dir, &manifest)?;
                }
                continue;
            }
            Ok(Err(err)) => err.to_string(),
            Err(err) => err.to_string(),
        };
        first_error.get_or_insert(err);
        failed += 1;
    }
    save_manifest(&dir, &manifest)?;
    // Old files stay until everything that replaces them is here.
    let removed = if failed == 0 {
        remove_stale(&dir, &mut manifest, &remote)?
    } else {
        0
    };

    if updated > 0 || removed > 0 {
        *titles()? = None;
    }
    if let Some(err) = first_error {
        return Err(Error::Xbox(format!(
            "{failed} event file(s) failed to download: {err}"
        )));
    }
    tracing::info!(updated, unchanged, removed, "event games updated");
    Ok(())
}

fn remove_stale(
    dir: &Path,
    manifest: &mut HashMap<String, String>,
    remote: &[RemoteFile],
) -> Result<usize, Error> {
    let names: HashSet<&str> = remote.iter().map(|file| file.name.as_str()).collect();
    let mut removed = 0;
    manifest.retain(|name, _| {
        if names.contains(name.as_str()) || !safe_event_name(name) {
            return names.contains(name.as_str());
        }
        let path = dir.join(name);
        if path.is_file() {
            if std::fs::remove_file(&path).is_err() {
                return true;
            }
            removed += 1;
        }
        false
    });
    save_manifest(dir, manifest)?;
    Ok(removed)
}

async fn fetch_listing(client: &reqwest::Client) -> Result<Vec<RemoteFile>, Error> {
    let listing: Listing = client
        .get(EVENTS_LIST_URL)
        .header(reqwest::header::ACCEPT, "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    remote_files(listing)
}

/// The template and the data of every game that has both. `<id>/<id>.json` is
/// kept as `<id>.json` and `<id>/Data.json` as `<id>.data.json`.
fn remote_files(listing: Listing) -> Result<Vec<RemoteFile>, Error> {
    let shas: HashMap<String, String> = listing
        .tree
        .into_iter()
        .map(|entry| (entry.path, entry.sha))
        .collect();
    let mut files = Vec::new();
    for (path, data_sha) in &shas {
        let Some(id) = path.strip_suffix("/Data.json") else {
            continue;
        };
        if id.is_empty() || !id.bytes().all(|byte| byte.is_ascii_digit()) {
            continue;
        }
        let template = format!("{id}/{id}.json");
        let Some(template_sha) = shas.get(&template) else {
            continue;
        };
        files.push(RemoteFile {
            name: format!("{id}.json"),
            sha: template_sha.clone(),
            url: format!("{EVENTS_FILE_URL}{template}"),
        });
        files.push(RemoteFile {
            name: data_name(id),
            sha: data_sha.clone(),
            url: format!("{EVENTS_FILE_URL}{path}"),
        });
    }
    // An empty list means the layout changed again. Acting on it would delete every game.
    if listing.truncated || files.is_empty() {
        return Err(Error::Xbox("the event list could not be read".into()));
    }
    Ok(files)
}

fn data_name(title_id: impl std::fmt::Display) -> String {
    format!("{title_id}.data.json")
}

fn needs_download(saved_sha: Option<&str>, remote_sha: &str, present: bool) -> bool {
    !(present && saved_sha == Some(remote_sha))
}

fn safe_event_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('.')
        && !name.ends_with(".partial")
        && !name.contains(['/', '\\', ':', '\0'])
        && name.bytes().all(|byte| byte >= 32)
}

fn load_manifest(dir: &Path) -> HashMap<String, String> {
    let path = dir.join(MANIFEST_FILE);
    let Ok(text) = std::fs::read_to_string(path) else {
        return HashMap::new();
    };
    serde_json::from_str(&text).unwrap_or_default()
}

fn save_manifest(dir: &Path, files: &HashMap<String, String>) -> Result<(), Error> {
    let path = dir.join(MANIFEST_FILE);
    let tmp = partial_path(&path);
    std::fs::write(&tmp, serde_json::to_vec(files)?)?;
    replace_file(&tmp, &path)?;
    Ok(())
}

async fn write_download(client: &reqwest::Client, url: &str, dest: &Path) -> Result<(), Error> {
    let mut response = client.get(url).send().await?.error_for_status()?;
    let tmp = partial_path(dest);
    let write_result = async {
        let mut file = std::fs::File::create(&tmp)?;
        while let Some(chunk) = response.chunk().await? {
            std::io::Write::write_all(&mut file, &chunk)?;
        }
        file.sync_all()?;
        Ok::<(), Error>(())
    }
    .await;
    if let Err(err) = write_result {
        let _ = std::fs::remove_file(&tmp);
        return Err(err);
    }
    replace_file(&tmp, dest)?;
    Ok(())
}

fn partial_path(dest: &Path) -> PathBuf {
    let name = dest
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("event");
    dest.with_file_name(format!(".{name}.partial"))
}

fn replace_file(tmp: &Path, dest: &Path) -> Result<(), Error> {
    if dest.exists() {
        std::fs::remove_file(dest)?;
    }
    if let Err(err) = std::fs::rename(tmp, dest) {
        let _ = std::fs::remove_file(tmp);
        return Err(err.into());
    }
    Ok(())
}

pub(crate) struct InstalledTemplate {
    pub title_id: u64,
    pub in_catalog: bool,
}

pub(crate) fn install_template(path: &Path, bytes: &[u8]) -> Result<InstalledTemplate, Error> {
    let title_id = template_title_id(path)?;
    let bytes = strip_bom(bytes);
    validate_template(bytes)?;
    let dir = crate::config::events_dir()?;
    let dest = dir.join(format!("{title_id}.json"));
    let same = match (path.canonicalize(), dest.canonicalize()) {
        (Ok(source), Ok(destination)) => source == destination,
        _ => false,
    };
    if !same {
        std::fs::write(&dest, bytes)?;
    }
    if let Ok(mut guard) = titles()
        && let Some(cache) = guard.as_mut()
    {
        cache.remove(&title_id);
    }
    Ok(InstalledTemplate {
        title_id,
        in_catalog: title_has_events(title_id)?,
    })
}

fn template_title_id(path: &Path) -> Result<u64, Error> {
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("file");
    let Some(stem) = name
        .strip_suffix(".json")
        .or_else(|| name.strip_suffix(".JSON"))
    else {
        return Err(Error::Xbox(format!("{name} is not a titleid.json file")));
    };
    if stem.eq_ignore_ascii_case("data") {
        return Err(Error::Xbox(
            "Data.json is the event list, not a game template".into(),
        ));
    }
    if stem.is_empty() || !stem.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(Error::Xbox(format!("{name} is not a titleid.json file")));
    }
    stem.parse::<u64>()
        .map_err(|_| Error::Xbox(format!("{name} is not a titleid.json file")))
}

fn strip_bom(bytes: &[u8]) -> &[u8] {
    bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes)
}

fn strip_bom_text(text: &str) -> &str {
    text.strip_prefix('\u{feff}').unwrap_or(text)
}

fn strip_trailing_commas(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    let mut in_string = false;
    let mut escaped = false;
    while index < bytes.len() {
        let byte = bytes[index];
        if in_string {
            out.push(byte);
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == b'"' {
                in_string = false;
            }
            index += 1;
            continue;
        }
        if byte == b'"' {
            in_string = true;
            out.push(byte);
            index += 1;
            continue;
        }
        if byte == b',' {
            let mut next = index + 1;
            while next < bytes.len() && matches!(bytes[next], b' ' | b'\t' | b'\r' | b'\n') {
                next += 1;
            }
            if next < bytes.len() && matches!(bytes[next], b'}' | b']') {
                index += 1;
                continue;
            }
        }
        out.push(byte);
        index += 1;
    }
    String::from_utf8(out).expect("stripping ASCII commas keeps valid UTF-8")
}

fn parse_event_json(text: &str) -> Result<Value, serde_json::Error> {
    let text = strip_bom_text(text);
    let text = strip_trailing_commas(text);
    serde_json::from_str(&text)
}

fn validate_template(bytes: &[u8]) -> Result<(), Error> {
    if bytes.is_empty() {
        return Err(Error::Xbox("event template is empty".into()));
    }
    let text = std::str::from_utf8(bytes)
        .map_err(|err| Error::Xbox(format!("event template is not valid utf-8: {err}")))?;
    if text.contains("REPLACE") {
        return Ok(());
    }
    let value = parse_event_json(text)
        .map_err(|err| Error::Xbox(format!("event template is not valid json: {err}")))?;
    if !value.is_object() {
        return Err(Error::Xbox("event template must be a json object".into()));
    }
    Ok(())
}

pub(crate) fn missing_event_support(title_id: u64) -> Result<Option<&'static str>, Error> {
    let in_catalog = title_has_events(title_id)?;
    let has_template = crate::config::events_dir()?
        .join(format!("{title_id}.json"))
        .is_file();
    Ok(support_gap(has_template, in_catalog))
}

fn support_gap(has_template: bool, in_catalog: bool) -> Option<&'static str> {
    match (has_template, in_catalog) {
        (true, true) => None,
        (false, false) => Some("This event-based game is not supported."),
        (false, true) => Some("This event-based game has no event template file."),
        (true, false) => Some("This event-based game has no data entry."),
    }
}

pub(crate) fn partial_event_ids(title_id: u64) -> Result<Option<HashSet<String>>, Error> {
    if missing_event_support(title_id)?.is_some() {
        return Ok(None);
    }
    let mut guard = titles()?;
    let cache = guard.get_or_insert_with(HashMap::new);
    if !load_title_into(cache, title_id)? {
        return Ok(None);
    }
    let title = &cache[&title_id];
    if title.fully_supported {
        return Ok(None);
    }
    Ok(Some(title.achievements.keys().cloned().collect()))
}

pub(crate) fn title_has_events(title_id: u64) -> Result<bool, Error> {
    Ok(title_entry(title_id)?.is_some())
}

pub(crate) fn event_plan(title_id: u64, achievement_id: &str) -> Result<Option<EventPlan>, Error> {
    let mut guard = titles()?;
    let cache = guard.get_or_insert_with(HashMap::new);
    if !load_title_into(cache, title_id)? {
        return Ok(None);
    }
    let title = &cache[&title_id];
    let achievement_id = achievement_id.trim();
    match title.achievements.get(achievement_id) {
        Some(body) => Ok(Some(EventPlan {
            template: title.template.clone(),
            batches: batches(body)?,
        })),
        None if title.fully_supported => {
            Err(Error::Xbox("this achievement has no event data".into()))
        }
        None => Ok(None),
    }
}

pub(crate) async fn send_event_plan(
    authorization: &str,
    events_token: &str,
    xuid: &str,
    plan: &EventPlan,
) -> Result<ProgressStatus, Error> {
    let authorization = authorization.trim();
    if authorization.is_empty() {
        return Err(Error::Xbox("authorization is empty".into()));
    }
    let events_token = events_token.trim();
    if events_token.is_empty() {
        return Err(Error::Xbox("events authorization is empty".into()));
    }
    let xuid = xuid.trim();
    if xuid.is_empty() {
        return Err(Error::Xbox("xuid is empty".into()));
    }
    if plan.batches.is_empty() {
        return Err(Error::Xbox("this achievement has no event data".into()));
    }
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .http1_only()
        .build()?;
    let mut status = ProgressStatus::Updated;
    for batch in &plan.batches {
        let seq = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let body = render_event(&plan.template, batch, xuid, seq)?;
        status = post_event(&client, authorization, events_token, body).await?;
        if status != ProgressStatus::Updated {
            return Ok(status);
        }
    }
    Ok(status)
}

/// The entry of one game, from its own file or from the single file of older versions.
fn title_entry(title_id: u64) -> Result<Option<String>, Error> {
    let dir = crate::config::events_dir()?;
    for name in [data_name(title_id), "Data.json".to_owned()] {
        match std::fs::read_to_string(dir.join(name)) {
            Ok(data) => {
                let data = strip_bom_text(&data);
                if let Some(entry) = extract_title(data, title_id) {
                    return Ok(Some(entry.to_owned()));
                }
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
            Err(err) => return Err(err.into()),
        }
    }
    Ok(None)
}

fn titles() -> Result<std::sync::MutexGuard<'static, Option<HashMap<u64, TitleRecord>>>, Error> {
    TITLES
        .lock()
        .map_err(|_| Error::Xbox("event database lock was poisoned".into()))
}

fn load_title_into(cache: &mut HashMap<u64, TitleRecord>, title_id: u64) -> Result<bool, Error> {
    if cache.contains_key(&title_id) {
        return Ok(true);
    }
    let Some(entry) = title_entry(title_id)? else {
        return Ok(false);
    };
    let value: Value = parse_event_json(&entry)?;
    let obj = value
        .as_object()
        .ok_or_else(|| Error::Xbox("event title entry is not an object".into()))?;
    let fully_supported = obj
        .get("FullySupported")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let achievements = obj
        .get("Achievements")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let template = read_template(&crate::config::events_dir()?, title_id)?;
    cache.insert(
        title_id,
        TitleRecord {
            fully_supported,
            template,
            achievements,
        },
    );
    Ok(true)
}

fn read_template(dir: &Path, title_id: u64) -> Result<String, Error> {
    let path = dir.join(format!("{title_id}.json"));
    match std::fs::read_to_string(&path) {
        Ok(text) => Ok(strip_bom_text(&text).to_owned()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Err(Error::Xbox(format!(
            "event template {title_id}.json was not found"
        ))),
        Err(err) => Err(err.into()),
    }
}

fn extract_title(data: &str, title_id: u64) -> Option<&str> {
    let pattern = format!("\n  \"{title_id}\": {{");
    let start = data.find(&pattern)?;
    let open = start + pattern.len() - 1;
    let end = end_of_object(data, open)?;
    Some(&data[open..=end])
}

fn end_of_object(data: &str, open: usize) -> Option<usize> {
    let bytes = data.as_bytes();
    let mut depth = 0i32;
    let mut in_string = false;
    let mut escape = false;
    let mut index = open;
    while index < bytes.len() {
        let byte = bytes[index];
        if in_string {
            if escape {
                escape = false;
            } else if byte == b'\\' {
                escape = true;
            } else if byte == b'"' {
                in_string = false;
            }
        } else if byte == b'"' {
            in_string = true;
        } else if byte == b'{' {
            depth += 1;
        } else if byte == b'}' {
            depth -= 1;
            if depth == 0 {
                return Some(index);
            }
        }
        index += 1;
    }
    None
}

fn batches(body: &Value) -> Result<Vec<Vec<Replacement>>, Error> {
    let obj = body
        .as_object()
        .ok_or_else(|| Error::Xbox("event achievement data is not an object".into()))?;
    let requests: Vec<&Value> = obj
        .iter()
        .filter(|(key, _)| is_request_key(key))
        .map(|(_, value)| value)
        .collect();
    if !requests.is_empty() {
        return requests.into_iter().map(replacements).collect();
    }
    Ok(vec![replacements(body)?])
}

fn is_request_key(key: &str) -> bool {
    let Some(rest) = key.strip_prefix("Request") else {
        return false;
    };
    !rest.is_empty() && rest.bytes().all(|byte| byte.is_ascii_digit())
}

fn replacements(body: &Value) -> Result<Vec<Replacement>, Error> {
    let obj = body
        .as_object()
        .ok_or_else(|| Error::Xbox("event request is not an object".into()))?;
    let mut ops = Vec::new();
    for value in obj.values() {
        if value.get("ReplacementType").is_some() {
            ops.push(Replacement::from_value(value)?);
        }
    }
    Ok(ops)
}

impl Replacement {
    fn from_value(value: &Value) -> Result<Self, Error> {
        let kind = value
            .get("ReplacementType")
            .and_then(Value::as_str)
            .unwrap_or("");
        if kind != "Replace" {
            return Err(Error::Xbox(format!("unsupported event replacement {kind}")));
        }
        let target = value
            .get("Target")
            .and_then(Value::as_str)
            .filter(|target| !target.is_empty())
            .ok_or_else(|| Error::Xbox("event replacement is missing a target".into()))?;
        let replacement = value
            .get("Replacement")
            .ok_or_else(|| Error::Xbox("event replacement is missing a value".into()))?;
        Ok(Self {
            target: target.to_owned(),
            replacement: replacement_text(replacement)?,
        })
    }
}

fn replacement_text(value: &Value) -> Result<String, Error> {
    Ok(match value {
        Value::String(text) => text.clone(),
        Value::Number(number) => number.to_string(),
        Value::Bool(flag) => flag.to_string(),
        Value::Null => "null".to_owned(),
        other => serde_json::to_string(other)?,
    })
}

fn render_event(
    template: &str,
    ops: &[Replacement],
    xuid: &str,
    seq: u64,
) -> Result<String, Error> {
    let mut body = template.to_owned();
    for op in ops {
        body = body.replace(&op.target, &op.replacement);
    }
    let session = uuid::Uuid::new_v4().to_string();
    body = body.replace("REPLACEXUID", xuid);
    body = body.replace("REPLACESESSIONGUID", &session);
    body = body.replace("REPLACETIME", &format_utc(system_now()));
    body = body.replace("REPLACESEQ", &seq.to_string());
    let value: Value = parse_event_json(&body).map_err(|err| {
        Error::Xbox(format!(
            "event template is not valid json after replacement: {err}"
        ))
    })?;
    Ok(serde_json::to_string(&value)?)
}

fn system_now() -> Duration {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
}

fn format_utc(duration: Duration) -> String {
    let secs = duration.as_secs();
    let frac = duration.subsec_nanos() / 100;
    let days = (secs / 86_400) as i64;
    let time = secs % 86_400;
    let (year, month, day) = civil_from_days(days);
    let hour = time / 3_600;
    let minute = (time % 3_600) / 60;
    let second = time % 60;
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{frac:07}Z")
}

fn civil_from_days(days: i64) -> (i32, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { year + 1 } else { year };
    (year as i32, month as u32, day as u32)
}

async fn post_event(
    client: &reqwest::Client,
    authorization: &str,
    events_token: &str,
    body: String,
) -> Result<ProgressStatus, Error> {
    let tickets = format!("\"1\"=\"{events_token}\"");
    let auth = sanitized_auth_header(authorization);
    let response = client
        .post(COLLECTOR_URL)
        .header("Content-Type", "application/x-json-stream")
        .header("user-agent", "MSDW")
        .header("cache-control", "no-cache")
        .header("Accept", "application/json")
        .header("Accept-Encoding", "gzip, deflate")
        .header("reliability-mode", "standard")
        .header(
            "client-version",
            "EUTC-Windows-C++-no-10.0.22621.3296.amd64fre.ni_release.220506-1250-no",
        )
        .header(
            "apikey",
            "0890af88a9ed4cc886a14f5e174a2827-9de66c5e-f867-43a8-a7b8-e0ddd481cca4-7548,95c1f21d6cb047a09e7b423c1cb2222e-9965f07b-54fa-498e-9727-9e8d24dec39e-7027",
        )
        .header("Client-Id", "NO_AUTH")
        .header("Host", "v20.events.data.microsoft.com")
        .header("Connection", "close")
        .header("authxtoken", auth)
        .header("tickets", tickets)
        .body(body)
        .send()
        .await?;
    let status = response.status().as_u16();
    let text = response.text().await?;
    Ok(event_status(status, &text))
}

fn sanitized_auth_header(authorization: &str) -> String {
    let authorization = authorization.trim();
    let Some(start) = authorization.find("XBL3.0 x=") else {
        return authorization.to_owned();
    };
    let value_start = start + "XBL3.0 x=".len();
    let digits = authorization[value_start..]
        .bytes()
        .take_while(|byte| byte.is_ascii_digit())
        .count();
    let semicolon = value_start + digits;
    if digits == 0 || authorization.as_bytes().get(semicolon) != Some(&b';') {
        return authorization.to_owned();
    }
    format!(
        "{}XBL3.0 x=-;{}",
        &authorization[..start],
        &authorization[semicolon + 1..]
    )
}

fn event_status(status: u16, body: &str) -> ProgressStatus {
    match status {
        401 => return ProgressStatus::Unauthorized,
        403 => return ProgressStatus::Forbidden,
        200..=299 => {}
        _ => {
            let snippet: String = body.chars().take(180).collect();
            return ProgressStatus::Rejected(format!("events returned {status}: {snippet}"));
        }
    }
    let Ok(value) = parse_event_json(body) else {
        return ProgressStatus::Updated;
    };
    let Some(obj) = value.as_object() else {
        return ProgressStatus::Updated;
    };
    let accepted = obj.get("acc").and_then(Value::as_u64);
    let rejected = obj.get("rej").and_then(Value::as_u64);
    let token_failure = obj
        .get("TokenCrackingFailure")
        .is_some_and(|value| !matches!(value, Value::Null | Value::Bool(false)));
    let explicit_rejection = obj
        .get("efi")
        .and_then(Value::as_object)
        .is_some_and(|efi| {
            efi.values().any(|value| {
                value.as_str() == Some("all")
                    || value.as_array().is_some_and(|items| !items.is_empty())
            })
        });
    let listed_errors = obj
        .get("errors")
        .and_then(Value::as_array)
        .is_some_and(|errors| !errors.is_empty());
    if accepted == Some(0)
        || rejected.is_some_and(|count| count > 0)
        || token_failure
        || explicit_rejection
        || listed_errors
    {
        let snippet: String = body.chars().take(180).collect();
        return ProgressStatus::Rejected(format!("events rejected the payload: {snippet}"));
    }
    ProgressStatus::Updated
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::{
        Replacement, batches, civil_from_days, event_status, extract_title, format_utc,
        parse_event_json, render_event, sanitized_auth_header, strip_bom_text,
        strip_trailing_commas,
    };
    use crate::xbox::achievements::ProgressStatus;
    use serde_json::Value;
    use std::time::Duration;

    #[test]
    fn support_gap_requires_both_files() {
        assert!(super::support_gap(true, true).is_none());
        assert!(
            super::support_gap(false, false)
                .unwrap()
                .contains("not supported")
        );
        assert!(
            super::support_gap(false, true)
                .unwrap()
                .contains("template")
        );
        assert!(
            super::support_gap(true, false)
                .unwrap()
                .contains("data entry")
        );
    }

    #[test]
    fn event_names_stay_inside_the_events_folder() {
        assert!(super::safe_event_name("226038481.json"));
        assert!(super::safe_event_name("Data.json"));
        assert!(super::safe_event_name("Project Cars.json"));
        assert!(!super::safe_event_name(".manifest.json"));
        assert!(!super::safe_event_name("../config.json"));
        assert!(!super::safe_event_name("nested/file.json"));
        assert!(!super::safe_event_name(".Data.json.partial"));
    }

    fn listing(paths: &[&str]) -> super::Listing {
        super::Listing {
            truncated: false,
            tree: paths
                .iter()
                .map(|path| super::RemoteEntry {
                    path: (*path).to_owned(),
                    sha: format!("sha of {path}"),
                })
                .collect(),
        }
    }

    #[test]
    fn listing_keeps_games_with_template_and_data() {
        let mut files = super::remote_files(listing(&[
            "Stats.json",
            "10",
            "10/10.json",
            "10/Data.json",
            "10/Stats.json",
            "11/11.json",
            "12/Data.json",
            "../x/Data.json",
        ]))
        .unwrap();
        files.sort_by(|left, right| left.name.cmp(&right.name));
        let names: Vec<_> = files.iter().map(|file| file.name.as_str()).collect();
        assert_eq!(names, ["10.data.json", "10.json"]);
        assert!(files[0].url.ends_with("/Events/10/Data.json"));
        assert_eq!(files[1].sha, "sha of 10/10.json");
    }

    #[test]
    fn unknown_or_cut_listings_are_refused() {
        assert!(super::remote_files(listing(&["10.json", "Data.json"])).is_err());
        let mut cut = listing(&["10/10.json", "10/Data.json"]);
        cut.truncated = true;
        assert!(super::remote_files(cut).is_err());
    }

    #[test]
    fn stale_files_go_and_the_users_own_stay() {
        let dir = std::env::temp_dir().join(format!("unlokd-events-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        for name in ["10.json", "Data.json", "99.json"] {
            std::fs::write(dir.join(name), "{}").unwrap();
        }
        let mut manifest = HashMap::from([
            ("10.json".to_owned(), "a".to_owned()),
            ("Data.json".to_owned(), "b".to_owned()),
        ]);
        let remote = super::remote_files(listing(&["10/10.json", "10/Data.json"])).unwrap();
        assert_eq!(
            super::remove_stale(&dir, &mut manifest, &remote).unwrap(),
            1
        );
        assert!(dir.join("10.json").is_file());
        assert!(dir.join("99.json").is_file());
        assert!(!dir.join("Data.json").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn unchanged_files_are_not_downloaded_again() {
        assert!(!super::needs_download(Some("abc"), "abc", true));
        assert!(super::needs_download(Some("abc"), "def", true));
        assert!(super::needs_download(Some("abc"), "abc", false));
        assert!(super::needs_download(None, "abc", true));
    }

    #[test]
    fn template_names_are_title_ids() {
        assert_eq!(
            super::template_title_id(std::path::Path::new("226038481.json")).unwrap(),
            226038481
        );
        assert!(super::template_title_id(std::path::Path::new("Data.json")).is_err());
        assert!(super::template_title_id(std::path::Path::new("notes.txt")).is_err());
        assert!(super::validate_template(b"[]").is_err());
        assert!(super::validate_template(br#"{"name":"Game"}"#).is_ok());
    }

    #[test]
    fn utc_epoch_and_a_known_day() {
        assert_eq!(
            format_utc(Duration::from_secs(0)),
            "1970-01-01T00:00:00.0000000Z"
        );
        assert_eq!(civil_from_days(18_628), (2021, 1, 1));
        assert_eq!(
            format_utc(Duration::from_secs(1_609_459_200)),
            "2021-01-01T00:00:00.0000000Z"
        );
    }

    #[test]
    fn extract_reads_one_top_level_title() {
        let data = "{\n  \"10\": {\"Achievements\": {\"1\": {\"n\": \"}\" }}},\n  \"11\": {\"FullySupported\": true}\n}\n";
        let title = extract_title(data, 10).unwrap();
        let parsed: Value = serde_json::from_str(title).unwrap();
        assert_eq!(parsed["Achievements"]["1"]["n"], "}");
        assert!(extract_title(data, 99).is_none());
    }

    #[test]
    fn requests_stay_in_file_order() {
        let body: Value = serde_json::json!({
            "Request10": {
                "EventReplacement": {
                    "ReplacementType": "Replace",
                    "Target": "REPLACEEVENTNAME",
                    "Replacement": "First"
                }
            },
            "Request2": {
                "DataReplacement": {
                    "ReplacementType": "Replace",
                    "Target": "REPLACEDATA",
                    "Replacement": {"name": "Second"}
                }
            }
        });
        let batches = batches(&body).unwrap();
        assert_eq!(batches.len(), 2);
        assert_eq!(batches[0][0].target, "REPLACEEVENTNAME");
        assert_eq!(batches[0][0].replacement, "First");
        assert_eq!(batches[1][0].replacement, "{\"name\":\"Second\"}");
    }

    #[test]
    fn direct_replacements_are_one_event() {
        let body: Value = serde_json::json!({
            "EventReplacement": {
                "ReplacementType": "Replace",
                "Target": "NAME",
                "Replacement": "Score"
            },
            "DataReplacement1": {
                "ReplacementType": "Replace",
                "Target": "DATA",
                "Replacement": 3
            }
        });
        let batches = batches(&body).unwrap();
        assert_eq!(batches.len(), 1);
        assert_eq!(batches[0][1].replacement, "3");
    }

    #[test]
    fn bom_and_trailing_commas_are_tolerated() {
        let text = "\u{feff}{\"a\":[1,2,],\"b\":{\"c\":\"x,}\",},\n}";
        let value = parse_event_json(text).unwrap();
        assert_eq!(value["a"][1], 2);
        assert_eq!(value["b"]["c"], "x,}");
        assert_eq!(strip_bom_text("\u{feff}abc"), "abc");
        assert_eq!(
            strip_trailing_commas(r#"{"a":[1,],"b":"x,}"}"#),
            r#"{"a":[1],"b":"x,}"}"#
        );
        assert!(super::validate_template(br#"{"name":"Game",}"#).is_ok());
        assert!(super::validate_template("\u{feff}{\"name\":\"Game\"}".as_bytes()).is_ok());
    }

    #[test]
    fn multi_request_template_with_placeholders_and_trailing_comma_renders() {
        let template =
            "\u{feff}{\n  \"name\": \"Game.REPLACEEVENTNAME\",\n  \"data\": REPLACEDATA,\n}";
        assert!(super::validate_template(template.as_bytes()).is_ok());
        let body: Value = serde_json::json!({
            "Request1": {
                "EventReplacement": {
                    "ReplacementType": "Replace",
                    "Target": "REPLACEEVENTNAME",
                    "Replacement": "First"
                },
                "DataReplacement": {
                    "ReplacementType": "Replace",
                    "Target": "REPLACEDATA",
                    "Replacement": {"value": 1}
                }
            },
            "Request2": {
                "EventReplacement": {
                    "ReplacementType": "Replace",
                    "Target": "REPLACEEVENTNAME",
                    "Replacement": "Second"
                },
                "DataReplacement": {
                    "ReplacementType": "Replace",
                    "Target": "REPLACEDATA",
                    "Replacement": {"value": 2}
                }
            }
        });
        let batches = batches(&body).unwrap();
        assert_eq!(batches.len(), 2);
        let first: Value =
            serde_json::from_str(&render_event(template, &batches[0], "9", 1).unwrap()).unwrap();
        let second: Value =
            serde_json::from_str(&render_event(template, &batches[1], "9", 2).unwrap()).unwrap();
        assert_eq!(first["name"], "Game.First");
        assert_eq!(second["name"], "Game.Second");
        assert_eq!(second["data"]["value"], 2);
    }

    #[test]
    fn template_tokens_are_filled_and_minified() {
        let template = r#"{
            "name": "Game.NAME",
            "time": "REPLACETIME",
            "seq": REPLACESEQ,
            "data": DATA
        }"#;
        let ops = vec![
            Replacement {
                target: "NAME".into(),
                replacement: "Record".into(),
            },
            Replacement {
                target: "DATA".into(),
                replacement: r#"{"userId":"REPLACEXUID","playerSessionId":"REPLACESESSIONGUID"}"#
                    .into(),
            },
        ];
        let rendered = render_event(template, &ops, "42", 7).unwrap();
        assert!(!rendered.contains('\n'));
        let value: Value = serde_json::from_str(&rendered).unwrap();
        assert_eq!(value["name"], "Game.Record");
        assert_eq!(value["seq"], 7);
        assert_eq!(value["data"]["userId"], "42");
        assert_ne!(value["data"]["playerSessionId"], "REPLACESESSIONGUID");
        assert!(value["time"].as_str().unwrap().ends_with('Z'));
    }

    #[test]
    fn collector_errors_are_rejected() {
        assert_eq!(event_status(200, r#"{"acc":1}"#), ProgressStatus::Updated);
        assert!(matches!(
            event_status(200, r#"{"acc":1,"errors":[{"msg":"bad"}]}"#),
            ProgressStatus::Rejected(_)
        ));
        assert_eq!(event_status(401, ""), ProgressStatus::Unauthorized);
    }

    #[test]
    fn collector_rejection_fields_are_honored() {
        assert_eq!(
            event_status(
                200,
                r#"{"acc":1,"rej":0,"TokenCrackingFailure":false,"efi":{}}"#
            ),
            ProgressStatus::Updated
        );
        assert_eq!(event_status(200, ""), ProgressStatus::Updated);
        assert_eq!(event_status(200, "not json"), ProgressStatus::Updated);
        for body in [
            r#"{"acc":1,"rej":1}"#,
            r#"{"acc":1,"TokenCrackingFailure":true}"#,
            r#"{"acc":1,"efi":{"a":"all"}}"#,
            r#"{"acc":1,"efi":{"a":["x"]}}"#,
        ] {
            assert!(
                matches!(event_status(200, body), ProgressStatus::Rejected(_)),
                "{body}"
            );
        }
    }

    #[test]
    fn collector_uses_v20_and_redacts_the_hash() {
        assert_eq!(
            super::COLLECTOR_URL,
            "https://v20.events.data.microsoft.com/OneCollector/1.0/"
        );
        assert_eq!(
            sanitized_auth_header("XBL3.0 x=123456;jwt"),
            "XBL3.0 x=-;jwt"
        );
        assert_eq!(
            sanitized_auth_header("x:XBL3.0 x=123456;jwt"),
            "x:XBL3.0 x=-;jwt"
        );
        assert_eq!(
            sanitized_auth_header("XBL3.0 x=abc;jwt"),
            "XBL3.0 x=abc;jwt"
        );
        assert_eq!(
            sanitized_auth_header("  XBL3.0 x=99;tok  "),
            "XBL3.0 x=-;tok"
        );
    }

    #[test]
    fn count_bout_record_score_renders() {
        let template = include_str!("testdata/226038481.json");
        let body: Value = serde_json::json!({
            "Request1": {
                "EventReplacement": {
                    "ReplacementType": "Replace",
                    "Target": "REPLACEEVENTNAME",
                    "Replacement": "RecordScore"
                },
                "MetaDataReplacement": {
                    "ReplacementType": "Replace",
                    "Target": "REPLACEMETADATA",
                    "Replacement": "\"metadata\":{\"f\":{\"baseData\":{\"f\":{\"properties\":{\"f\":{\"RecordScore\":4}},\"ver\":2}}},\"privTags\":33554432,\"policies\":0},"
                },
                "DataReplacement": {
                    "ReplacementType": "Replace",
                    "Target": "REPLACEDATA",
                    "Replacement": "{\"baseType\":\"Microsoft.XboxLive.InGame\",\"baseData\":{\"measurements\":{},\"name\":\"RecordScore\",\"playerSessionId\":\"REPLACESESSIONGUID\",\"properties\":{\"RecordScore\":100000},\"serviceConfigId\":\"56b30100-30ca-428f-ae8c-86613d594f4d\",\"titleId\":226038481,\"userId\":\"REPLACEXUID\",\"ver\":1}}"
                }
            }
        });
        let batches = batches(&body).unwrap();
        let rendered = render_event(template, &batches[0], "9", 3).unwrap();
        let value: Value = serde_json::from_str(&rendered).unwrap();
        assert_eq!(value["name"], "Microsoft.XboxLive.T226038481.RecordScore");
        assert_eq!(value["ext"]["utc"]["seq"], 3);
        assert_eq!(value["data"]["baseData"]["userId"], "9");
        assert_eq!(
            value["data"]["baseData"]["properties"]["RecordScore"],
            100000
        );
    }
}
