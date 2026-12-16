import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { relaunch } from "@tauri-apps/plugin-process";
import { check } from "@tauri-apps/plugin-updater";
import { getCurrentWindow } from "@tauri-apps/api/window";
import "./style.css";

const state = {
  clips: [],
  tab: "recent",
  query: "",
  theme: localStorage.getItem("clipit-theme") || "light",
  newestId: null,
};

const list = document.querySelector("#clip-list");
const search = document.querySelector("#search");
const toast = document.querySelector("#toast");
const themeButton = document.querySelector("#theme-button");
const appWindow = isTauri() && globalThis.__TAURI_INTERNALS__ ? getCurrentWindow() : null;
const updateDialog = document.querySelector("#update-dialog");
const updateVersion = document.querySelector("#update-version");
const updateNotes = document.querySelector("#update-notes");
const updateProgress = document.querySelector("#update-progress");
const updateInstallButton = document.querySelector("#update-install");
let availableUpdate = null;
let dismissedUpdateVersion = null;
let toastTimeout;

function escapeHtml(value) {
  return value.replace(/[&<>"']/g, (char) => ({
    "&": "&amp;",
    "<": "&lt;",
    ">": "&gt;",
    '"': "&quot;",
    "'": "&#39;",
  })[char]);
}

function relativeTime(timestamp) {
  const minutes = Math.max(0, Math.floor((Date.now() - timestamp) / 60_000));
  if (minutes < 1) return "Just now";
  if (minutes < 60) return `${minutes} min ago`;
  const hours = Math.floor(minutes / 60);
  if (hours < 24) return `${hours} hr ago`;
  const days = Math.floor(hours / 24);
  return days === 1 ? "Yesterday" : `${days} days ago`;
}

function preview(clip) {
  if (clip.kind === "image") {
    return `<img class="image-preview" src="data:image/png;base64,${clip.image_data}" alt="Copied image" />`;
  }
  const text = escapeHtml(clip.text || "");
  const lines = text.split("\n");
  return `<div class="text-preview">${lines.slice(0, 3).join("<br>")}${lines.length > 3 ? "<br>…" : ""}</div>`;
}

function updateTheme() {
  document.documentElement.dataset.theme = state.theme;
  const nextTheme = state.theme === "light" ? "dark" : "light";
  themeButton.setAttribute("aria-label", `Switch to ${nextTheme} mode`);
  themeButton.title = `Switch to ${nextTheme} mode`;
  document.querySelector('meta[name="theme-color"]').content =
    state.theme === "light" ? "#f5f4f1" : "#17181c";
}

function render() {
  const recent = state.clips.filter((clip) => !clip.pinned);
  const pinned = state.clips.filter((clip) => clip.pinned);
  document.querySelector("#recent-count").textContent = recent.length;
  document.querySelector("#pinned-count").textContent = pinned.length;
  document.querySelector("#history-total").textContent = `${recent.length} / 10`;

  const visible = (state.tab === "pinned" ? pinned : recent).filter((clip) => {
    const text = clip.kind === "image" ? "image photo picture screenshot" : clip.text;
    return text.toLowerCase().includes(state.query.toLowerCase());
  });

  if (visible.length === 0) {
    const hasClips = (state.tab === "pinned" ? pinned : recent).length > 0;
    list.innerHTML = `<div class="empty-state">
      <div class="empty-icon" aria-hidden="true">${state.tab === "pinned" ? "☆" : "⌘"}</div>
      <h2>${hasClips ? "No matches" : state.tab === "pinned" ? "Nothing pinned yet" : "Your clipboard is ready"}</h2>
      <p>${hasClips ? "Try a different search." : state.tab === "pinned" ? "Pin a clip to keep it close." : "Copy text or an image and it will show up here."}</p>
    </div>`;
    return;
  }

  list.innerHTML = visible.map((clip) => `
    <article class="clip-card ${clip.kind === "image" ? "is-image" : ""} ${clip.id === state.newestId ? "is-new" : ""}" data-id="${clip.id}">
      <button class="clip-main" data-action="copy" aria-label="Copy ${clip.kind === "image" ? "image" : "text"} to clipboard">
        <div class="clip-meta">
          <span class="kind-label">${clip.kind === "image" ? "Image" : "Text"}</span>
          <span class="clip-time">${relativeTime(clip.created_at)}</span>
        </div>
        ${preview(clip)}
        <span class="copy-label">Copy clip</span>
      </button>
      <button class="pin-button ${clip.pinned ? "is-pinned" : ""}" data-action="pin" aria-label="${clip.pinned ? "Unpin" : "Pin"} clip" title="${clip.pinned ? "Unpin clip" : "Pin clip"}">${clip.pinned ? "★" : "☆"}</button>
    </article>
  `).join("");
}

