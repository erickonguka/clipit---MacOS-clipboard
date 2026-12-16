use std::{
    borrow::Cow,
    fs,
    path::PathBuf,
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};

use arboard::{Clipboard, ImageData};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use image::{codecs::png::PngEncoder, ImageEncoder};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tauri::{
    menu::MenuBuilder,
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, State,
};
use uuid::Uuid;

const MAX_RECENTS: usize = 10;
const POLL_INTERVAL: Duration = Duration::from_millis(100);

#[derive(Clone, Debug, Serialize, Deserialize)]
struct ClipItem {
    id: String,
    kind: String,
    text: String,
    image_data: Option<String>,
    created_at: u64,
    pinned: bool,
    fingerprint: String,
}

struct HistoryState {
    items: Arc<Mutex<Vec<ClipItem>>>,
    file_path: PathBuf,
}

#[tauri::command]
fn get_history(state: State<'_, HistoryState>) -> Result<Vec<ClipItem>, String> {
    state
        .items
        .lock()
        .map(|items| items.clone())
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn toggle_pin(id: String, state: State<'_, HistoryState>) -> Result<(), String> {
    let mut items = state.items.lock().map_err(|error| error.to_string())?;
    let clip = items
        .iter_mut()
        .find(|clip| clip.id == id)
        .ok_or_else(|| "Clip no longer exists".to_string())?;
    clip.pinned = !clip.pinned;
    persist(&state.file_path, &items)
}

#[tauri::command]
fn clear_recent(state: State<'_, HistoryState>) -> Result<(), String> {
    let mut items = state.items.lock().map_err(|error| error.to_string())?;
    items.retain(|clip| clip.pinned);
    persist(&state.file_path, &items)
}

#[tauri::command]
fn copy_clip(id: String, state: State<'_, HistoryState>) -> Result<(), String> {
    let clip = state
        .items
        .lock()
        .map_err(|error| error.to_string())?
        .iter()
        .find(|clip| clip.id == id)
        .cloned()
        .ok_or_else(|| "Clip no longer exists".to_string())?;

    let mut clipboard = Clipboard::new().map_err(|error| error.to_string())?;
    if clip.kind == "image" {
        let encoded = clip
            .image_data
            .ok_or_else(|| "Image data is missing".to_string())?;
        let bytes = BASE64.decode(encoded).map_err(|error| error.to_string())?;
        let image = image::load_from_memory(&bytes)
            .map_err(|error| error.to_string())?
            .to_rgba8();
        let (width, height) = image.dimensions();
        clipboard
            .set_image(ImageData {
                width: width as usize,
                height: height as usize,
                bytes: Cow::Owned(image.into_raw()),
            })
            .map_err(|error| error.to_string())
    } else {
        clipboard
            .set_text(clip.text)
            .map_err(|error| error.to_string())
    }
}

fn persist(path: &PathBuf, items: &[ClipItem]) -> Result<(), String> {
    let json = serde_json::to_vec(items).map_err(|error| error.to_string())?;
    fs::write(path, json).map_err(|error| error.to_string())
}

fn load_history(path: &PathBuf) -> Result<Vec<ClipItem>, String> {
    match fs::read(path) {
        Ok(contents) => serde_json::from_slice(&contents).map_err(|error| error.to_string()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error.to_string()),
    }
}

fn show_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.set_focus();
    }
}

fn make_tray_icon() -> tauri::image::Image<'static> {
    let mut pixels = vec![0_u8; 18 * 18 * 4];
    for y in 3..15 {
        for x in 4..14 {
            let edge = x == 4 || x == 13 || y == 3 || y == 14;
            let line = (y == 7 || y == 10) && (6..=11).contains(&x);
            if edge || line {
                let offset = (y * 18 + x) * 4;
                pixels[offset..offset + 4].copy_from_slice(&[0, 0, 0, 255]);
            }
        }
    }
    tauri::image::Image::new_owned(pixels, 18, 18)
}

fn install_tray(app: &tauri::App) -> tauri::Result<()> {
    let menu = MenuBuilder::new(app)
        .text("open", "Open Clipit")
        .separator()
        .text("quit", "Quit Clipit")
        .build()?;

    TrayIconBuilder::new()
        .menu(&menu)
        .tooltip("Clipit")
        .icon_templated(make_tray_icon())
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => show_window(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_window(tray.app_handle());
            }
        })
        .build(app)?;

    Ok(())
}

