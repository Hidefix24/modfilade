use std::path::Path;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use dm_core::install::{self, DEFILADE_SE_FOLDER};
use dm_core::launch::{launch_game, open_url};
use dm_core::nexus::{self, describe_nexus, ModFileVersion, NexusError, SearchMod};
use dm_core::paths;
use dm_core::store::{self, Config, RegistryEntry};
use dm_core::watch::{self, WatchFile};
use eframe::egui;

use crate::{theme, widgets};

#[derive(Clone, Debug)]
pub struct InstalledItem {
    pub name: String,
    pub folder: String,
}

enum Event {
    Search {
        generation: u64,
        query: String,
        result: Result<Vec<SearchMod>, NexusError>,
    },
    Detail {
        mod_id: u64,
        name: String,
        result: Result<nexus::ModDetailData, NexusError>,
    },
    Versions {
        file_id: u64,
        name: String,
        result: Result<Vec<ModFileVersion>, NexusError>,
    },
    Install {
        status: String,
    },
}

#[derive(Clone)]
enum Confirm {
    Uninstall { folder: String },
    InstallVersion {
        version: ModFileVersion,
        mod_id: u64,
        mod_name: String,
    },
    InstallFile {
        path: String,
        mod_id: u64,
        mod_name: String,
    },
}

#[derive(Clone, Copy)]
enum InstallStyle {
    Version,
    Import,
    Auto,
}

enum Action {
    Details(u64, String),
    OpenPage,
    Watch,
    Versions(u64, String),
    InstallVersion(ModFileVersion, u64, String),
    Import(String, u64, String),
    BrowseGame,
    BrowseWatch,
}

pub struct App {
    pub api_key: String,
    pub game_root: String,
    pub watch_folder: String,
    pub search: String,
    pub results: Vec<SearchMod>,
    pub files: Vec<ModFileVersion>,
    pub versions: Vec<ModFileVersion>,
    pub installed: Vec<InstalledItem>,
    pub selected_mod_id: u64,
    pub selected_mod_name: String,
    pub watch_baseline: Vec<WatchFile>,
    pub watch_prev: Vec<WatchFile>,
    pub status: String,
    pub busy: bool,
    pub generation: u64,
    pub watching: bool,

    watch_attempts: u32,
    watch_mod_id: u64,
    watch_mod_name: String,
    watch_next: Option<Instant>,
    import_path: String,
    debounce_at: Option<Instant>,
    pending_search: Option<(String, u64)>,
    confirm: Option<Confirm>,
    tx: Sender<Event>,
    rx: Receiver<Event>,
}

impl App {
    pub fn from_config(config: Config) -> Self {
        let (tx, rx) = mpsc::channel();
        let mut app = Self {
            api_key: config.api_key,
            game_root: config.game_root,
            watch_folder: config.watch_folder,
            search: String::new(),
            results: Vec::new(),
            files: Vec::new(),
            versions: Vec::new(),
            installed: Vec::new(),
            selected_mod_id: 0,
            selected_mod_name: String::new(),
            watch_baseline: Vec::new(),
            watch_prev: Vec::new(),
            status: "Welcome. Set your Nexus API key, then search for a mod.".to_string(),
            busy: false,
            generation: 0,
            watching: false,
            watch_attempts: 0,
            watch_mod_id: 0,
            watch_mod_name: String::new(),
            watch_next: None,
            import_path: String::new(),
            debounce_at: None,
            pending_search: None,
            confirm: None,
            tx,
            rx,
        };
        app.refresh_installed();
        app
    }

    fn save_config(&self) {
        let _ = store::save_config(&Config {
            api_key: self.api_key.clone(),
            game_root: self.game_root.clone(),
            watch_folder: self.watch_folder.clone(),
        });
    }

    fn refresh_installed(&mut self) {
        let mods = Path::new(&self.game_root).join("mods");
        let Ok(listing) = std::fs::read_dir(mods) else {
            self.installed.clear();
            return;
        };
        let mut installed: Vec<InstalledItem> = listing
            .flatten()
            .filter(|entry| entry.metadata().map(|m| m.is_dir()).unwrap_or(false))
            .map(|entry| {
                let name = entry.file_name().to_string_lossy().into_owned();
                InstalledItem {
                    name: name.clone(),
                    folder: name,
                }
            })
            .collect();
        installed.sort_by(|a, b| a.folder.cmp(&b.folder));
        self.installed = installed;
    }