function notify(message) {
  toast.textContent = message;
  toast.classList.add("visible");
  clearTimeout(toastTimeout);
  toastTimeout = setTimeout(() => toast.classList.remove("visible"), 2200);
}

async function refresh(isClipboardChange = false) {
  if (!appWindow) {
    state.clips = [];
    render();
    return;
  }
  const previousNewest = state.clips[0]?.id;
  state.clips = await invoke("get_history");
  state.newestId = isClipboardChange && state.clips[0]?.id !== previousNewest
    ? state.clips[0]?.id
    : null;
  render();
}

document.querySelectorAll(".tab").forEach((button) => {
  button.addEventListener("click", () => {
    state.tab = button.dataset.tab;
    document.querySelectorAll(".tab").forEach((tab) => tab.classList.toggle("active", tab === button));
    render();
  });
});

search.addEventListener("input", () => {
  state.query = search.value.trim();
  render();
});

themeButton.addEventListener("click", () => {
  state.theme = state.theme === "light" ? "dark" : "light";
  localStorage.setItem("clipit-theme", state.theme);
  updateTheme();
});

document.querySelector("#close-window").addEventListener("click", async () => {
  if (!appWindow) return;
  try {
    await appWindow.hide();
  } catch (error) {
    notify(`Couldn't close window: ${error}`);
  }
});

document.querySelector("#minimize-window").addEventListener("click", async () => {
  if (!appWindow) return;
  try {
    await appWindow.minimize();
  } catch (error) {
    notify(`Couldn't minimize window: ${error}`);
  }
});

document.addEventListener("keydown", (event) => {
  if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "f") {
    event.preventDefault();
    search.focus();
  }
  if (event.key === "Escape" && document.activeElement === search) {
    search.value = "";
    state.query = "";
    search.blur();
    render();
  }
});

list.addEventListener("click", async (event) => {
  const button = event.target.closest("[data-action]");
  if (!button) return;
  const card = button.closest(".clip-card");
  try {
    if (button.dataset.action === "copy") {
      await invoke("copy_clip", { id: card.dataset.id });
      notify("Clip copied. Paste it anywhere.");
    } else if (button.dataset.action === "pin") {
      await invoke("toggle_pin", { id: card.dataset.id });
      await refresh();
    }
  } catch (error) {
    notify(`Couldn't update clip: ${error}`);
  }
});

document.querySelector("#clear-button").addEventListener("click", async () => {
  try {
    await invoke("clear_recent");
    await refresh();
    notify("Recent clips cleared.");
  } catch (error) {
    notify(`Couldn't clear clips: ${error}`);
  }
});

document.querySelector("#update-later").addEventListener("click", () => {
  dismissedUpdateVersion = availableUpdate?.version || null;
  availableUpdate = null;
  updateDialog.close();
});

updateInstallButton.addEventListener("click", async () => {
  if (!availableUpdate) return;
  updateInstallButton.disabled = true;
  updateProgress.textContent = "Preparing the update…";
  let downloaded = 0;
  let contentLength = 0;
  try {
    await availableUpdate.downloadAndInstall((event) => {
      if (event.event === "Started") {
        contentLength = event.data.contentLength || 0;
        updateProgress.textContent = "Downloading the update…";
      } else if (event.event === "Progress") {
        downloaded += event.data.chunkLength;
        updateProgress.textContent = contentLength
          ? `Downloading the update… ${Math.round((downloaded / contentLength) * 100)}%`
          : "Downloading the update…";
      } else if (event.event === "Finished") {
        updateProgress.textContent = "Restarting Clipit…";
      }
    });
    await relaunch();
  } catch (error) {
    updateInstallButton.disabled = false;
    updateProgress.textContent = `Update failed: ${error}`;
  }
});

async function checkForUpdates() {
  if (!appWindow || availableUpdate) return;
  try {
    const update = await check();
    if (!update || update.version === dismissedUpdateVersion) return;
    availableUpdate = update;
    updateVersion.textContent = `Version ${update.version} is available.`;
    updateNotes.textContent = update.body || "Install now or come back to it later.";
    updateProgress.textContent = "";
    updateInstallButton.disabled = false;
    updateDialog.showModal();
  } catch (error) {
    console.warn("Clipit could not check for updates:", error);
  }
}

async function start() {
  updateTheme();
  if (appWindow) {
    await appWindow.onCloseRequested(async (event) => {
      event.preventDefault();
      await appWindow.hide();
    });
    await listen("history-changed", () => refresh(true));
  }
  await refresh();
  if (appWindow) {
    await checkForUpdates();
    window.setInterval(checkForUpdates, 6 * 60 * 60 * 1000);
  }
}

start().catch((error) => notify(`Clipboard history couldn't load: ${error}`));