fn clipboard_watcher(app: AppHandle, state: Arc<HistoryState>) {
    thread::spawn(move || {
        let mut clipboard = loop {
            match Clipboard::new() {
                Ok(clipboard) => break clipboard,
                Err(error) => {
                    eprintln!("Clipit could not access the clipboard: {error}");
                    thread::sleep(Duration::from_secs(2));
                }
            }
        };
        let mut last_change_count = None;

        loop {
            let change_count = clipboard_change_count();
            if last_change_count != Some(change_count) {
                last_change_count = Some(change_count);
                let captured = match clipboard_image(&mut clipboard) {
                    Ok(image) => match encode_image(image) {
                        Ok((encoded, fingerprint)) => Some((
                            "image".to_string(),
                            String::new(),
                            Some(encoded),
                            fingerprint,
                        )),
                        Err(error) => {
                            eprintln!("Clipit could not encode a clipboard image: {error}");
                            None
                        }
                    },
                    Err(_) => clipboard
                        .get_text()
                        .ok()
                        .filter(|text| !text.is_empty())
                        .map(|text| {
                            let fingerprint = fingerprint("text", text.as_bytes());
                            ("text".to_string(), text, None, fingerprint)
                        }),
                };

                if let Some((kind, text, image_data, clip_fingerprint)) = captured {
                    match state.items.lock() {
                        Ok(mut items)
                            if items
                                .first()
                                .is_none_or(|clip| clip.fingerprint != clip_fingerprint) =>
                        {
                            let item = ClipItem {
                                id: Uuid::new_v4().to_string(),
                                kind,
                                text,
                                image_data,
                                created_at: now_millis(),
                                pinned: false,
                                fingerprint: clip_fingerprint,
                            };
                            items.insert(0, item);
                            trim_history(&mut items);
                            if let Err(error) = persist(&state.file_path, &items) {
                                eprintln!("Clipit could not save clipboard history: {error}");
                            }
                            if let Err(error) = app.emit("history-changed", ()) {
                                eprintln!("Clipit could not notify the window: {error}");
                            }
                        }
                        Ok(_) => {}
                        Err(error) => eprintln!("Clipit history lock failed: {error}"),
                    }
                }
            }
            thread::sleep(POLL_INTERVAL);
        }
    });
}

#[cfg(target_os = "macos")]
fn clipboard_change_count() -> isize {
    let pasteboard = objc2_app_kit::NSPasteboard::generalPasteboard();
    pasteboard.changeCount()
}

#[cfg(not(target_os = "macos"))]
fn clipboard_change_count() -> isize {
    0
}

#[cfg(target_os = "macos")]
fn clipboard_image(clipboard: &mut Clipboard) -> Result<ImageData<'static>, String> {
    use objc2_app_kit::{NSPasteboard, NSPasteboardTypePNG, NSPasteboardTypeTIFF};

    let pasteboard = NSPasteboard::generalPasteboard();
    let image_types = unsafe { [NSPasteboardTypePNG, NSPasteboardTypeTIFF] };
    for image_type in image_types {
        let Some(data) = pasteboard.dataForType(image_type) else {
            continue;
        };
        let bytes = unsafe { data.as_bytes_unchecked() };
        let Ok(image) = image::load_from_memory(bytes) else {
            continue;
        };
        let image = image.to_rgba8();
        let (width, height) = image.dimensions();
        return Ok(ImageData {
            width: width as usize,
            height: height as usize,
            bytes: Cow::Owned(image.into_raw()),
        });
    }

    clipboard.get_image().map_err(|error| error.to_string())
}

#[cfg(not(target_os = "macos"))]
fn clipboard_image(clipboard: &mut Clipboard) -> Result<ImageData<'static>, String> {
    clipboard.get_image().map_err(|error| error.to_string())
}

fn encode_image(image: ImageData<'_>) -> Result<(String, String), String> {
    let mut png = Vec::new();
    PngEncoder::new(&mut png)
        .write_image(
            image.bytes.as_ref(),
            image.width as u32,
            image.height as u32,
            image::ExtendedColorType::Rgba8,
        )
        .map_err(|error| error.to_string())?;
    let fingerprint = fingerprint("image", &png);
    Ok((BASE64.encode(png), fingerprint))
}

fn fingerprint(kind: &str, bytes: &[u8]) -> String {
    let mut digest = Sha256::new();
    digest.update(kind.as_bytes());
    digest.update(bytes);
    format!("{:x}", digest.finalize())
}

fn trim_history(items: &mut Vec<ClipItem>) {
    let mut recents = 0;
    items.retain(|clip| {
        if clip.pinned {
            true
        } else {
            recents += 1;
            recents <= MAX_RECENTS
        }
    });
}

fn now_millis() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            fs::create_dir_all(&data_dir)?;
            let file_path = data_dir.join("clipboard-history.json");
            let items = load_history(&file_path).unwrap_or_else(|error| {
                eprintln!("Clipit could not read saved history: {error}");
                Vec::new()
            });
            let state = Arc::new(HistoryState {
                items: Arc::new(Mutex::new(items)),
                file_path,
            });
            app.manage(HistoryState {
                items: state.items.clone(),
                file_path: state.file_path.clone(),
            });
            install_tray(app)?;
            clipboard_watcher(app.handle().clone(), state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_history,
            toggle_pin,
            clear_recent,
            copy_clip
        ])
        .run(tauri::generate_context!())
        .expect("error while running Clipit");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clip(id: &str, pinned: bool) -> ClipItem {
        ClipItem {
            id: id.into(),
            kind: "text".into(),
            text: id.into(),
            image_data: None,
            created_at: 0,
            pinned,
            fingerprint: id.into(),
        }
    }

    #[test]
    fn keeps_ten_recent_items_and_preserves_pins() {
        let mut items = vec![clip("saved-pin", true)];
        items.extend((0..12).rev().map(|index| clip(&index.to_string(), false)));

        trim_history(&mut items);

        assert_eq!(items.iter().filter(|item| !item.pinned).count(), 10);
        assert!(items.iter().any(|item| item.id == "saved-pin"));
        assert!(!items.iter().any(|item| item.id == "0"));
        assert!(items.iter().any(|item| item.id == "11"));
    }
}