    fn needs_overwrite(&self, mod_id: u64, mod_name: &str) -> bool {
        let folder = install::sanitize_folder(mod_name);
        if self.installed.iter().any(|i| i.folder == folder) {
            return true;
        }
        let reg = store::load_registry();
        mod_id != 0 && reg.entries.iter().any(|e| e.mod_id == mod_id)
    }

    fn start_search(&mut self, query: String, generation: u64) {
        self.busy = true;
        self.status = "Searching Nexus...".to_string();
        let tx = self.tx.clone();
        let key = self.api_key.clone();
        thread::spawn(move || {
            let result = nexus::search(&query, &key);
            let _ = tx.send(Event::Search {
                generation,
                query,
                result,
            });
        });
    }

    fn tick_debounce(&mut self, ctx: &egui::Context) {
        let Some(deadline) = self.debounce_at else {
            return;
        };
        let now = Instant::now();
        if now >= deadline {
            self.debounce_at = None;
            if let Some((query, generation)) = self.pending_search.take() {
                if generation == self.generation && query.chars().count() >= 3 {
                    self.start_search(query, generation);
                }
            }
        } else {
            ctx.request_repaint_after(deadline - now);
        }
    }

    fn poll_events(&mut self) {
        while let Ok(event) = self.rx.try_recv() {
            match event {
                Event::Search {
                    generation,
                    query,
                    result,
                } => {
                    if generation != self.generation {
                        continue;
                    }
                    self.busy = false;
                    match result {
                        Ok(results) => {
                            self.status = format!("{} result(s) for \"{}\".", results.len(), query);
                            self.results = results;
                        }
                        Err(err) => self.status = describe_nexus(&err),
                    }
                }
                Event::Detail {
                    mod_id,
                    name,
                    result,
                } => {
                    if mod_id != self.selected_mod_id {
                        continue;
                    }
                    self.busy = false;
                    match result {
                        Ok(detail) => {
                            self.files = vec![ModFileVersion {
                                id: parse_id(&detail.main_file_version.id),
                                game_scoped_id: parse_id(&detail.main_file_version.game_scoped_id),
                                version: detail.version.clone(),
                                file_name: "main file".to_string(),
                                file_size: 0,
                                is_primary: true,
                            }];
                            self.status = format!(
                                "Primary file for {name}: game_scoped_id {}.",
                                detail.main_file_version.game_scoped_id
                            );
                        }
                        Err(err) => self.status = describe_nexus(&err),
                    }
                }
                Event::Versions {
                    file_id,
                    name,
                    result,
                } => {
                    let _ = file_id;
                    self.busy = false;
                    match result {
                        Ok(versions) => {
                            self.status = format!("{} version(s) for {name}.", versions.len());
                            self.versions = versions;
                        }
                        Err(_) => {
                            self.status = "Versions list unavailable (Nexus). Use the primary file below, or open the Nexus page and import.".to_string();
                        }
                    }
                }
                Event::Install { status } => {
                    self.busy = false;
                    self.status = status;
                    self.refresh_installed();
                }
            }
        }
    }

    fn start_select_mod(&mut self, mod_id: u64, name: String) {
        self.selected_mod_id = mod_id;
        self.selected_mod_name = name.clone();
        self.files.clear();
        self.versions.clear();
        self.busy = true;
        self.status = format!("Loading details for {name}...");
        let tx = self.tx.clone();
        let key = self.api_key.clone();
        thread::spawn(move || {
            let result = nexus::mod_detail(mod_id, &key);
            let _ = tx.send(Event::Detail {
                mod_id,
                name,
                result,
            });
        });
    }

    fn start_versions(&mut self, file_id: u64, name: String) {
        self.busy = true;
        self.status = "Loading versions...".to_string();
        let tx = self.tx.clone();
        let key = self.api_key.clone();
        thread::spawn(move || {
            let result = nexus::file_versions(file_id, &key);
            let _ = tx.send(Event::Versions {
                file_id,
                name,
                result,
            });
        });
    }

