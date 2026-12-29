//! State and actions. Drawing lives in `views.rs`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use dm_core::catalog::{self, CatalogFile, CatalogMod};
use dm_core::install::{self, DEFILADE_SE_FOLDER};
use dm_core::launch::{is_running, launch_game, open_url};
use dm_core::lists::{self, ListMod, ModList};
use dm_core::nexus::{self, describe_nexus, NexusError};
use dm_core::paths;
use dm_core::saves;
use dm_core::store::{self, Config, Registry, RegistryEntry};
use dm_core::toggle;
use dm_core::watch::{self, WatchFile};
use eframe::egui;

use crate::images::Images;

/// Nexus id of DefiladeSE, which most mods need.
pub const DEFILADE_SE_ID: u64 = 3;
const WATCH_EVERY: Duration = Duration::from_secs(2);
/// Large mods weigh over 1 GB: wait up to 30 minutes for the browser.
const WATCH_LIMIT: u32 = 900;

#[derive(Clone, Copy, PartialEq)]
pub enum Tab {
    Catalogue,
    Installed,
    Lists,
    Settings,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Sort {
    Downloads,
    Likes,
    Size,
    Updated,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Tone {
    Idle,
    Working,
    Good,
    Bad,
}

/// What to install. `file_id` 0 means a file already on this PC.
#[derive(Clone, Debug)]
pub struct Target {
    pub mod_id: u64,
    pub mod_name: String,
    pub file_id: u64,
    pub version: String,
    pub path: Option<PathBuf>,
    /// Folder of the older copy this one takes the place of.
    pub replaces: Option<String>,
}

#[derive(Clone)]
pub enum Confirm {
    Uninstall { folder: String, name: String },
    Overwrite(Target),
    Restore(u64),
    DeleteList(usize),
}

pub struct Installed {
    pub folder: String,
    pub name: String,
    pub version: String,
    pub mod_id: u64,
    /// Ids known to DefiladeSE; empty when it has nothing to switch.
    pub ids: Vec<String>,
    pub on: bool,
}

pub enum Load<T> {
    Waiting,
    Ready(T),
    Failed(String),
}

enum Event {
    Catalog(Result<(Vec<CatalogMod>, bool), NexusError>),
    Files(u64, Result<Vec<CatalogFile>, NexusError>),
    /// Nexus wants this account to download from the website.
    UseBrowser(Target),
    Done(Result<String, String>),
    /// Newer files, by installed folder.
    Updates(HashMap<String, CatalogFile>),
    /// The game started; the text is set when saves could not be copied.
    Launched(Result<Option<String>, String>),
}

struct Watch {
    target: Target,
    dir: PathBuf,
    baseline: Vec<WatchFile>,
    prev: Vec<WatchFile>,
    attempts: u32,
    next: Instant,
}

pub struct App {
    pub config: Config,
    pub images: Images,
    pub tab: Tab,
    pub query: String,
    pub category: Option<String>,
    pub sort: Sort,
    pub catalog: Load<Vec<CatalogMod>>,
    /// Indexes into the catalogue after search, category and sort.
    pub shown: Vec<usize>,
    pub installed: Vec<Installed>,
    pub updates: HashMap<String, CatalogFile>,
    pub lists: Vec<ModList>,
    pub list_name: String,
    pub backups: Vec<u64>,
    /// Where the game keeps saves and settings.
    game_data: PathBuf,
    /// Where Modfilade keeps lists and save backups.
    data: PathBuf,
    /// Mod whose sheet is open, and the last one opened (for the closing slide).
    pub open: Option<u64>,
    pub sheet: u64,
    pub files: Load<Vec<CatalogFile>>,
    pub status: (Tone, String),
    pub busy: bool,
    /// Install DefiladeSE as soon as its file list arrives.
    pub installing_se: bool,
    pub confirm: Option<Confirm>,
    pub scroll: f32,
    pub reset_scroll: bool,
    pub hero_art: Option<PathBuf>,
    pub logo_art: Option<PathBuf>,
    watch: Option<Watch>,
    ctx: egui::Context,
    tx: Sender<Event>,
    rx: Receiver<Event>,
}

impl App {
    pub fn new(config: Config, ctx: &egui::Context) -> Self {
        let (tx, rx) = mpsc::channel();
        // Tests must never touch the player's own saves and settings.
        let (game_data, data) = if cfg!(test) {
            let base = std::env::temp_dir().join(format!("dm-app-data-{}", std::process::id()));
            (base.join("game"), base.join("own"))
        } else {
            (toggle::game_data_dir(), PathBuf::from(store::data_dir()))
        };
        let mut app = Self {
            config,
            images: Images::new(ctx),
            tab: Tab::Catalogue,
            query: String::new(),
            category: None,
            sort: Sort::Downloads,
            catalog: Load::Waiting,
            shown: Vec::new(),
            installed: Vec::new(),
            updates: HashMap::new(),
            lists: lists::load(&data.join("lists.json")),
            list_name: String::new(),
            backups: Vec::new(),
            game_data,
            data,
            open: None,
            sheet: 0,
            files: Load::Waiting,
            status: (Tone::Idle, "Ready".into()),
            busy: false,
            installing_se: false,
            confirm: None,
            scroll: 0.0,
            reset_scroll: false,
            hero_art: paths::steam_art("library_hero.jpg"),
            logo_art: paths::steam_art("logo.png"),
            watch: None,
            ctx: ctx.clone(),
            tx,
            rx,
        };
        app.refresh_installed();
        app
    }

    pub fn say(&mut self, tone: Tone, message: impl Into<String>) {
        self.status = (tone, message.into());
    }

    /// Run `job` off the UI thread and deliver its event.
    fn spawn(&self, job: impl FnOnce() -> Event + Send + 'static) {
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        thread::spawn(move || {
            let _ = tx.send(job());
            ctx.request_repaint();
        });
    }

    pub fn load_catalog(&mut self) {
        self.catalog = Load::Waiting;
        self.spawn(|| Event::Catalog(catalog::load()));
        self.check_updates();
    }

    fn check_updates(&self) {
        if cfg!(test) {
            return;
        }
        let entries: Vec<RegistryEntry> = store::load_registry()
            .entries
            .into_iter()
            .filter(|e| e.mod_id != 0 && self.installed.iter().any(|i| i.folder == e.folder))
            .collect();
        self.spawn(move || {
            let newer = entries.into_iter().filter_map(|e| {
                let file = catalog::update(e.mod_id, e.file_id, &e.version).ok()??;
                Some((e.folder, file))
            });
            Event::Updates(newer.collect())
        });
    }

    pub fn install_update(&mut self, folder: &str) {
        let Some(item) = self.installed.iter().find(|i| i.folder == folder) else {
            return;
        };
        let Some(file) = self.updates.get(folder) else {
            return;
        };
        self.request_install(Target {
            mod_id: item.mod_id,
            mod_name: item.name.clone(),
            file_id: file.file_id,
            version: file.version.clone().unwrap_or_default(),
            path: None,
            replaces: Some(folder.to_string()),
        });
    }

    fn game_is_running(&self) -> bool {
        is_running(&Path::new(&self.config.game_root).join("Defilade.exe"))
    }

    /// Turn mods on and off. False, with the reason on screen, when refused.
    pub fn switch(&mut self, on: &[String], off: &[String]) -> bool {
        // The game writes this file too, and would undo the change.
        let result = if self.game_is_running() {
            Err("Close Defilade first, then try again.".to_string())
        } else {
            toggle::set(&toggle::config_file(&self.game_data), on, off)
        };
        self.refresh_installed();
        result.map_err(|why| self.say(Tone::Bad, why)).is_ok()
    }

    pub fn is_here(&self, m: &ListMod) -> bool {
        self.installed.iter().any(|i| in_list(i, m))
    }

    /// Save the mods that are on as a list, replacing the one with the same name.
    pub fn save_list(&mut self) {
        let name = self.list_name.trim().to_string();
        let mods = self.installed.iter().filter(|i| i.on);
        let list = ModList {
            name: name.clone(),
            mods: mods
                .map(|i| ListMod {
                    mod_id: i.mod_id,
                    folder: i.folder.clone(),
                    name: i.name.clone(),
                })
                .collect(),
        };
        self.lists.retain(|l| l.name != name);
        self.lists.push(list);
        self.list_name.clear();
        self.store_lists(format!("{name} is saved."));
    }

    fn store_lists(&mut self, done: String) {
        if lists::save(&self.data.join("lists.json"), &self.lists) {
            self.say(Tone::Good, done);
        } else {
            self.say(Tone::Bad, "Lists could not be saved next to the program.");
        }
    }

    pub fn paste_list(&mut self) {
        let text = arboard::Clipboard::new().and_then(|mut c| c.get_text());
        self.add_shared_list(&text.unwrap_or_default());
    }

    fn add_shared_list(&mut self, text: &str) {
        let Some(mut list) = lists::from_text(text) else {
            return self.say(
                Tone::Bad,
                "No Defilade mod link found. Copy the whole message first, then paste it here.",
            );
        };
        let base = list.name.clone();
        let mut n = 2;
        while self.lists.iter().any(|l| l.name == list.name) {
            list.name = format!("{base} ({n})");
            n += 1;
        }
        let done = format!("{} is added.", list.name);
        self.lists.push(list);
        self.store_lists(done);
    }

    /// Turn on the mods of a list, and every other one off.
    pub fn use_list(&mut self, index: usize) {
        let Some(list) = self.lists.get(index).cloned() else {
            return;
        };
        let (on, off): (Vec<_>, Vec<_>) = self
            .installed
            .iter()
            .filter(|i| i.folder != DEFILADE_SE_FOLDER)
            .partition(|i| list.mods.iter().any(|m| in_list(i, m)));
        let ids = |items: Vec<&Installed>| -> Vec<String> {
            items.into_iter().flat_map(|i| i.ids.clone()).collect()
        };
        let (on, off) = (ids(on), ids(off));
        if !self.switch(&on, &off) {
            return;
        }
        match list.mods.iter().filter(|m| !self.is_here(m)).count() {
            0 => self.say(Tone::Good, format!("{} is on.", list.name)),
            1 => self.say(Tone::Good, format!("{} is on. 1 mod is missing.", list.name)),
            n => self.say(Tone::Good, format!("{} is on. {n} mods are missing.", list.name)),
        }
    }

    pub fn delete_list(&mut self, index: usize) {
        if index < self.lists.len() {
            let name = self.lists.remove(index).name;
            self.store_lists(format!("{name} is deleted."));
        }
    }

    fn saves_dir(&self) -> PathBuf {
        self.data.join("saves")
    }

    pub fn restore_saves(&mut self, stamp: u64) {
        if self.game_is_running() {
            return self.say(Tone::Bad, "Close Defilade first, then try again.");
        }
        match saves::restore(&self.game_data, &self.saves_dir(), stamp) {
            Ok(()) => self.say(Tone::Good, "Your saves and settings are back."),
            Err(err) => self.say(
                Tone::Bad,
                format!("Not everything could be put back: {err}. Nothing is lost, see the other copies."),
            ),
        }
        self.backups = saves::list(&self.saves_dir());
    }

    pub fn save_config(&mut self) {
        if !store::save_config(&self.config) {
            self.say(Tone::Bad, "Settings could not be saved next to the manager.");
        }
    }

    pub fn game_ready(&self) -> bool {
        paths::is_game_root(&self.config.game_root)
    }

    pub fn watching(&self) -> bool {
        self.watch.is_some()
    }

    pub fn idle(&self) -> bool {
        !self.busy && !self.watching()
    }

    pub fn find(&self, mod_id: u64) -> Option<&CatalogMod> {
        match &self.catalog {
            Load::Ready(mods) => mods.iter().find(|m| m.mod_id == mod_id),
            _ => None,
        }
    }

    pub fn is_installed(&self, mod_id: u64) -> bool {
        mod_id != 0 && self.installed.iter().any(|i| i.mod_id == mod_id)
    }

    pub fn refresh_installed(&mut self) {
        let registry = store::load_registry();
        let off = toggle::disabled(&toggle::config_file(&self.game_data));
        let mods = Path::new(&self.config.game_root).join("mods");
        self.installed = install::list_installed(&self.config.game_root)
            .into_iter()
            .map(|(folder, name)| {
                let entry = registry.entries.iter().find(|e| e.folder == folder);
                let known = if folder == DEFILADE_SE_FOLDER {
                    DEFILADE_SE_ID
                } else {
                    0
                };
                let ids = match known {
                    0 => toggle::mod_ids(&mods.join(&folder)),
                    _ => Vec::new(),
                };
                Installed {
                    name: entry
                        .map(|e| e.name.clone())
                        .filter(|n| !n.is_empty())
                        .unwrap_or(name),
                    version: entry.map(|e| e.version.clone()).unwrap_or_default(),
                    mod_id: entry.map(|e| e.mod_id).filter(|id| *id != 0).unwrap_or(known),
                    on: ids.is_empty() || !ids.iter().all(|id| off.contains(id)),
                    ids,
                    folder,
                }
            })
            .collect();
    }

    /// Recompute the visible list. Call after any filter change.
    pub fn refilter(&mut self) {
        self.reset_scroll = true;
        let Load::Ready(mods) = &self.catalog else {
            self.shown.clear();
            return;
        };
        let mut shown: Vec<usize> = (0..mods.len())
            .filter(|&i| {
                self.category
                    .as_deref()
                    .is_none_or(|c| mods[i].category() == c)
                    && mods[i].matches(&self.query)
            })
            .collect();
        match self.sort {
            Sort::Downloads => shown.sort_by_key(|&i| std::cmp::Reverse(mods[i].downloads)),
            Sort::Likes => shown.sort_by_key(|&i| std::cmp::Reverse(mods[i].endorsements)),
            Sort::Size => shown.sort_by_key(|&i| std::cmp::Reverse(mods[i].bytes())),
            Sort::Updated => shown.sort_by(|&a, &b| mods[b].updated_at.cmp(&mods[a].updated_at)),
        }
        self.shown = shown;
    }

    pub fn go(&mut self, tab: Tab) {
        self.tab = tab;
        self.reset_scroll = true;
        match tab {
            Tab::Installed | Tab::Lists => self.refresh_installed(),
            Tab::Settings => self.backups = saves::list(&self.saves_dir()),
            Tab::Catalogue => {}
        }
    }

    pub fn open_mod(&mut self, mod_id: u64) {
        self.open = Some(mod_id);
        self.sheet = mod_id;
        self.files = Load::Waiting;
        self.spawn(move || Event::Files(mod_id, catalog::files(mod_id)));
    }

    pub fn install_defilade_se(&mut self) {
        self.installing_se = true;
        self.sheet = DEFILADE_SE_ID;
        self.files = Load::Waiting;
        self.say(Tone::Working, "Looking for DefiladeSE on Nexus");
        self.spawn(|| Event::Files(DEFILADE_SE_ID, catalog::files(DEFILADE_SE_ID)));
    }

    fn se_files_arrived(&mut self) {
        self.installing_se = false;
        let file = match &self.files {
            Load::Ready(files) => files.first().cloned(),
            Load::Failed(why) => {
                let why = why.clone();
                return self.say(Tone::Bad, why);
            }
            Load::Waiting => None,
        };
        let Some(file) = file else {
            return self.say(Tone::Bad, "Nexus lists no file for DefiladeSE. Try again later.");
        };
        self.request_install(Target {
            mod_id: DEFILADE_SE_ID,
            mod_name: "DefiladeSE".into(),
            file_id: file.file_id,
            version: file.version.unwrap_or_default(),
            path: None,
            replaces: None,
        });
    }

    pub fn finish_setup(&mut self) {
        self.config.setup_pending = false;
        self.go(Tab::Catalogue);
        self.save_config();
    }

    pub fn launch(&mut self) {
        if self.game_is_running() {
            return self.say(Tone::Idle, "Defilade is already running.");
        }
        self.busy = true;
        self.say(Tone::Working, "Copying your saves, then starting Defilade");
        let (root, from, to) = (
            self.config.game_root.clone(),
            self.game_data.clone(),
            self.saves_dir(),
        );
        self.spawn(move || {
            let copied = saves::backup(&from, &to).err().map(|e| e.to_string());
            Event::Launched(launch_game(&root).map(|()| copied))
        });
    }

    /// Install, asking first when it would replace a mod already there.
    pub fn request_install(&mut self, target: Target) {
        if !self.idle() {
            return;
        }
        if !self.game_ready() {
            self.open = None;
            self.go(Tab::Settings);
            self.say(Tone::Bad, "Choose your Defilade folder first.");
            return;
        }
        let folder = install::sanitize_folder(&target.mod_name);
        if self.game_is_running() {
            return self.say(Tone::Bad, "Close Defilade first, then try again.");
        }
        if self.is_installed(target.mod_id) || self.installed.iter().any(|i| i.folder == folder) {
            self.confirm = Some(Confirm::Overwrite(target));
        } else {
            self.start_install(target);
        }
    }

    pub fn start_install(&mut self, target: Target) {
        self.busy = true;
        let game_root = self.config.game_root.clone();
        if let Some(path) = target.path.clone() {
            self.say(Tone::Working, format!("Installing {}", target.mod_name));
            self.spawn(move || Event::Done(install_and_record(&game_root, &path, &target)));
            return;
        }
        self.say(Tone::Working, format!("Downloading {}", target.mod_name));
        let key = self.config.api_key.clone();
        self.spawn(move || {
            if key.trim().is_empty() {
                return Event::UseBrowser(target);
            }
            let link = match nexus::download_link(target.file_id, &key) {
                Ok(link) => link,
                // Refused, or no usable link: the website always works.
                Err(
                    NexusError::Http {
                        status: 401 | 403, ..
                    }
                    | NexusError::NoLink
                    | NexusError::Decode { .. },
                ) => return Event::UseBrowser(target),
                Err(err) => return Event::Done(Err(describe_nexus(&err))),
            };
            let dest = Path::new(&store::data_dir()).join(download_name(&link));
            if let Err(err) = nexus::download_to_file(&link, &dest) {
                return Event::Done(Err(format!("Download failed. {}", describe_nexus(&err))));
            }
            let result = install_and_record(&game_root, &dest, &target);
            let _ = std::fs::remove_file(&dest);
            Event::Done(result)
        });
    }

    pub fn install_from_disk(&mut self) {
        let picked = rfd::FileDialog::new()
            .add_filter("Defilade mod", &["zip", "pck"])
            .set_directory(watch::watch_folder(&self.config.watch_folder))
            .pick_file();
        let Some(path) = picked else { return };
        let name = path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        self.request_install(Target {
            mod_id: 0,
            mod_name: name,
            file_id: 0,
            version: String::new(),
            path: Some(path),
            replaces: None,
        });
    }

    fn start_watch(&mut self, target: Target) {
        let dir = watch::watch_folder(&self.config.watch_folder);
        if !dir.is_dir() {
            self.go(Tab::Settings);
            self.say(Tone::Bad, "Choose your downloads folder first.");
            return;
        }
        // Snapshot before opening the page so files already there are ignored.
        let baseline = watch::snapshot(&dir.to_string_lossy());
        self.say(
            Tone::Working,
            format!(
                "In your browser, click Slow download. {} installs itself when the file arrives.",
                target.mod_name
            ),
        );
        browse_to(&format!(
            "{}?tab=files&file_id={}",
            mod_page_url(target.mod_id),
            target.file_id
        ));
        self.watch = Some(Watch {
            target,
            dir,
            prev: baseline.clone(),
            baseline,
            attempts: 0,
            next: Instant::now() + WATCH_EVERY,
        });
    }

    pub fn cancel_watch(&mut self) {
        self.watch = None;
        self.say(Tone::Idle, "Stopped waiting for the download.");
    }

    pub fn tick(&mut self) {
        while let Ok(event) = self.rx.try_recv() {
            self.handle(event);
        }
        self.poll_watch();
    }

    fn handle(&mut self, event: Event) {
        match event {
            Event::Catalog(Ok((mods, saved_copy))) => {
                self.catalog = Load::Ready(mods);
                self.refilter();
                if saved_copy {
                    self.say(Tone::Bad, "Nexus is unreachable. Showing the last saved list.");
                }
            }
            Event::Catalog(Err(err)) => self.catalog = Load::Failed(describe_nexus(&err)),
            Event::Files(mod_id, result) if mod_id == self.sheet => {
                self.files = match result {
                    Ok(files) => Load::Ready(files),
                    Err(err) => Load::Failed(describe_nexus(&err)),
                };
                if self.installing_se {
                    self.se_files_arrived();
                }
            }
            Event::Files(..) => {}
            Event::UseBrowser(target) => {
                self.busy = false;
                self.start_watch(target);
            }
            Event::Done(result) => {
                self.busy = false;
                match result {
                    Ok(message) => self.say(Tone::Good, message),
                    Err(message) => self.say(Tone::Bad, message),
                }
                self.refresh_installed();
                self.check_updates();
            }
            Event::Updates(updates) => self.updates = updates,
            Event::Launched(result) => {
                self.busy = false;
                match result {
                    Ok(None) => self.say(Tone::Good, "Defilade is starting."),
                    Ok(Some(why)) => self.say(
                        Tone::Bad,
                        format!("Defilade is starting, but your saves were not copied: {why}"),
                    ),
                    Err(why) => self.say(Tone::Bad, why),
                }
            }
        }
    }

    fn poll_watch(&mut self) {
        let Some(watch) = &mut self.watch else { return };
        let now = Instant::now();
        if now < watch.next {
            self.ctx.request_repaint_after(watch.next - now);
            return;
        }
        watch.attempts += 1;
        watch.next = now + WATCH_EVERY;
        self.ctx.request_repaint_after(WATCH_EVERY);
        let snapshot = watch::snapshot(&watch.dir.to_string_lossy());
        let ready = watch::new_installable(&watch.baseline, &snapshot)
            .into_iter()
            .find(|f| {
                watch::stable(
                    watch::find_in_snapshot(&watch.prev, &f.name).as_ref(),
                    Some(f),
                )
            });
        watch.prev = snapshot;
        if let Some(file) = ready {
            let mut target = watch.target.clone();
            target.path = Some(watch.dir.join(file.name));
            self.watch = None;
            self.come_forward();
            self.start_install(target);
        } else if watch.attempts >= WATCH_LIMIT {
            self.watch = None;
            self.say(
                Tone::Bad,
                "No download arrived. Click Install again, or install the file from the Installed tab.",
            );
        }
    }

    /// Bring the window back over the browser: the download was picked up.
    fn come_forward(&self) {
        if self.ctx.input(|i| i.viewport().minimized == Some(true)) {
            self.ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        }
        self.ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
    }

    pub fn uninstall(&mut self, folder: &str, name: &str) {
        let registry = store::load_registry();
        let game_root_kind = folder == DEFILADE_SE_FOLDER
            || registry
                .entries
                .iter()
                .any(|e| e.folder == folder && e.kind == "game_root");
        let root = &self.config.game_root;
        if game_root_kind {
            if install::uninstall_game_root(root) {
                self.say(Tone::Good, format!("{name} removed, original game file restored."));
            } else {
                self.say(
                    Tone::Bad,
                    "Removed, but the original game file is missing. In Steam, verify the game files.",
                );
            }
        } else if install::uninstall_standard(root, folder) {
            self.say(Tone::Good, format!("{name} removed."));
        } else {
            self.say(
                Tone::Bad,
                format!("{name} could not be removed. Close Defilade and try again."),
            );
            self.refresh_installed();
            return;
        }
        let entries = registry
            .entries
            .into_iter()
            .filter(|e| e.folder != folder)
            .collect();
        let _ = store::save_registry(&Registry { entries });
        self.refresh_installed();
    }

    pub fn pick_folder(&mut self, downloads: bool) {
        let current = if downloads {
            watch::watch_folder(&self.config.watch_folder)
        } else {
            PathBuf::from(&self.config.game_root)
        };
        let mut dialog = rfd::FileDialog::new();
        if current.is_dir() {
            dialog = dialog.set_directory(&current);
        }
        let Some(dir) = dialog.pick_folder() else {
            return;
        };
        let dir = dir.to_string_lossy().into_owned();
        if downloads {
            self.config.watch_folder = dir;
        } else {
            self.config.game_root = dir;
            self.refresh_installed();
        }
        self.save_config();
    }
}

pub fn mod_page_url(mod_id: u64) -> String {
    format!(
        "https://www.nexusmods.com/{}/mods/{mod_id}",
        paths::GAME_DOMAIN
    )
}

pub fn browse_to(url: &str) {
    if !cfg!(test) {
        open_url(url);
    }
}

/// `download.<ext>` with the extension of the linked file, `.zip` by default.
fn download_name(link: &str) -> &'static str {
    let path = link.split(['?', '#']).next().unwrap_or(link);
    if path.to_ascii_lowercase().ends_with(".pck") {
        "download.pck"
    } else {
        "download.zip"
    }
}

fn in_list(item: &Installed, m: &ListMod) -> bool {
    match m.mod_id {
        0 => item.folder == m.folder,
        id => item.mod_id == id,
    }
}

fn install_and_record(game_root: &str, path: &Path, target: &Target) -> Result<String, String> {
    let kind = install::install_file(game_root, path, &target.mod_name)
        .map_err(|err| install::describe_install(&err))?;
    let (kind, folder) = match kind {
        install::InstallKind::Standard { folder } => ("standard", folder),
        install::InstallKind::GameRoot => ("game_root", DEFILADE_SE_FOLDER.to_string()),
    };
    let entry = RegistryEntry {
        mod_id: target.mod_id,
        name: target.mod_name.clone(),
        kind: kind.to_string(),
        folder: folder.clone(),
        version: target.version.clone(),
        file_id: target.file_id,
    };
    // Keyed by folder: files installed from disk all share mod id 0.
    let mut registry = store::load_registry();
    registry.entries.retain(|e| e.folder != folder);
    registry.entries.push(entry);
    // Some authors rename the folder in each version: two copies would clash.
    let old = target.replaces.as_ref().filter(|old| **old != folder);
    if let Some(old) = old.filter(|old| *old != DEFILADE_SE_FOLDER) {
        if install::uninstall_standard(game_root, old) {
            registry.entries.retain(|e| e.folder != *old);
        }
    }
    let _ = store::save_registry(&registry);
    Ok(format!("{} is installed.", target.mod_name))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("dm-app-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn browser_download_is_detected_and_installed() {
        let (game, downloads) = (temp("game"), temp("downloads"));
        std::fs::write(downloads.join("old.pck"), b"old").unwrap();
        let config = Config {
            game_root: game.to_string_lossy().into_owned(),
            watch_folder: downloads.to_string_lossy().into_owned(),
            ..Default::default()
        };
        let mut app = App::new(config, &egui::Context::default());
        // No API key: the install must fall back to the browser.
        app.start_install(Target {
            mod_id: 203,
            mod_name: "The Undead".into(),
            file_id: 7,
            version: "1.2".into(),
            path: None,
            replaces: None,
        });
        let deadline = Instant::now() + Duration::from_secs(10);
        while !app.watching() {
            app.tick();
            assert!(Instant::now() < deadline, "never started watching");
        }
        std::fs::write(downloads.join("undead.pck"), b"new").unwrap();
        while !app.is_installed(203) {
            if let Some(watch) = &mut app.watch {
                watch.next = Instant::now();
            }
            app.tick();
            assert!(Instant::now() < deadline, "{}", app.status.1);
        }
        assert!(game.join("mods/The_Undead/undead.pck").is_file());
        assert!(!game.join("mods/The_Undead/old.pck").exists());
        assert_eq!(app.installed[0].version, "1.2");

        app.uninstall("The_Undead", "The Undead");
        assert!(app.installed.is_empty());
        assert!(!game.join("mods/The_Undead").exists());
    }

    #[test]
    fn setup_installs_defilade_se_from_its_file_list() {
        let (game, downloads) = (temp("setup-game"), temp("setup-downloads"));
        std::fs::write(game.join("Defilade.exe"), b"").unwrap();
        let config = Config {
            game_root: game.to_string_lossy().into_owned(),
            watch_folder: downloads.to_string_lossy().into_owned(),
            ..Default::default()
        };
        let mut app = App::new(config, &egui::Context::default());
        app.sheet = DEFILADE_SE_ID;

        app.installing_se = true;
        app.handle(Event::Files(DEFILADE_SE_ID, Ok(Vec::new())));
        assert!(app.status.0 == Tone::Bad && !app.installing_se && app.idle());

        app.installing_se = true;
        let file = serde_json::from_value(serde_json::json!({"fileId": 7, "name": "SE"})).unwrap();
        app.handle(Event::Files(DEFILADE_SE_ID, Ok(vec![file])));
        // No key: it must end up waiting for the browser download.
        let deadline = Instant::now() + Duration::from_secs(10);
        while !app.watching() {
            app.tick();
            assert!(Instant::now() < deadline, "{}", app.status.1);
        }
        let target = &app.watch.as_ref().unwrap().target;
        assert_eq!((target.mod_id, target.file_id), (DEFILADE_SE_ID, 7));
    }

    #[test]
    fn lists_switch_mods_and_updates_replace_the_old_folder() {
        let (game, data) = (temp("lists-game"), temp("lists-data"));
        for folder in ["old_a", "b", "DefiladeSE"] {
            let dir = game.join("mods").join(folder);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("mod.json"), format!(r#"{{"id":"id_{folder}"}}"#)).unwrap();
        }
        let config = Config {
            game_root: game.to_string_lossy().into_owned(),
            ..Default::default()
        };
        let mut app = App::new(config, &egui::Context::default());
        app.game_data = data.join("game");
        app.data = data.join("own");
        app.lists.clear();
        app.refresh_installed();
        let on = |app: &App| -> Vec<String> {
            let on = app.installed.iter().filter(|i| i.on);
            on.map(|i| i.folder.clone()).collect()
        };
        assert!(app.switch(&[], &["id_b".into()]));
        assert_eq!(on(&app), ["DefiladeSE", "old_a"]);

        app.list_name = " Small ".into();
        app.save_list();
        assert_eq!((app.lists[0].name.as_str(), app.lists[0].mods.len()), ("Small", 2));
        assert!(app.switch(&["id_b".into()], &["id_old_a".into()]));
        app.use_list(0);
        assert_eq!(on(&app), ["DefiladeSE", "old_a"], "{}", app.status.1);

        app.add_shared_list("Small\nhttps://www.nexusmods.com/defilade/mods/987654");
        assert_eq!(app.lists[1].name, "Small (2)");
        assert!(!app.is_here(&app.lists[1].mods[0]));
        app.add_shared_list("no link");
        assert_eq!(app.lists.len(), 2);
        assert_eq!(lists::load(&app.data.join("lists.json")), app.lists);

        let file = data.join("new.pck");
        std::fs::write(&file, b"x").unwrap();
        let target = Target {
            mod_id: 0,
            mod_name: "new_a".into(),
            file_id: 0,
            version: "2".into(),
            path: None,
            replaces: Some("old_a".into()),
        };
        install_and_record(&app.config.game_root, &file, &target).unwrap();
        assert!(game.join("mods/new_a/new.pck").is_file());
        assert!(!game.join("mods/old_a").exists() && game.join("mods/b").exists());
        let _ = std::fs::remove_dir_all(&game);
        let _ = std::fs::remove_dir_all(&data);
    }

    #[test]
    fn each_sort_puts_the_right_mod_first() {
        let make = |id: u64, downloads: u64, likes: u64, updated: &str| {
            serde_json::from_value::<CatalogMod>(serde_json::json!({
                "modId": id, "name": "m", "downloads": downloads, "endorsements": likes,
                "fileSize": 100 - downloads,
                "updatedAt": updated
            }))
            .unwrap()
        };
        let mut app = App::new(Config::default(), &egui::Context::default());
        app.catalog = Load::Ready(vec![
            make(1, 90, 1, "2026-01-02"),
            make(2, 10, 8, "2026-01-03"),
            make(3, 20, 2, "2026-01-04"),
            make(4, 30, 3, "2026-01-09"),
        ]);
        for (sort, best) in [
            (Sort::Downloads, 0),
            (Sort::Likes, 1),
            (Sort::Size, 1),
            (Sort::Updated, 3),
        ] {
            app.sort = sort;
            app.refilter();
            assert_eq!(app.shown[0], best);
        }
    }

    #[test]
    fn download_name_keeps_the_archive_type() {
        assert_eq!(download_name("https://x/y/Mod.PCK?md5=a.zip"), "download.pck");
        assert_eq!(download_name("https://x/y/mod.zip?k=1"), "download.zip");
    }
}
