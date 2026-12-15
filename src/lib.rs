use openidea_plugin::views::{View, ViewEvent, Viewport, Views};
use openidea_plugin::{
    Context, Error, Event, EventKind, Invocation, LogLevel, NotificationLevel, Plugin, host,
    register_plugin,
};
use serde::{Deserialize, Serialize};
use std::time::Duration;

const VIEW_PROGRESS: &str = "nyan-bar";
const VIEW_STUDIO: &str = "studio";

const KEY_CUSTOM_SKINS: &str = "custom.skins.v1";
const KEY_ACTIVE_SKIN_OVERRIDE: &str = "override.activeSkin";
const KEY_ENABLED_OVERRIDE: &str = "override.enabled";
const KEY_SEEN_SKIN_SETTING: &str = "seen.setting.skin";
const KEY_SEEN_ENABLED_SETTING: &str = "seen.setting.enabled";

const MAX_CUSTOM_SKINS: usize = 20;
const MAX_IMAGE_DATA_URL_BYTES: usize = 1_500_000;

const BUILTIN_SKINS: &[&str] = &[
    "nyan-cat",
    "shiba-run",
    "pixel-rocket",
    "cyber-slime",
    "cyber-pulse",
];

const ALLOWED_TRAILS: &[&str] = &[
    "auto",
    "afterimage",
    "rainbow",
    "gradient",
    "cyber",
    "sparkles",
    "solid",
    "none",
];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomSkin {
    pub id: String,
    pub name: String,
    pub image_data_url: String,
    pub trail_style: String,
    pub primary_color: String,
    pub secondary_color: String,
    pub sprite_height: u32,
    pub flip_on_bounce: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RuntimeOptions {
    enabled: bool,
    active_skin_id: String,
    speed: f64,
    show_sparkles: bool,
    flip_on_bounce: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ProgressStatePayload {
    kind: &'static str,
    enabled: bool,
    active_skin_id: String,
    speed: f64,
    show_sparkles: bool,
    flip_on_bounce: bool,
    custom_skin: Option<CustomSkin>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct StudioStatePayload {
    kind: &'static str,
    enabled: bool,
    active_skin_id: String,
    speed: f64,
    show_sparkles: bool,
    flip_on_bounce: bool,
    custom_skins: Vec<CustomSkin>,
    locale: String,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "kebab-case")]
enum StudioMessage {
    Init,
    SelectSkin {
        #[serde(rename = "skinId")]
        skin_id: String,
    },
    SaveCustomSkin {
        skin: CustomSkin,
    },
    DeleteCustomSkin {
        #[serde(rename = "skinId")]
        skin_id: String,
    },
    SetEnabled {
        enabled: bool,
    },
    RunDemo,
}

#[derive(Default)]
pub struct NyanProgressBar;

impl NyanProgressBar {
    fn is_zh() -> bool {
        host::locale().to_ascii_lowercase().starts_with("zh")
    }

    fn load_custom_skins() -> Vec<CustomSkin> {
        let Ok(Some(raw)) = host::storage::get(KEY_CUSTOM_SKINS) else {
            return Vec::new();
        };
        serde_json::from_str::<Vec<CustomSkin>>(&raw).unwrap_or_default()
    }

    fn save_custom_skins(skins: &[CustomSkin]) -> Result<(), Error> {
        let json = serde_json::to_string(skins)
            .map_err(|e| Error::Failed(format!("serialize custom skins: {e}")))?;
        host::storage::set(KEY_CUSTOM_SKINS, &json)
    }

    fn clear_override_if_setting_changed(seen_key: &str, current: Option<String>, override_key: &str) {
        let current = current.unwrap_or_default();
        let seen = host::storage::get(seen_key).ok().flatten();
        if let Some(seen) = &seen
            && *seen != current
        {
            let _ = host::storage::delete(override_key);
        }
        if seen.as_deref() != Some(current.as_str()) {
            let _ = host::storage::set(seen_key, &current);
        }
    }

    fn load_options(custom_skins: &[CustomSkin]) -> RuntimeOptions {
        let enabled = host::storage::get(KEY_ENABLED_OVERRIDE)
            .ok()
            .flatten()
            .and_then(|v| v.parse::<bool>().ok())
            .or_else(|| host::setting_bool("enabled"))
            .unwrap_or(true);

        let fallback_skin = host::setting_string("skin")
            .filter(|s| BUILTIN_SKINS.contains(&s.as_str()))
            .unwrap_or_else(|| "nyan-cat".to_string());

        let active_skin_id = host::storage::get(KEY_ACTIVE_SKIN_OVERRIDE)
            .ok()
            .flatten()
            .filter(|id| {
                BUILTIN_SKINS.contains(&id.as_str())
                    || custom_skins.iter().any(|c| &c.id == id)
            })
            .unwrap_or(fallback_skin);

        let speed = host::setting_number("speed")
            .unwrap_or(1.0)
            .clamp(0.5, 2.5);
        let show_sparkles = host::setting_bool("showSparkles").unwrap_or(true);
        let flip_on_bounce = host::setting_bool("flipOnBounce").unwrap_or(true);

        RuntimeOptions {
            enabled,
            active_skin_id,
            speed,
            show_sparkles,
            flip_on_bounce,
        }
    }

    fn validate_and_normalize_skin(mut skin: CustomSkin) -> Result<CustomSkin, Error> {
        skin.id = skin.id.trim().to_string();
        if skin.id.is_empty() || skin.id.len() > 64 {
            return Err(Error::Invalid("custom skin id must be 1..64 characters".into()));
        }
        if !skin.id.starts_with("custom:") {
            skin.id = format!("custom:{}", skin.id);
        }
        skin.name = skin.name.trim().chars().take(40).collect();
        if skin.name.is_empty() {
            skin.name = if Self::is_zh() {
                "自定义皮肤".into()
            } else {
                "Custom Skin".into()
            };
        }

        let allowed_prefix = [
            "data:image/png;base64,",
            "data:image/gif;base64,",
            "data:image/webp;base64,",
            "data:image/svg+xml;base64,",
        ]
        .iter()
        .any(|p| skin.image_data_url.starts_with(p));
        if !allowed_prefix {
            return Err(Error::Invalid(
                "image must be a base64 PNG, GIF, WebP, or SVG data URL".into(),
            ));
        }
        if skin.image_data_url.len() > MAX_IMAGE_DATA_URL_BYTES {
            return Err(Error::Invalid(
                "uploaded image exceeds 1.5 MB limit".into(),
            ));
        }

        if !ALLOWED_TRAILS.contains(&skin.trail_style.as_str()) {
            skin.trail_style = "rainbow".into();
        }
        if !is_hex_color(&skin.primary_color) {
            skin.primary_color = "#ff5c8a".into();
        }
        if !is_hex_color(&skin.secondary_color) {
            skin.secondary_color = "#5c9dff".into();
        }
        skin.sprite_height = skin.sprite_height.clamp(12, 24);
        Ok(skin)
    }

    fn push_progress_state() {
        let custom_skins = Self::load_custom_skins();
        let opts = Self::load_options(&custom_skins);
        let active_custom = custom_skins
            .into_iter()
            .find(|c| c.id == opts.active_skin_id);

        let payload = ProgressStatePayload {
            kind: "state",
            enabled: opts.enabled,
            active_skin_id: opts.active_skin_id,
            speed: opts.speed,
            show_sparkles: opts.show_sparkles,
            flip_on_bounce: opts.flip_on_bounce,
            custom_skin: active_custom,
        };
        if let Ok(json) = serde_json::to_string(&payload) {
            let _ = host::post_view_message(VIEW_PROGRESS, &json);
        }
    }

    fn push_studio_state() {
        let custom_skins = Self::load_custom_skins();
        let opts = Self::load_options(&custom_skins);
        let payload = StudioStatePayload {
            kind: "studio-state",
            enabled: opts.enabled,
            active_skin_id: opts.active_skin_id,
            speed: opts.speed,
            show_sparkles: opts.show_sparkles,
            flip_on_bounce: opts.flip_on_bounce,
            custom_skins,
            locale: host::locale(),
        };
        if let Ok(json) = serde_json::to_string(&payload) {
            let _ = host::post_view_message(VIEW_STUDIO, &json);
        }
    }

    fn broadcast_all() {
        Self::push_progress_state();
        Self::push_studio_state();
    }

    fn run_demo_progress() {
        let is_zh = Self::is_zh();
        let title = if is_zh {
            "Nyan 进度条演示"
        } else {
            "Nyan Progress Studio Demo"
        };
        let task = host::begin_task(title, true);
        // The progress view for this task starts from its built-in default skin and
        // asks for the plugin state once it is ready. This loop blocks the plugin, so
        // that request cannot be answered until the demo is over; keep pushing the
        // state while the loop runs so the selected skin is used from the first frame.
        Self::push_progress_state();
        // Phase 1: Indeterminate bounce (1.5s)
        let phase1_msg = if is_zh { "不定进度折返中…" } else { "Indeterminate bounce…" };
        for tick in 0..15 {
            if task.is_cancelled() {
                return;
            }
            if tick % 3 == 0 {
                Self::push_progress_state();
            }
            task.report(0, None, Some(phase1_msg));
            std::thread::sleep(Duration::from_millis(100));
        }
        // Phase 2: Determinate 0 -> 100% (2.5s)
        for step in 0..=25 {
            if task.is_cancelled() {
                return;
            }
            if step % 5 == 0 {
                Self::push_progress_state();
            }
            let pct = step * 4;
            let msg = if is_zh {
                format!("正在奔跑 {pct}%")
            } else {
                format!("Nyanning {pct}%")
            };
            task.report(pct, Some(100), Some(&msg));
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

fn is_hex_color(s: &str) -> bool {
    let bytes = s.as_bytes();
    bytes.len() == 7
        && bytes[0] == b'#'
        && bytes[1..].iter().all(|b| b.is_ascii_hexdigit())
}

impl Plugin for NyanProgressBar {
    fn activate(&mut self, _ctx: &Context) -> Result<(), Error> {
        if let Err(e) = host::subscribe(EventKind::SettingsChanged) {
            host::log(
                LogLevel::Warn,
                &format!("nyan-progress-studio failed to subscribe settings-changed: {e}"),
            );
        }
        Self::push_progress_state();
        Ok(())
    }

    fn run_command(
        &mut self,
        id: &str,
        _ctx: &Invocation,
        _arg: Option<&str>,
    ) -> Result<Option<String>, Error> {
        let is_zh = Self::is_zh();
        match id {
            "open-studio" => {
                host::reveal_view(VIEW_STUDIO)?;
                Self::push_studio_state();
                Ok(None)
            }
            "toggle" => {
                let custom_skins = Self::load_custom_skins();
                let next_enabled = !Self::load_options(&custom_skins).enabled;
                host::storage::set(
                    KEY_ENABLED_OVERRIDE,
                    if next_enabled { "true" } else { "false" },
                )?;
                Self::broadcast_all();
                let msg = match (is_zh, next_enabled) {
                    (true, true) => "已开启 Nyan 进度条皮肤",
                    (true, false) => "已恢复原生进度条",
                    (false, true) => "Nyan Progress Studio enabled",
                    (false, false) => "Restored native progress bar",
                };
                host::notify(NotificationLevel::Info, "Nyan Progress Studio", msg);
                Ok(None)
            }
            "next-skin" => {
                let custom_skins = Self::load_custom_skins();
                let opts = Self::load_options(&custom_skins);
                let mut all_ids: Vec<String> =
                    BUILTIN_SKINS.iter().map(|s| (*s).to_string()).collect();
                for c in &custom_skins {
                    all_ids.push(c.id.clone());
                }
                let pos = all_ids
                    .iter()
                    .position(|x| x == &opts.active_skin_id)
                    .unwrap_or(0);
                let next_id = &all_ids[(pos + 1) % all_ids.len()];
                host::storage::set(KEY_ACTIVE_SKIN_OVERRIDE, next_id)?;
                if !opts.enabled {
                    host::storage::set(KEY_ENABLED_OVERRIDE, "true")?;
                }
                Self::broadcast_all();
                let display_name = custom_skins
                    .iter()
                    .find(|c| &c.id == next_id)
                    .map(|c| c.name.as_str())
                    .unwrap_or(next_id.as_str());
                let msg = if is_zh {
                    format!("已切换皮肤：{display_name}")
                } else {
                    format!("Switched skin: {display_name}")
                };
                host::notify(NotificationLevel::Info, "Nyan Progress Studio", &msg);
                Ok(None)
            }
            "preview-task" => {
                Self::run_demo_progress();
                Ok(None)
            }
            _ => Err(Error::NotFound(format!("unknown command: {id}"))),
        }
    }

    fn handle_events(&mut self, events: &[Event], _ctx: &Invocation) {
        for event in events {
            if let Event::Other { kind, data } = event
                && kind == "settings-changed"
            {
                // The host also sends every key once when the plugin loads (each IDE
                // start), so a listed key does not mean the user changed it. Only drop
                // the Skin Studio choice when the setting's value really differs from
                // the one seen last time.
                if let Ok(keys) = serde_json::from_str::<Vec<String>>(data) {
                    for key in keys {
                        match key.as_str() {
                            "enabled" => {
                                let current = host::setting_bool("enabled").map(|b| b.to_string());
                                Self::clear_override_if_setting_changed(
                                    KEY_SEEN_ENABLED_SETTING,
                                    current,
                                    KEY_ENABLED_OVERRIDE,
                                );
                            }
                            "skin" => {
                                let current = host::setting_string("skin");
                                Self::clear_override_if_setting_changed(
                                    KEY_SEEN_SKIN_SETTING,
                                    current,
                                    KEY_ACTIVE_SKIN_OVERRIDE,
                                );
                            }
                            _ => {}
                        }
                    }
                }
                Self::broadcast_all();
            }
        }
    }
}

impl Views for NyanProgressBar {
    fn render(
        &mut self,
        view: &str,
        _viewport: Option<Viewport>,
        _ctx: &Invocation,
    ) -> Result<View, Error> {
        Err(Error::NotFound(format!("declarative view not used for {view}")))
    }

    fn handle(&mut self, view: &str, event: ViewEvent, _ctx: &Invocation) -> Result<(), Error> {
        let ViewEvent::Message(raw) = event else {
            return Ok(());
        };

        if view == VIEW_PROGRESS {
            if raw.trim() == "init" {
                Self::push_progress_state();
            }
            return Ok(());
        }

        if view == VIEW_STUDIO {
            let msg: StudioMessage = serde_json::from_str(&raw)
                .map_err(|e| Error::Invalid(format!("invalid studio message: {e}")))?;

            match msg {
                StudioMessage::Init => {
                    Self::push_studio_state();
                }
                StudioMessage::SelectSkin { skin_id } => {
                    let custom_skins = Self::load_custom_skins();
                    let valid = BUILTIN_SKINS.contains(&skin_id.as_str())
                        || custom_skins.iter().any(|c| c.id == skin_id);
                    if !valid {
                        return Err(Error::NotFound(format!("skin not found: {skin_id}")));
                    }
                    host::storage::set(KEY_ACTIVE_SKIN_OVERRIDE, &skin_id)?;
                    host::storage::set(KEY_ENABLED_OVERRIDE, "true")?;
                    Self::broadcast_all();
                }
                StudioMessage::SaveCustomSkin { skin } => {
                    let normalized = Self::validate_and_normalize_skin(skin)?;
                    let mut skins = Self::load_custom_skins();
                    if let Some(existing) = skins.iter_mut().find(|s| s.id == normalized.id) {
                        *existing = normalized.clone();
                    } else {
                        if skins.len() >= MAX_CUSTOM_SKINS {
                            return Err(Error::Invalid(format!(
                                "at most {MAX_CUSTOM_SKINS} custom skins are supported"
                            )));
                        }
                        skins.push(normalized.clone());
                    }
                    Self::save_custom_skins(&skins)?;
                    host::storage::set(KEY_ACTIVE_SKIN_OVERRIDE, &normalized.id)?;
                    host::storage::set(KEY_ENABLED_OVERRIDE, "true")?;
                    Self::broadcast_all();
                }
                StudioMessage::DeleteCustomSkin { skin_id } => {
                    let mut skins = Self::load_custom_skins();
                    skins.retain(|s| s.id != skin_id);
                    Self::save_custom_skins(&skins)?;
                    if host::storage::get(KEY_ACTIVE_SKIN_OVERRIDE)
                        .ok()
                        .flatten()
                        .as_deref()
                        == Some(skin_id.as_str())
                    {
                        let _ = host::storage::set(KEY_ACTIVE_SKIN_OVERRIDE, "nyan-cat");
                    }
                    Self::broadcast_all();
                }
                StudioMessage::SetEnabled { enabled } => {
                    host::storage::set(
                        KEY_ENABLED_OVERRIDE,
                        if enabled { "true" } else { "false" },
                    )?;
                    Self::broadcast_all();
                }
                StudioMessage::RunDemo => {
                    Self::run_demo_progress();
                }
            }
        }

        Ok(())
    }
}

register_plugin!(NyanProgressBar, views);

#[cfg(test)]
mod tests {
    use super::*;
    use openidea_plugin::mock::MockHost;

    fn sample_png_data_url() -> String {
        // 1x1 transparent PNG
        "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNkYAAAAAYAAjCB0C8AAAAASUVORK5CYII=".into()
    }

    #[test]
    fn saves_selects_and_broadcasts_custom_uploaded_skin() {
        let mock = MockHost::install();
        mock.set_locale("zh-CN");
        let mut plugin = NyanProgressBar;

        let save_msg = serde_json::json!({
            "op": "save-custom-skin",
            "skin": {
                "id": "custom:my-cat",
                "name": "我的橘猫",
                "imageDataUrl": sample_png_data_url(),
                "trailStyle": "rainbow",
                "primaryColor": "#ff9900",
                "secondaryColor": "#ff55aa",
                "spriteHeight": 20,
                "flipOnBounce": true
            }
        })
        .to_string();

        plugin
            .handle(VIEW_STUDIO, ViewEvent::Message(save_msg), &mock.invocation())
            .unwrap();

        let messages = mock.view_messages();
        let progress_msg = messages
            .iter()
            .rev()
            .find(|(v, _)| v == VIEW_PROGRESS)
            .map(|(_, m)| m)
            .expect("expected message posted to progress bar");
        assert!(progress_msg.contains("\"activeSkinId\":\"custom:my-cat\""));
        assert!(progress_msg.contains("我的橘猫"));
        assert!(progress_msg.contains("data:image/png;base64,"));

        // Deleting active custom skin falls back to nyan-cat
        let del_msg = serde_json::json!({
            "op": "delete-custom-skin",
            "skinId": "custom:my-cat"
        })
        .to_string();
        plugin
            .handle(VIEW_STUDIO, ViewEvent::Message(del_msg), &mock.invocation())
            .unwrap();
        let latest_progress = mock
            .view_messages()
            .into_iter()
            .rev()
            .find(|(v, _)| v == VIEW_PROGRESS)
            .unwrap()
            .1;
        assert!(latest_progress.contains("\"activeSkinId\":\"nyan-cat\""));
    }

    #[test]
    fn rejects_invalid_data_url_schemes() {
        let mock = MockHost::install();
        let mut plugin = NyanProgressBar;
        let bad_msg = serde_json::json!({
            "op": "save-custom-skin",
            "skin": {
                "id": "custom:evil",
                "name": "Bad",
                "imageDataUrl": "data:text/html;base64,PHNjcmlwdD48L3NjcmlwdD4=",
                "trailStyle": "rainbow",
                "primaryColor": "#ff0000",
                "secondaryColor": "#00ff00",
                "spriteHeight": 18,
                "flipOnBounce": true
            }
        })
        .to_string();
        let res = plugin.handle(VIEW_STUDIO, ViewEvent::Message(bad_msg), &mock.invocation());
        assert!(matches!(res, Err(Error::Invalid(_))));
    }

    #[test]
    fn toggle_and_next_skin_commands_update_progress_bar() {
        let mock = MockHost::install();
        let mut plugin = NyanProgressBar;

        plugin.run_command("next-skin", &mock.invocation(), None).unwrap();
        let msg = mock
            .view_messages()
            .into_iter()
            .rev()
            .find(|(v, _)| v == VIEW_PROGRESS)
            .unwrap()
            .1;
        assert!(msg.contains("\"activeSkinId\":\"shiba-run\""));

        plugin.run_command("toggle", &mock.invocation(), None).unwrap();
        let msg2 = mock
            .view_messages()
            .into_iter()
            .rev()
            .find(|(v, _)| v == VIEW_PROGRESS)
            .unwrap()
            .1;
        assert!(msg2.contains("\"enabled\":false"));
    }

    #[test]
    fn selected_skin_survives_restart() {
        let mock = MockHost::install();
        mock.set_setting("skin", "\"nyan-cat\"");
        mock.set_setting("enabled", "true");
        let mut plugin = NyanProgressBar;

        // First load: the host hands over every setting key once.
        let startup = || Event::Other {
            kind: "settings-changed".into(),
            data: r#"["enabled","skin"]"#.into(),
        };
        plugin.handle_events(&[startup()], &mock.invocation());

        let select = serde_json::json!({ "op": "select-skin", "skinId": "cyber-pulse" }).to_string();
        plugin
            .handle(VIEW_STUDIO, ViewEvent::Message(select), &mock.invocation())
            .unwrap();

        // IDE restart: a fresh instance, and the same startup event again.
        let mut restarted = NyanProgressBar;
        restarted.activate(&mock.context("iysaa.nyan-progress-studio")).unwrap();
        restarted.handle_events(&[startup()], &mock.invocation());
        let msg = mock
            .view_messages()
            .into_iter()
            .rev()
            .find(|(v, _)| v == VIEW_PROGRESS)
            .unwrap()
            .1;
        assert!(msg.contains("\"activeSkinId\":\"cyber-pulse\""), "{msg}");

        // A real change of the Settings value still takes precedence.
        mock.set_setting("skin", "\"shiba-run\"");
        restarted.handle_events(&[startup()], &mock.invocation());
        let msg = mock
            .view_messages()
            .into_iter()
            .rev()
            .find(|(v, _)| v == VIEW_PROGRESS)
            .unwrap()
            .1;
        assert!(msg.contains("\"activeSkinId\":\"shiba-run\""), "{msg}");
    }
}