    fn start_install_version(&mut self, version: ModFileVersion, mod_id: u64, mod_name: String) {
        self.busy = true;
        self.status = format!("Downloading {}...", version.file_name);
        let tx = self.tx.clone();
        let key = self.api_key.clone();
        let game_root = self.game_root.clone();
        thread::spawn(move || {
            let link = match nexus::download_link(version.game_scoped_id, &key) {
                Ok(link) => link,
                Err(err) => {
                    let _ = tx.send(Event::Install {
                        status: describe_nexus(&err),
                    });
                    return;
                }
            };
            let dest = Path::new(&store::data_dir()).join("download.zip");
            if let Err(err) = nexus::download_to_file(&link, &dest) {
                let _ = tx.send(Event::Install {
                    status: format!("Download failed: {}", describe_nexus(&err)),
                });
                return;
            }
            let status = install_collect(
                &game_root,
                &dest,
                &mod_name,
                mod_id,
                &version.version,
                InstallStyle::Version,
            );
            let _ = tx.send(Event::Install { status });
        });
    }

    fn start_install_file(&mut self, path: String, mod_id: u64, mod_name: String) {
        self.busy = true;
        self.status = format!("Installing {mod_name}...");
        let tx = self.tx.clone();
        let game_root = self.game_root.clone();
        thread::spawn(move || {
            let status = install_collect(
                &game_root,
                Path::new(&path),
                &mod_name,
                mod_id,
                "",
                InstallStyle::Import,
            );
            let _ = tx.send(Event::Install { status });
        });
    }

    fn start_watch(&mut self, ctx: &egui::Context) {
        let mod_id = self.selected_mod_id;
        let mod_name = self.selected_mod_name.clone();
        let dir = watch::watch_folder(&self.watch_folder);
        if dir.as_os_str().is_empty() {
            self.status =
                "No watch folder: set one above (usually your Downloads folder).".to_string();
            return;
        }
        // Snapshot before opening the page so pre-existing files are ignored.
        let baseline = watch::snapshot(&dir.to_string_lossy());
        self.watching = true;
        self.watch_baseline = baseline.clone();
        self.watch_prev = baseline;
        self.watch_attempts = 0;
        self.watch_mod_id = mod_id;
        self.watch_mod_name = mod_name.clone();
        self.watch_next = Some(Instant::now() + Duration::from_secs(2));
        self.status = format!(
            "Watching {}. Download the file on Nexus and it will be installed automatically.",
            dir.display()
        );
        open_url(&mod_page_url(mod_id));
        ctx.request_repaint_after(Duration::from_secs(2));
        let _ = mod_name;
    }

    fn poll_watch(&mut self, ctx: &egui::Context) {
        if !self.watching {
            return;
        }
        let Some(due) = self.watch_next else {
            return;
        };
        let now = Instant::now();
        if now < due {
            ctx.request_repaint_after(due - now);
            return;
        }
        self.watch_attempts += 1;
        if self.watch_attempts > 60 {
            self.watching = false;
            self.watch_next = None;
            self.status = "Still waiting: no new download appeared in the watch folder.".to_string();
            return;
        }
        let dir = watch::watch_folder(&self.watch_folder);
        if dir.as_os_str().is_empty() {
            self.watching = false;
            self.watch_next = None;
            self.status =
                "No watch folder: set one above (usually your Downloads folder).".to_string();
            return;
        }
        let dir_text = dir.to_string_lossy().into_owned();
        let snapshot = watch::snapshot(&dir_text);
        for candidate in watch::new_installable(&self.watch_baseline, &snapshot) {
            let prev = watch::find_in_snapshot(&self.watch_prev, &candidate.name);
            if watch::stable(prev.as_ref(), Some(&candidate)) {
                self.watching = false;
                self.watch_next = None;
                self.busy = true;
                self.status = format!(
                    "Found {} - installing {}...",
                    candidate.name, self.watch_mod_name
                );
                let tx = self.tx.clone();
                let game_root = self.game_root.clone();
                let path = dir.join(&candidate.name);
                let mod_id = self.watch_mod_id;
                let mod_name = self.watch_mod_name.clone();
                thread::spawn(move || {
                    let status = install_collect(
                        &game_root,
                        &path,
                        &mod_name,
                        mod_id,
                        "",
                        InstallStyle::Auto,
                    );
                    let _ = tx.send(Event::Install { status });
                });
                return;
            }
        }
        self.watch_prev = snapshot;
        self.watch_next = Some(Instant::now() + Duration::from_secs(2));
        ctx.request_repaint_after(Duration::from_secs(2));
    }

    fn do_uninstall(&mut self, folder: String) {
        let mut reg = store::load_registry();
        let entry = reg
            .entries
            .iter()
            .find(|e| e.folder == folder)
            .cloned();
        let is_game_root =
            entry.as_ref().map(|e| e.kind == "game_root").unwrap_or(false)
                || folder == DEFILADE_SE_FOLDER;
        if is_game_root {
            if install::uninstall_game_root(&self.game_root) {
                self.status = "DefiladeSE removed and original DLL restored.".to_string();
            } else {
                self.status =
                    "DefiladeSE folder removed; run Steam file-integrity check to restore the DLL."
                        .to_string();
            }
        } else if install::uninstall_standard(&self.game_root, &folder) {
            self.status = format!("Uninstalled {folder}.");
        } else {
            self.status = format!("Could not uninstall {folder}.");
        }
        if let Some(entry) = entry {
            reg = store::remove_entry(reg, entry.mod_id);
        } else {
            let ids: Vec<u64> = reg
                .entries
                .iter()
                .filter(|e| e.folder == folder)
                .map(|e| e.mod_id)
                .collect();
            for id in ids {
                reg = store::remove_entry(reg, id);
            }
        }
        let _ = store::save_registry(&reg);
        self.refresh_installed();
    }

    fn browse(&mut self, watch_folder: bool) {
        let current = if watch_folder {
            self.watch_folder.clone()
        } else {
            self.game_root.clone()
        };
        let mut dialog = rfd::FileDialog::new();
        if !current.is_empty() && Path::new(&current).is_dir() {
            dialog = dialog.set_directory(&current);
        }
        let Some(dir) = dialog.pick_folder() else {
            return;
        };
        let text = dir.to_string_lossy().into_owned();
        if watch_folder {
            self.watch_folder = text;
            self.status = "Watch folder updated.".to_string();
        } else {
            self.game_root = text;
            self.status = "Game folder updated.".to_string();
        }
        self.save_config();
        self.refresh_installed();
    }

    fn apply_action(&mut self, action: Action, ctx: &egui::Context) {
        match action {
            Action::Details(id, name) => self.start_select_mod(id, name),
            Action::OpenPage => {
                open_url(&mod_page_url(self.selected_mod_id));
                self.status =
                    "Opened Nexus page. Download the file, then use Import.".to_string();
            }
            Action::Watch => self.start_watch(ctx),
            Action::Versions(id, name) => self.start_versions(id, name),
            Action::InstallVersion(version, mod_id, mod_name) => {
                if !self.busy && !self.watching {
                    if self.needs_overwrite(mod_id, &mod_name) {
                        self.confirm = Some(Confirm::InstallVersion {
                            version,
                            mod_id,
                            mod_name,
                        });
                    } else {
                        self.start_install_version(version, mod_id, mod_name);
                    }
                }
            }
            Action::Import(path, mod_id, mod_name) => {
                let path = path.trim().to_string();
                if path.is_empty() {
                    return;
                }
                self.import_path.clear();
                if self.needs_overwrite(mod_id, &mod_name) {
                    self.confirm = Some(Confirm::InstallFile {
                        path,
                        mod_id,
                        mod_name,
                    });
                } else {
                    self.start_install_file(path, mod_id, mod_name);
                }
            }
            Action::BrowseGame => self.browse(false),
            Action::BrowseWatch => self.browse(true),
        }
    }

    fn header(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        egui::Frame::NONE
            .fill(theme::PANEL)
            .stroke(egui::Stroke::new(1.0, theme::LINE))
            .corner_radius(egui::CornerRadius::same(3))
            .inner_margin(egui::Margin::same(12))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("DEFILADE — MOD MANAGER")
                            .color(theme::TEXT)
                            .strong()
                            .size(13.0),
                    );
                    let (chip, color) = if self.watching {
                        ("· WATCHING DOWNLOADS", theme::OLIVE)
                    } else if self.busy {
                        ("· WORKING", theme::OLIVE)
                    } else {
                        ("· READY", theme::MUTED)
                    };
                    ui.label(egui::RichText::new(chip).color(color).size(11.5));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let enabled = !self.busy && !self.watching;
                        let mut clicked = false;
                        ui.add_enabled_ui(enabled, |ui| {
                            clicked = widgets::primary_button(ui, "LAUNCH DEFILADE").clicked();
                        });
                        if clicked {
                            match launch_game(&self.game_root) {
                                Ok(()) => self.status = "Launching Defilade...".to_string(),
                                Err(err) => self.status = err,
                            }
                        }
                    });
                });
                let width = ui.available_width();
                widgets::header_sweep(ui, width);
                let _ = ctx;
            });
    }

    fn left_column(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let mut action: Option<Action> = None;
        ui.spacing_mut().item_spacing = egui::vec2(0.0, theme::SPACE_2);

        widgets::panel(ui, "CONNECTION", |ui| {
            ui.horizontal(|ui| {
                let w = (ui.available_width() - theme::SPACE_2) / 2.0;
                ui.allocate_ui_with_layout(
                    egui::vec2(w, 0.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.set_width(w);
                        if widgets::text_field(ui, "Nexus API key", &mut self.api_key).changed() {
                            self.status = "API key saved locally.".to_string();
                            self.save_config();
                        }
                    },
                );
                ui.allocate_ui_with_layout(
                    egui::vec2(w, 0.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.set_width(w);
                        if widgets::text_field(ui, "Game folder", &mut self.game_root).changed() {
                            self.status = "Game folder updated.".to_string();
                            self.save_config();
                            self.refresh_installed();
                        }
                    },
                );
            });
            ui.add_space(theme::SPACE_2);
            ui.horizontal(|ui| {
                if widgets::neutral_button(ui, "BROWSE GAME FOLDER").clicked() {
                    action = Some(Action::BrowseGame);
                }
                if widgets::neutral_button(ui, "BROWSE DOWNLOADS").clicked() {
                    action = Some(Action::BrowseWatch);
                }
            });
            ui.add_space(theme::SPACE_2);
            if widgets::text_field(ui, "Watch folder (Downloads)", &mut self.watch_folder).changed() {
                self.status = "Watch folder updated.".to_string();
                self.save_config();
            }
            if self.api_key.is_empty() {
                ui.add_space(theme::SPACE_2);
                amber_hint(
                    ui,
                    "NO API KEY YET",
                    "Search works without a key, but downloads need one. Get it free on Nexus under your account: API access.",
                );
            }
        });
        ui.add_space(theme::SPACE_3);

        widgets::panel(ui, "SEARCH MODS", |ui| {
            ui.label(
                egui::RichText::new("Type at least 3 letters")
                    .color(theme::MUTED)
                    .size(11.5),
            );
            let response = widgets::text_field(ui, "Search mods (3+ letters)", &mut self.search);
            if response.changed() {
                self.generation += 1;
                let len = self.search.chars().count();
                if len >= 3 {
                    self.pending_search = Some((self.search.clone(), self.generation));
                    let deadline = Instant::now() + Duration::from_millis(350);
                    self.debounce_at = Some(deadline);
                    ctx.request_repaint_after(Duration::from_millis(350));
                } else {
                    self.results.clear();
                    self.pending_search = None;
                    self.debounce_at = None;
                }
            }
            if self.busy {
                ui.label(
                    egui::RichText::new("SEARCHING NEXUS...")
                        .color(theme::OLIVE)
                        .size(11.5),
                );
            }
            if self.results.is_empty() && self.search.chars().count() >= 3 && !self.busy {
                ui.label(
                    egui::RichText::new("No results yet.")
                        .color(theme::MUTED)
                        .size(11.5),
                );
            }
            let results = self.results.clone();
            egui::ScrollArea::vertical()
                .id_salt("results_scroll")
                .max_height(170.0)
                .show(ui, |ui| {
                    for r in &results {
                        let id = parse_id(&r.game_scoped_id);
                        let name = r.name.clone();
                        widgets::fade_in(ui, &format!("result-{}", r.id), |ui| {
                            card(ui, |ui| {
                                ui.label(
                                    egui::RichText::new(format!("{}  (v{})", r.name, r.version))
                                        .color(theme::TEXT)
                                        .size(12.5),
                                );
                                ui.label(
                                    egui::RichText::new(format!(
                                        "by {} · {}",
                                        r.author.name, r.category.name
                                    ))
                                    .color(theme::MUTED)
                                    .size(11.5),
                                );
                                ui.label(
                                    egui::RichText::new(format!("{} downloads", r.downloads))
                                        .color(theme::MUTED)
                                        .size(12.5),
                                );
                                ui.horizontal(|ui| {
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            ui.add_enabled_ui(!self.busy, |ui| {
                                                if widgets::primary_button(ui, "DETAILS").clicked() {
                                                    action = Some(Action::Details(id, name.clone()));
                                                }
                                            });
                                        },
                                    );
                                });
                            });
                        });
                        ui.add_space(theme::SPACE_2);
                    }
                });
        });
        ui.add_space(theme::SPACE_3);

        if !self.selected_mod_name.is_empty() {
            let mod_id = self.selected_mod_id;
            let mod_name = self.selected_mod_name.clone();
            widgets::panel(ui, &format!("FILES — {}", self.selected_mod_name), |ui| {
                ui.label(
                    egui::RichText::new(
                        "Download is free-account blocked (403). Open the Nexus page, download the file, then import it below.",
                    )
                    .color(theme::MUTED)
                    .size(11.5),
                );
                ui.horizontal(|ui| {
                    if widgets::neutral_button(ui, "OPEN NEXUS PAGE").clicked() {
                        action = Some(Action::OpenPage);
                    }
                    ui.add_enabled_ui(!self.busy && !self.watching, |ui| {
                        if widgets::primary_button(ui, "DOWNLOAD & AUTO-INSTALL").clicked() {
                            action = Some(Action::Watch);
                        }
                    });
                });
                let import_resp = widgets::text_field(
                    ui,
                    "Path to downloaded .zip or .pck",
                    &mut self.import_path,
                );
                let enter = import_resp.lost_focus()
                    && ui.input(|i| i.key_pressed(egui::Key::Enter));
                let mut import_clicked = false;
                ui.horizontal(|ui| {
                    import_clicked = widgets::neutral_button(ui, "IMPORT & INSTALL").clicked();
                });
                if (import_clicked || enter) && !self.busy {
                    action = Some(Action::Import(
                        self.import_path.clone(),
                        mod_id,
                        mod_name.clone(),
                    ));
                }
                if self.files.is_empty() {
                    ui.label(
                        egui::RichText::new("Loading...")
                            .color(theme::MUTED)
                            .size(11.5),
                    );
                }
                let files = self.files.clone();
                egui::ScrollArea::vertical()
                    .id_salt("files_scroll")
                    .max_height(150.0)
                    .show(ui, |ui| {
                        for f in &files {
                            let fid = f.id;
                            let fname = f.file_name.clone();
                            widgets::fade_in(ui, &format!("file-{}", f.id), |ui| {
                                card(ui, |ui| {
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "v{} — {}",
                                            f.version, f.file_name
                                        ))
                                        .color(theme::TEXT)
                                        .size(12.5),
                                    );
                                    ui.label(
                                        egui::RichText::new(format!("{} bytes", f.file_size))
                                            .color(theme::MUTED)
                                            .size(12.5),
                                    );
                                    ui.horizontal(|ui| {
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                ui.add_enabled_ui(!self.busy, |ui| {
                                                    if widgets::primary_button(ui, "VERSIONS")
                                                        .clicked()
                                                    {
                                                        action = Some(Action::Versions(
                                                            fid,
                                                            fname.clone(),
                                                        ));
                                                    }
                                                });
                                            },
                                        );
                                    });
                                });
                            });
                            ui.add_space(theme::SPACE_2);
                        }
                    });
            });
            ui.add_space(theme::SPACE_3);
        }

        if !self.versions.is_empty() {
            let mod_id = self.selected_mod_id;
            let mod_name = self.selected_mod_name.clone();
            widgets::panel(ui, "VERSIONS", |ui| {
                ui.label(
                    egui::RichText::new("Pick one to install")
                        .color(theme::MUTED)
                        .size(11.5),
                );
                let versions = self.versions.clone();
                egui::ScrollArea::vertical()
                    .id_salt("versions_scroll")
                    .max_height(150.0)
                    .show(ui, |ui| {
                        for ver in &versions {
                            let version = ver.clone();
                            widgets::fade_in(ui, &format!("version-{}", ver.id), |ui| {
                                card(ui, |ui| {
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "v{} — {}",
                                            ver.version, ver.file_name
                                        ))
                                        .color(theme::TEXT)
                                        .size(12.5),
                                    );
                                    ui.label(
                                        egui::RichText::new(format!("{} bytes", ver.file_size))
                                            .color(theme::MUTED)
                                            .size(12.5),
                                    );
                                    ui.horizontal(|ui| {
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                ui.add_enabled_ui(!self.busy && !self.watching, |ui| {
                                                    if widgets::primary_button(ui, "INSTALL")
                                                        .clicked()
                                                    {
                                                        action = Some(Action::InstallVersion(
                                                            version.clone(),
                                                            mod_id,
                                                            mod_name.clone(),
                                                        ));
                                                    }
                                                });
                                            },
                                        );
                                    });
                                });
                            });
                            ui.add_space(theme::SPACE_2);
                        }
                    });
            });
            ui.add_space(theme::SPACE_3);
        }

        if let Some(action) = action {
            self.apply_action(action, ctx);
        }
    }

    fn right_column(&mut self, ui: &mut egui::Ui) {
        let mut confirm_uninstall: Option<String> = None;
        let mut refresh = false;
        ui.spacing_mut().item_spacing = egui::vec2(0.0, theme::SPACE_2);

        widgets::panel(ui, "INSTALLED MODS", |ui| {
            ui.label(
                egui::RichText::new("Folders found in mods/")
                    .color(theme::MUTED)
                    .size(11.5),
            );
            if self.installed.is_empty() {
                ui.label(
                    egui::RichText::new(
                        "Nothing installed yet. Search and install a mod on the left.",
                    )
                    .color(theme::MUTED)
                    .size(11.5),
                );
            }
            let installed = self.installed.clone();
            egui::ScrollArea::vertical()
                .id_salt("installed_scroll")
                .max_height(200.0)
                .show(ui, |ui| {
                    for item in &installed {
                        let folder = item.folder.clone();
                        widgets::fade_in(ui, &format!("installed-{}", item.folder), |ui| {
                            card(ui, |ui| {
                                ui.label(
                                    egui::RichText::new(&item.name)
                                        .color(theme::TEXT)
                                        .size(12.5),
                                );
                                ui.horizontal(|ui| {
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if widgets::danger_button(ui, "UNINSTALL").clicked() {
                                                confirm_uninstall = Some(folder.clone());
                                            }
                                        },
                                    );
                                });
                            });
                        });
                        ui.add_space(theme::SPACE_2);
                    }
                });
            ui.horizontal(|ui| {
                if widgets::neutral_button(ui, "REFRESH INSTALLED").clicked() {
                    refresh = true;
                }
            });
        });
        if refresh {
            self.refresh_installed();
        }
        if let Some(folder) = confirm_uninstall {
            self.confirm = Some(Confirm::Uninstall { folder });
        }
        ui.add_space(theme::SPACE_3);

        if !self.status.is_empty() {
            widgets::panel(ui, "STATUS", |ui| {
                ui.label(
                    egui::RichText::new(&self.status)
                        .color(theme::MUTED)
                        .size(12.5),
                );
            });
            ui.add_space(theme::SPACE_3);
        }

        if self.watching {
            amber_hint(
                ui,
                "WATCHING DOWNLOADS",
                "Download the file on Nexus. The manager will detect it and install it automatically.",
            );
        }
    }

    fn confirm_dialog(&mut self, ctx: &egui::Context) {
        let Some(confirm) = self.confirm.clone() else {
            return;
        };
        let (title, message, confirm_label) = match &confirm {
            Confirm::Uninstall { folder } => (
                "Uninstall mod",
                format!("Remove \"{folder}\" from the game's mods folder?"),
                "UNINSTALL",
            ),
            Confirm::InstallVersion { mod_name, .. } => (
                "Overwrite mod",
                format!("\"{mod_name}\" is already installed. Overwrite it?"),
                "OVERWRITE",
            ),
            Confirm::InstallFile { mod_name, .. } => (
                "Overwrite mod",
                format!("\"{mod_name}\" is already installed. Overwrite it?"),
                "OVERWRITE",
            ),
        };
        let mut decision: Option<bool> = None;
        egui::Window::new(title)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_min_width(320.0);
                ui.label(egui::RichText::new(message).color(theme::TEXT));
                ui.add_space(theme::SPACE_3);
                ui.horizontal(|ui| {
                    if widgets::neutral_button(ui, "CANCEL").clicked() {
                        decision = Some(false);
                    }
                    let primary = matches!(confirm, Confirm::Uninstall { .. });
                    if primary {
                        if widgets::danger_button(ui, confirm_label).clicked() {
                            decision = Some(true);
                        }
                    } else if widgets::primary_button(ui, confirm_label).clicked() {
                        decision = Some(true);
                    }
                });
            });
        match decision {
            Some(true) => {
                self.confirm = None;
                match confirm {
                    Confirm::Uninstall { folder } => self.do_uninstall(folder),
                    Confirm::InstallVersion {
                        version,
                        mod_id,
                        mod_name,
                    } => self.start_install_version(version, mod_id, mod_name),
                    Confirm::InstallFile {
                        path,
                        mod_id,
                        mod_name,
                    } => self.start_install_file(path, mod_id, mod_name),
                }
            }
            Some(false) => self.confirm = None,
            None => {}
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.poll_events();
        self.tick_debounce(&ctx);
        self.poll_watch(&ctx);
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                widgets::backdrop(ui);
                egui::Frame::NONE
                    .inner_margin(egui::Margin::same(16))
                    .show(ui, |ui| {
                        self.header(ui, &ctx);
                        ui.add_space(theme::SPACE_3);
                        ui.horizontal_top(|ui| {
                            let right_w = 340.0;
                            let left_w =
                                (ui.available_width() - right_w - theme::SPACE_4).max(280.0);
                            ui.allocate_ui_with_layout(
                                egui::vec2(left_w, ui.available_height()),
                                egui::Layout::top_down(egui::Align::Min),
                                |ui| {
                                    ui.set_width(left_w);
                                    egui::ScrollArea::vertical()
                                        .id_salt("left_scroll")
                                        .auto_shrink([false, false])
                                        .show(ui, |ui| {
                                            self.left_column(ui, &ctx);
                                        });
                                },
                            );
                            ui.add_space(theme::SPACE_4);
                            ui.allocate_ui_with_layout(
                                egui::vec2(right_w, ui.available_height()),
                                egui::Layout::top_down(egui::Align::Min),
                                |ui| {
                                    ui.set_width(right_w);
                                    self.right_column(ui);
                                },
                            );
                        });
                    });
            });
        self.confirm_dialog(&ctx);
    }
}

fn parse_id(text: &str) -> u64 {
    text.parse::<u64>().unwrap_or(0)
}

fn mod_page_url(mod_id: u64) -> String {
    format!(
        "https://www.nexusmods.com/games/{}/mods/{}",
        paths::GAME_DOMAIN,
        mod_id
    )
}

fn install_collect(
    game_root: &str,
    path: impl AsRef<Path>,
    mod_name: &str,
    mod_id: u64,
    version: &str,
    style: InstallStyle,
) -> String {
    match install::install_file(game_root, path, mod_name) {
        Ok(kind) => {
            let (kind_name, folder) = match kind {
                install::InstallKind::Standard { folder } => ("standard", folder),
                install::InstallKind::GameRoot => ("game_root", DEFILADE_SE_FOLDER.to_string()),
            };
            let reg = store::load_registry();
            let entry = RegistryEntry {
                mod_id,
                name: mod_name.to_string(),
                kind: kind_name.to_string(),
                folder,
                version: version.to_string(),
            };
            let reg = store::upsert(reg, entry);
            let _ = store::save_registry(&reg);
            match style {
                InstallStyle::Version => format!("Installed {mod_name} ({version})."),
                InstallStyle::Import => format!("Imported {mod_name}."),
                InstallStyle::Auto => {
                    format!("Auto-installed {mod_name} from the downloaded file.")
                }
            }
        }
        Err(err) => install::describe_install(&err),
    }
}

fn card(ui: &mut egui::Ui, body: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::NONE
        .fill(theme::PANEL_ALT)
        .stroke(egui::Stroke::new(1.0, theme::LINE_MUTED))
        .corner_radius(egui::CornerRadius::same(3))
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            body(ui);
        });
}

fn amber_hint(ui: &mut egui::Ui, title: &str, body: &str) {
    egui::Frame::NONE
        .fill(theme::AMBER_BG)
        .stroke(egui::Stroke::new(1.0, theme::AMBER))
        .corner_radius(egui::CornerRadius::same(3))
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                egui::RichText::new(title)
                    .color(theme::AMBER)
                    .size(11.5),
            );
            ui.label(
                egui::RichText::new(body)
                    .color(theme::MUTED)
                    .size(11.5),
            );
        });
}

