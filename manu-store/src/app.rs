//! Application state and screens.

use std::collections::{HashMap, HashSet};
use std::os::windows::process::CommandExt;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};

use eframe::egui::{
    self, pos2, vec2, Align, Align2, Color32, Context, Frame, Id, Key, Margin, Rect, RichText,
    ScrollArea, Sense, TextEdit, TextureHandle, Ui, ViewportCommand,
};

use crate::catalog;
use crate::ghstore::{self, Record};
use crate::github::{self, Asset, GhRepo};
use crate::icons::Icons;
use crate::kit::{self, cr, ease_out, mix, Pill};
use crate::queue::{Event, Kind, Payload, Queue, State};
use crate::theme::{self, AMBER, BORDER, DIM, FAINT, GREEN, RED, SURFACE, SURFACE_HOVER, TEXT};
use crate::tray::Tray;
use crate::winget::{self, Details, Package, CREATE_NO_WINDOW};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Explore,
    Ai,
    OpenSource,
    Installed,
    Updates,
    Downloads,
}

pub enum Msg {
    Search(u64, Vec<Package>),
    Synced(Vec<Package>, Vec<Package>),
    Details(String, Details),
    Ollama(HashSet<String>),
    UpdateFound(Option<crate::updater::Info>),
    UpdateProgress(f32),
    UpdateFailed(String),
    GhSearch(u64, Result<Vec<GhRepo>, String>),
    GhRelease(String, Result<github::Release, String>),
    Show,
    Quit,
}

/// One card in a grid.
#[derive(Clone)]
struct Item {
    id: String,
    name: String,
    sub: String,
    gh: Option<GhRepo>,
    stats: String,
}

impl Item {
    fn new(id: impl Into<String>, name: impl Into<String>, sub: impl Into<String>) -> Self {
        Item { id: id.into(), name: name.into(), sub: sub.into(), gh: None, stats: String::new() }
    }
    fn is_gh(&self) -> bool {
        self.id.starts_with("gh:")
    }
}

struct GhConfirm {
    item: Item,
    tag: String,
    asset: Asset,
}

enum Action {
    Run(Item, Kind),
    ConfirmUninstall(Item),
    Open(Item),
    GhResolve(Item),
}

enum CardState {
    Busy(String, Option<f32>),
    Update,
    Installed,
    /// Present on the PC but not managed by winget (matched by name).
    External,
    Install,
}

struct DetailsView {
    item: Item,
    data: Option<Details>,
    loading: bool,
}

pub struct ManuStore {
    ctx: Context,
    queue: Queue,
    icons: Icons,
    logo: Option<TextureHandle>,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    tray: Option<Tray>,

    page: Page,
    search: String,
    search_edit_at: Option<Instant>,
    query_active: String,
    search_token: u64,
    searching: bool,
    results: Vec<Package>,
    category: usize,
    installed_all: bool,

    installed: Vec<Package>,
    installed_ids: HashSet<String>,
    upgrades: Vec<Package>,
    upgrade_map: HashMap<String, String>,
    syncing: bool,

    external_ids: HashSet<String>,
    update: Option<crate::updater::Info>,
    update_progress: Option<f32>,
    update_error: Option<String>,
    ai_category: usize,
    ollama_models: HashSet<String>,
    gh_results: Vec<GhRepo>,
    gh_loading: bool,
    gh_error: Option<String>,
    gh_query_active: String,
    gh_token: u64,
    gh_category: usize,
    gh_installed: HashMap<String, Record>,
    gh_resolving: Option<String>,
    gh_confirm: Option<GhConfirm>,
    gh_started: bool,

    details: Option<DetailsView>,
    drawer_open: bool,
    confirm: Option<Item>,
    list_t0: f64,
    hidden: bool,
}

impl ManuStore {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let ctx = cc.egui_ctx.clone();
        theme::apply(&ctx);
        crate::backdrop::apply(cc);
        let (tx, rx) = channel();

        let mut logo = None;
        let mut tray = None;
        if let Ok(img) = image::load_from_memory(include_bytes!("../assets/icon.png")) {
            let small = img.resize(128, 128, image::imageops::FilterType::Lanczos3).to_rgba8();
            let size = [small.width() as usize, small.height() as usize];
            logo = Some(ctx.load_texture(
                "logo",
                egui::ColorImage::from_rgba_unmultiplied(size, small.as_raw()),
                egui::TextureOptions::LINEAR,
            ));
            let t = img.resize(32, 32, image::imageops::FilterType::Lanczos3).to_rgba8();
            tray = crate::tray::build(tx.clone(), ctx.clone(), t.as_raw().clone(), t.width(), t.height());
        }

        let mut app = ManuStore {
            queue: Queue::new(&ctx),
            icons: Icons::new(&ctx),
            logo,
            tx,
            rx,
            tray,
            page: Page::Explore,
            search: String::new(),
            search_edit_at: None,
            query_active: String::new(),
            search_token: 0,
            searching: false,
            results: Vec::new(),
            category: 0,
            installed_all: false,
            installed: Vec::new(),
            installed_ids: HashSet::new(),
            upgrades: Vec::new(),
            upgrade_map: HashMap::new(),
            syncing: false,
            external_ids: HashSet::new(),
            update: None,
            update_progress: None,
            update_error: None,
            ai_category: 0,
            ollama_models: HashSet::new(),
            gh_results: Vec::new(),
            gh_loading: false,
            gh_error: None,
            gh_query_active: String::new(),
            gh_token: 0,
            gh_category: 0,
            gh_installed: ghstore::load(),
            gh_resolving: None,
            gh_confirm: None,
            gh_started: false,
            details: None,
            drawer_open: false,
            confirm: None,
            list_t0: 0.0,
            hidden: false,
            ctx,
        };
        app.sync();
        app.check_update();
        app
    }

    fn check_update(&self) {
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            if let Ok(info) = crate::updater::check() {
                let _ = tx.send(Msg::UpdateFound(info));
                ctx.request_repaint();
            }
        });
    }

    fn start_update(&mut self) {
        let Some(info) = self.update.clone() else { return };
        if self.update_progress.is_some() {
            return;
        }
        self.queue.cancel_all();
        self.update_progress = Some(0.0);
        self.update_error = None;
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let t2 = tx.clone();
            let c2 = ctx.clone();
            let res = crate::updater::download_and_install(&info, move |p| {
                let _ = t2.send(Msg::UpdateProgress(p));
                c2.request_repaint();
            });
            match res {
                Ok(()) => std::process::exit(0),
                Err(e) => {
                    let _ = tx.send(Msg::UpdateFailed(e));
                    ctx.request_repaint();
                }
            }
        });
    }

    // ---------- background work ----------

    fn sync(&mut self) {
        if self.syncing || !winget::available() {
            return;
        }
        self.syncing = true;
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let installed = winget::installed();
            let upgrades = winget::upgrades();
            let _ = tx.send(Msg::Synced(installed, upgrades));
            let _ = tx.send(Msg::Ollama(ollama_models()));
            ctx.request_repaint();
        });
    }

    fn apply_search(&mut self) {
        if self.page == Page::OpenSource {
            self.gh_search(false);
            return;
        }
        let q = self.search.trim().to_string();
        if self.page != Page::Explore || q == self.query_active {
            return;
        }
        self.query_active = q.clone();
        self.search_token += 1;
        self.list_t0 = self.ctx.input(|i| i.time);
        if q.chars().count() < 2 {
            self.results.clear();
            self.searching = false;
            return;
        }
        self.searching = true;
        let (tx, ctx, token) = (self.tx.clone(), self.ctx.clone(), self.search_token);
        std::thread::spawn(move || {
            let r = winget::search(&q);
            let _ = tx.send(Msg::Search(token, r));
            ctx.request_repaint();
        });
    }

    fn gh_search(&mut self, force: bool) {
        let text = self.search.trim().to_string();
        if !force && self.gh_started && text == self.gh_query_active {
            return;
        }
        self.gh_started = true;
        self.gh_query_active = text.clone();
        self.gh_token += 1;
        self.gh_loading = true;
        self.gh_error = None;
        self.list_t0 = self.ctx.input(|i| i.time);
        let q = if text.chars().count() >= 2 { github::text_query(&text) } else { github::CATEGORIES[self.gh_category].1.to_string() };
        let (tx, ctx, token) = (self.tx.clone(), self.ctx.clone(), self.gh_token);
        std::thread::spawn(move || {
            let r = github::search(&q);
            let _ = tx.send(Msg::GhSearch(token, r));
            ctx.request_repaint();
        });
    }

    fn gh_resolve(&mut self, item: Item) {
        if self.gh_resolving.is_some() {
            return;
        }
        let id = item.id.clone();
        let repo = id.trim_start_matches("gh:").to_string();
        self.gh_resolving = Some(id.clone());
        self.gh_error = None;
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let r = github::latest_release(&repo);
            let _ = tx.send(Msg::GhRelease(id, r));
            ctx.request_repaint();
        });
    }

    fn recompute_external(&mut self) {
        let installed: Vec<Vec<String>> = self.installed.iter().map(|p| tokens(&p.name)).filter(|t| !t.is_empty()).collect();
        let mut ext = HashSet::new();
        let mut check = |id: &str, name: &str| {
            if self.installed_ids.contains(&id.to_lowercase()) {
                return;
            }
            let k = tokens(name);
            if !k.is_empty() && installed.iter().any(|i| tokens_match(&k, i)) {
                ext.insert(id.to_lowercase());
            }
        };
        for e in catalog::ENTRIES {
            check(e.id, e.name);
        }
        for e in crate::ai::ENTRIES.iter().filter(|e| !e.id.starts_with("ollama:")) {
            check(e.id, e.name);
        }
        for p in &self.results {
            check(&p.id, &p.name);
        }
        self.external_ids = ext;
    }

    fn open_details(&mut self, item: Item) {
        if let Some(model) = item.id.strip_prefix("ollama:") {
            let d = Details {
                publisher: "Ollama library".into(),
                description: item.sub.clone(),
                homepage: format!("https://ollama.com/library/{model}"),
                stats: format!("ollama pull {model}"),
                ..Default::default()
            };
            self.details = Some(DetailsView { item, data: Some(d), loading: false });
            self.drawer_open = true;
            return;
        }
        if let Some(g) = &item.gh {
            let d = Details {
                stats: format!("{}  -  {} forks  -  updated {}", g.stats(), g.forks, g.updated),
                publisher: g.owner().to_string(),
                description: g.description.clone(),
                homepage: g.html_url.clone(),
                license: g.license.clone(),
                tags: g.topics.clone(),
                ..Default::default()
            };
            self.details = Some(DetailsView { item, data: Some(d), loading: false });
            self.drawer_open = true;
            return;
        }
        let id = item.id.clone();
        self.details = Some(DetailsView { item, data: None, loading: true });
        self.drawer_open = true;
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let d = winget::details(&id);
            let _ = tx.send(Msg::Details(id, d));
            ctx.request_repaint();
        });
    }

    fn set_page(&mut self, p: Page) {
        if self.page != p {
            self.page = p;
            self.list_t0 = self.ctx.input(|i| i.time);
            self.apply_search();
        }
    }

    fn pump(&mut self, ctx: &Context) {
        while let Ok(m) = self.rx.try_recv() {
            match m {
                Msg::Search(token, r) => {
                    if token == self.search_token {
                        self.results = r;
                        self.searching = false;
                        self.recompute_external();
                        self.list_t0 = ctx.input(|i| i.time);
                    }
                }
                Msg::Synced(i, u) => {
                    self.installed_ids = i.iter().map(|p| p.id.to_lowercase()).collect();
                    self.upgrade_map = u.iter().map(|p| (p.id.to_lowercase(), p.available.clone())).collect();
                    self.installed = i;
                    self.upgrades = u;
                    self.syncing = false;
                    self.recompute_external();
                }
                Msg::Details(id, d) => {
                    if let Some(v) = self.details.as_mut() {
                        if v.item.id == id {
                            v.data = Some(d);
                            v.loading = false;
                        }
                    }
                }
                Msg::Ollama(m) => self.ollama_models = m,
                Msg::UpdateFound(i) => self.update = i,
                Msg::UpdateProgress(p) => self.update_progress = Some(p),
                Msg::UpdateFailed(e) => {
                    self.update_progress = None;
                    self.update_error = Some(e);
                }
                Msg::GhSearch(token, r) => {
                    if token == self.gh_token {
                        self.gh_loading = false;
                        match r {
                            Ok(v) => {
                                self.gh_results = v;
                                self.gh_error = None;
                            }
                            Err(e) => {
                                self.gh_results.clear();
                                self.gh_error = Some(e);
                            }
                        }
                        self.list_t0 = ctx.input(|i| i.time);
                    }
                }
                Msg::GhRelease(id, res) => {
                    if self.gh_resolving.as_deref() == Some(id.as_str()) {
                        self.gh_resolving = None;
                        let item = self
                            .gh_results
                            .iter()
                            .find(|r| r.id() == id)
                            .map(gh_item)
                            .unwrap_or_else(|| Item::new(id.clone(), id.rsplit('/').next().unwrap_or(""), ""));
                        match res {
                            Ok(rel) => match github::pick_asset(&rel.assets) {
                                Some(a) => self.gh_confirm = Some(GhConfirm { item, tag: rel.tag.clone(), asset: a.clone() }),
                                None => self.gh_error = Some(format!("No Windows installer was found in the latest release of {}. Open the project page to download it manually.", item.name)),
                            },
                            Err(e) => self.gh_error = Some(e),
                        }
                    }
                }
                Msg::Show => self.hidden = false,
                Msg::Quit => {
                    self.queue.cancel_all();
                    std::process::exit(0);
                }
            }
        }
        for ev in self.queue.drain_events() {
            let Event::Finished { pkg_id, name, kind, ok } = ev;
            let l = pkg_id.to_lowercase();
            if let Some(model) = pkg_id.strip_prefix("ollama:") {
                if ok {
                    if kind == Kind::Uninstall {
                        self.ollama_models.remove(&model.to_lowercase());
                    } else {
                        self.ollama_models.insert(model.to_lowercase());
                    }
                }
            } else if pkg_id.starts_with("gh:") {
                self.gh_installed = ghstore::load();
            } else if ok {
                if kind == Kind::Uninstall {
                    self.installed_ids.remove(&l);
                    self.installed.retain(|p| p.id.to_lowercase() != l);
                } else {
                    self.installed_ids.insert(l.clone());
                    self.upgrade_map.remove(&l);
                    self.upgrades.retain(|p| p.id.to_lowercase() != l);
                    if !self.installed.iter().any(|p| p.id.to_lowercase() == l) {
                        self.installed.push(Package { id: pkg_id.clone(), name: name.clone(), source: "winget".into(), ..Default::default() });
                    }
                }
            }
            if self.hidden {
                let verb = match kind {
                    Kind::Uninstall => "was uninstalled",
                    _ => "is ready",
                };
                let remaining = self.queue.pending_count();
                if let Some(t) = &self.tray {
                    t.set_tooltip(&if remaining > 0 { format!("Manu Store - {remaining} left") } else { "Manu Store".to_string() });
                }
                if ok {
                    toast("Manu Store", &format!("{name} {verb}"), remaining == 0);
                } else if remaining == 0 {
                    toast("Manu Store", &format!("{name} could not be completed"), true);
                }
            }
        }
    }

    // ---------- helpers ----------

    fn card_state(&self, id: &str) -> CardState {
        if let Some(j) = self.queue.active_for(id) {
            let label = match (j.state, j.percent) {
                (State::Queued, _) => "Queued".to_string(),
                (_, Some(p)) => format!("{}%", (p * 100.0) as u32),
                _ => "Working".to_string(),
            };
            return CardState::Busy(label, if j.state == State::Running { j.percent } else { None });
        }
        if let Some(model) = id.strip_prefix("ollama:") {
            return if self.ollama_models.contains(&model.to_lowercase()) { CardState::Installed } else { CardState::Install };
        }
        if let Some(repo) = id.strip_prefix("gh:") {
            return if self.gh_resolving.as_deref() == Some(id) {
                CardState::Busy("Checking".into(), None)
            } else if self.gh_installed.contains_key(&repo.to_lowercase()) {
                CardState::Installed
            } else {
                CardState::Install
            };
        }
        let l = id.to_lowercase();
        if self.upgrade_map.contains_key(&l) {
            CardState::Update
        } else if self.installed_ids.contains(&l) {
            CardState::Installed
        } else if self.external_ids.contains(&l) {
            CardState::External
        } else {
            CardState::Install
        }
    }

    fn matches_filter(&self, p: &Package) -> bool {
        let q = self.search.trim().to_lowercase();
        q.is_empty() || p.name.to_lowercase().contains(&q) || p.id.to_lowercase().contains(&q)
    }

    fn explore_items(&self) -> Vec<Item> {
        if self.query_active.chars().count() >= 2 {
            return self
                .results
                .iter()
                .map(|p| Item {
                    id: p.id.clone(),
                    name: p.name.clone(),
                    sub: catalog::find(&p.id).map(|e| e.desc.to_string()).unwrap_or_else(|| format!("{}  -  v{}", p.id, p.version)),
                    gh: None,
                    stats: String::new(),
                })
                .collect();
        }
        let cat = catalog::CATEGORIES[self.category];
        catalog::ENTRIES
            .iter()
            .filter(|e| cat == "All" || e.category == cat)
            .map(|e| Item::new(e.id, e.name, e.desc))
            .collect()
    }

    fn installed_items(&self) -> Vec<Item> {
        self.installed
            .iter()
            .filter(|p| self.installed_all || !p.source.is_empty())
            .filter(|p| self.matches_filter(p))
            .map(|p| Item::new(p.id.clone(), p.name.clone(), format!("{}  -  v{}", p.id, p.version)))
            .collect()
    }

    fn update_items(&self) -> Vec<Item> {
        self.upgrades
            .iter()
            .filter(|p| self.matches_filter(p))
            .map(|p| Item::new(p.id.clone(), p.name.clone(), format!("v{}  ->  v{}", p.version, p.available)))
            .collect()
    }

    // ---------- UI: shell ----------

    fn sidebar(&mut self, ui: &mut Ui) {
        ui.add_space(18.0);
        ui.horizontal(|ui| {
            ui.add_space(8.0);
            if let Some(logo) = &self.logo {
                let (r, _) = ui.allocate_exact_size(vec2(38.0, 38.0), Sense::hover());
                ui.painter().image(logo.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            }
            ui.add_space(4.0);
            ui.label(RichText::new("Manu Store").font(theme::semibold(18.0)));
        });
        ui.add_space(22.0);
        ui.spacing_mut().item_spacing.y = 6.0;

        let jobs = self.queue.pending_count();
        let entries = [
            (Page::Explore, theme::ICON_HOME, "Explore", None),
            (Page::Ai, theme::ICON_AI, "AI", None),
            (Page::OpenSource, theme::ICON_CODE, "Open Source", None),
            (Page::Installed, theme::ICON_APPS, "Installed", None),
            (Page::Updates, theme::ICON_SYNC, "Updates", Some(self.upgrades.len())),
            (Page::Downloads, theme::ICON_DOWNLOAD, "Downloads", Some(jobs)),
        ];
        for (page, glyph, label, badge) in entries {
            if kit::nav_item(ui, glyph, label, self.page == page, badge).clicked() {
                self.set_page(page);
            }
        }

        ui.with_layout(egui::Layout::bottom_up(Align::LEFT), |ui| {
            ui.add_space(14.0);
            let mut start = false;
            ui.horizontal(|ui| {
                ui.add_space(10.0);
                ui.label(RichText::new(format!("v{}", crate::updater::VERSION)).size(11.0).color(FAINT));
            });
            if let Some(e) = &self.update_error {
                ui.horizontal_wrapped(|ui| {
                    ui.add_space(10.0);
                    ui.label(RichText::new(e).size(11.0).color(RED));
                });
            }
            if let Some(info) = &self.update {
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.add_space(10.0);
                    if let Some(p) = self.update_progress {
                        kit::spinner(ui, 14.0);
                        ui.label(RichText::new(format!("Updating... {}%", (p * 100.0) as u32)).size(12.0).color(TEXT));
                    } else if kit::pill(ui, &format!("Update to v{}", info.version), Pill::Primary, 150.0).clicked() {
                        start = true;
                    }
                });
            }
            if start {
                self.start_update();
            }
            ui.horizontal(|ui| {
                ui.add_space(10.0);
                if self.syncing {
                    kit::spinner(ui, 14.0);
                    ui.label(RichText::new("Syncing apps...").size(12.0).color(DIM));
                } else if !winget::available() {
                    ui.label(RichText::new("winget not found").size(12.0).color(RED));
                } else {
                    ui.label(
                        RichText::new(format!("{} apps  -  {} updates", self.installed.len(), self.upgrades.len()))
                            .size(12.0)
                            .color(FAINT),
                    );
                }
            });
        });
    }

    fn search_box(&mut self, ui: &mut Ui) {
        let id = Id::new("search_edit");
        let w = ui.available_width().min(540.0);
        let (rect, _) = ui.allocate_exact_size(vec2(w, 44.0), Sense::hover());
        let focused = ui.memory(|m| m.has_focus(id));
        let f = ui.ctx().animate_bool_with_time(id.with("f"), focused, 0.15);
        let hover = ui.rect_contains_pointer(rect);
        let fill = mix(if hover { SURFACE_HOVER } else { SURFACE }, Color32::from_white_alpha(30), f);
        ui.painter().rect_filled(rect, cr(14.0), fill);
        kit::card_border(ui, rect, mix(BORDER, RED, f));
        ui.painter().text(pos2(rect.left() + 24.0, rect.center().y), Align2::CENTER_CENTER, theme::ICON_SEARCH, theme::icon(15.0), mix(FAINT, TEXT, f));

        let clear_w = if self.search.is_empty() { 0.0 } else { 34.0 };
        let inner = Rect::from_min_max(pos2(rect.left() + 46.0, rect.top()), pos2(rect.right() - 14.0 - clear_w, rect.bottom()));
        let hint = match self.page {
            Page::Explore => "Search all of winget...  (Ctrl+K)",
            Page::Ai => "Filter AI tools",
            Page::OpenSource => "Search GitHub for open-source apps...",
            Page::Installed => "Filter installed apps",
            Page::Updates => "Filter updates",
            Page::Downloads => "Search apps...",
        };
        let te = TextEdit::singleline(&mut self.search)
            .id(id)
            .hint_text(RichText::new(hint).color(FAINT))
            .frame(false)
            .font(theme::regular(15.0))
            .desired_width(inner.width())
            .vertical_align(Align::Center);
        let resp = ui.put(inner, te);
        if ui.input(|i| i.modifiers.command && i.key_pressed(Key::K)) {
            resp.request_focus();
        }
        if resp.changed() {
            self.search_edit_at = Some(Instant::now());
        }
        if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
            self.search_edit_at = None;
            if self.page == Page::Downloads {
                self.set_page(Page::Explore);
            }
            self.apply_search();
        }
        if clear_w > 0.0 {
            let cr_rect = Rect::from_center_size(pos2(rect.right() - 24.0, rect.center().y), vec2(26.0, 26.0));
            let r = ui.interact(cr_rect, id.with("clear"), Sense::click());
            let h = ui.ctx().animate_bool_with_time(id.with("clearh"), r.hovered(), 0.12);
            ui.painter().circle_filled(cr_rect.center(), 11.0, Color32::from_white_alpha((34.0 * h) as u8));
            ui.painter().text(cr_rect.center(), Align2::CENTER_CENTER, theme::ICON_CLOSE, theme::icon(11.0), mix(FAINT, TEXT, h));
            if r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                self.search.clear();
                self.search_edit_at = None;
                self.apply_search();
            }
        }
    }

    // ---------- UI: grid / cards ----------

    fn grid(&self, ui: &mut Ui, items: &[Item], salt: &str, actions: &mut Vec<Action>) {
        const CARD_H: f32 = 96.0;
        const GAP: f32 = 14.0;
        let avail = ui.available_width();
        let cols = (((avail + GAP) / (350.0 + GAP)).floor() as usize).clamp(1, 3);
        let card_w = (avail - GAP * (cols as f32 - 1.0)) / cols as f32;
        let rows = items.len().div_ceil(cols);
        let now = ui.input(|i| i.time);
        ui.spacing_mut().item_spacing.y = GAP;
        ScrollArea::vertical().id_salt(salt).auto_shrink([false, false]).show_rows(ui, CARD_H, rows, |ui, range| {
            for row in range {
                let (row_rect, _) = ui.allocate_exact_size(vec2(avail, CARD_H), Sense::hover());
                for c in 0..cols {
                    let i = row * cols + c;
                    if i >= items.len() {
                        break;
                    }
                    let x = row_rect.left() + c as f32 * (card_w + GAP);
                    let rect = Rect::from_min_size(pos2(x, row_rect.top()), vec2(card_w, CARD_H));
                    self.card(ui, rect, &items[i], i, now, actions);
                }
            }
        });
    }

    fn paint_icon(&self, ui: &Ui, tile: Rect, id: &str, name: &str, a: f32) {
        let p = ui.painter();
        if let Some(tex) = self.icons.get(id) {
            p.rect_filled(tile, cr(14.0), Color32::from_white_alpha(30).gamma_multiply(a));
            p.image(tex.id(), tile.shrink(tile.width() * 0.19), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE.gamma_multiply(a));
        } else {
            const PALETTE: [Color32; 6] = [
                Color32::from_rgb(150, 36, 48),
                Color32::from_rgb(52, 92, 176),
                Color32::from_rgb(34, 128, 110),
                Color32::from_rgb(120, 70, 160),
                Color32::from_rgb(176, 108, 30),
                Color32::from_rgb(70, 82, 104),
            ];
            let h = id.bytes().fold(7u32, |acc, b| acc.wrapping_mul(31).wrapping_add(b as u32));
            p.rect_filled(tile, cr(14.0), PALETTE[(h as usize) % PALETTE.len()].gamma_multiply(a));
            let letter = name.chars().next().unwrap_or('?').to_uppercase().to_string();
            p.text(tile.center(), Align2::CENTER_CENTER, letter, theme::semibold(tile.width() * 0.42), Color32::WHITE.gamma_multiply(a));
        }
    }

    fn card(&self, ui: &mut Ui, rect: Rect, it: &Item, idx: usize, now: f64, actions: &mut Vec<Action>) {
        let delay = idx.min(14) as f64 * 0.035;
        let t = ((now - self.list_t0 - delay) / 0.38) as f32;
        let a = ease_out(t);
        if t < 1.0 {
            ui.ctx().request_repaint();
        }
        if a <= 0.01 {
            return;
        }
        let rect = rect.translate(vec2(0.0, (1.0 - a) * 10.0));
        let id = Id::new(("card", &it.id));
        let resp = ui.interact(rect, id, Sense::click());
        let hov = ui.ctx().animate_bool_with_time(id.with("h"), resp.hovered(), 0.15);
        ui.painter().rect_filled(rect, cr(14.0), mix(SURFACE, SURFACE_HOVER, hov).gamma_multiply(a));
        kit::card_border(ui, rect, mix(BORDER, Color32::from_rgba_unmultiplied(236, 44, 56, 150), hov).gamma_multiply(a));

        let tile = Rect::from_min_size(rect.min + vec2(16.0, 20.0), vec2(56.0, 56.0));
        self.paint_icon(ui, tile, &it.id, &it.name, a);

        let state = self.card_state(&it.id);
        let btn = Rect::from_min_size(pos2(rect.right() - 16.0 - 92.0, rect.center().y - 16.0), vec2(92.0, 32.0));
        let bresp = ui.interact(btn, id.with("b"), Sense::click());
        let mut tag: Option<(&str, Color32)> = None;
        match &state {
            CardState::Busy(label, frac) => kit::paint_busy_pill(ui, btn, label, *frac, a),
            CardState::Install => kit::paint_pill(ui, btn, &bresp, "Install", Pill::Primary, a),
            CardState::Update => {
                kit::paint_pill(ui, btn, &bresp, "Update", Pill::Primary, a);
                tag = Some(("Update available", AMBER));
            }
            CardState::Installed => {
                kit::paint_pill(ui, btn, &bresp, "Uninstall", Pill::Secondary, a);
                tag = Some(("Installed", GREEN));
            }
            CardState::External => {
                kit::paint_busy_pill(ui, btn, "Installed", None, a * 0.7);
                tag = Some(("Already on this PC", GREEN));
            }
        }
        if tag.is_none() && !it.stats.is_empty() {
            tag = Some((it.stats.as_str(), DIM));
        }
        let busy = matches!(state, CardState::Busy(..) | CardState::External);
        if !busy {
            if bresp.clone().on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                match state {
                    CardState::Install if it.is_gh() => actions.push(Action::GhResolve(it.clone())),
                    CardState::Install => actions.push(Action::Run(it.clone(), Kind::Install)),
                    CardState::Update => actions.push(Action::Run(it.clone(), Kind::Upgrade)),
                    CardState::Installed => actions.push(Action::ConfirmUninstall(it.clone())),
                    CardState::Busy(..) | CardState::External => {}
                }
            }
        }
        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            actions.push(Action::Open(it.clone()));
        }

        let tx = tile.right() + 14.0;
        let tw = (btn.left() - 12.0 - tx).max(40.0);
        let p = ui.painter();
        let name = trunc(p, &it.name, theme::semibold(14.5), TEXT.gamma_multiply(a), tw, 1);
        p.galley(pos2(tx, rect.top() + 15.0), name, TEXT);
        let sub = trunc(p, &it.sub, theme::regular(12.0), DIM.gamma_multiply(a), tw, 2);
        p.galley(pos2(tx, rect.top() + 38.0), sub, DIM);
        if let Some((text, col)) = tag {
            p.text(pos2(tx, rect.bottom() - 14.0), Align2::LEFT_CENTER, text, theme::regular(11.5), col.gamma_multiply(a));
        }
    }

    // ---------- UI: pages ----------

    fn page_title(&self, ui: &mut Ui, title: &str, sub: &str) {
        ui.add_space(6.0);
        ui.label(RichText::new(title).font(theme::semibold(26.0)));
        if !sub.is_empty() {
            ui.label(RichText::new(sub).size(13.0).color(DIM));
        }
        ui.add_space(4.0);
    }

    fn empty_state(&self, ui: &mut Ui, title: &str, sub: &str) {
        ui.add_space(60.0);
        ui.vertical_centered(|ui| {
            ui.label(RichText::new(title).font(theme::semibold(18.0)));
            ui.label(RichText::new(sub).size(13.0).color(DIM));
        });
    }

    fn explore(&mut self, ui: &mut Ui, actions: &mut Vec<Action>) {
        let searching_text = self.query_active.chars().count() >= 2;
        let title = if searching_text {
            format!("Results for \"{}\"", self.query_active)
        } else if self.category == 0 {
            "Explore".to_string()
        } else {
            catalog::CATEGORIES[self.category].to_string()
        };
        self.page_title(ui, &title, if searching_text { "" } else { "Hand-picked apps. Type above to search everything in winget." });

        if !searching_text {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                for (i, c) in catalog::CATEGORIES.iter().enumerate() {
                    if kit::pill(ui, c, Pill::Chip(self.category == i), 56.0).clicked() {
                        self.category = i;
                        self.list_t0 = ui.input(|i| i.time);
                    }
                }
            });
            ui.add_space(6.0);
        }
        if self.searching {
            ui.horizontal(|ui| {
                kit::spinner(ui, 16.0);
                ui.label(RichText::new("Searching winget...").color(DIM));
            });
            return;
        }
        let items = self.explore_items();
        if items.is_empty() {
            self.empty_state(ui, "No apps found", "Try a different name or part of the app id.");
        } else {
            self.grid(ui, &items, "explore", actions);
        }
    }

    fn ai_page(&mut self, ui: &mut Ui, actions: &mut Vec<Action>) {
        let cat = crate::ai::CATEGORIES[self.ai_category];
        let q = self.search.trim().to_lowercase();
        let items: Vec<Item> = crate::ai::ENTRIES
            .iter()
            .filter(|e| crate::ai::in_category(e, cat))
            .filter(|e| q.is_empty() || e.name.to_lowercase().contains(&q) || e.desc.to_lowercase().contains(&q) || e.id.to_lowercase().contains(&q))
            .map(|e| Item::new(e.id, e.name, e.desc))
            .collect();
        self.page_title(ui, if cat == "All" { "AI" } else { cat }, "Assistants, local models, coding tools and more. Install any of them in one click.");
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
            for (i, c) in crate::ai::CATEGORIES.iter().enumerate() {
                if kit::pill(ui, c, Pill::Chip(self.ai_category == i), 56.0).clicked() {
                    self.ai_category = i;
                    self.list_t0 = ui.input(|i| i.time);
                }
            }
        });
        ui.add_space(6.0);
        if let Some(n) = crate::ai::notice(cat) {
            ui.label(RichText::new(n).size(12.5).color(AMBER));
            ui.add_space(4.0);
        }
        if items.is_empty() {
            self.empty_state(ui, "Nothing matches", "Try a different word or category.");
        } else {
            self.grid(ui, &items, "ai", actions);
        }
    }

    fn opensource_page(&mut self, ui: &mut Ui, actions: &mut Vec<Action>) {
        let searching = self.gh_query_active.chars().count() >= 2;
        let title = if searching { format!("GitHub results for \"{}\"", self.gh_query_active) } else { "Open Source".to_string() };
        self.page_title(ui, &title, "Find open-source apps on GitHub and install them straight from their latest release.");
        if !searching {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                for (i, (name, _)) in github::CATEGORIES.iter().enumerate() {
                    if kit::pill(ui, name, Pill::Chip(self.gh_category == i), 56.0).clicked() {
                        self.gh_category = i;
                        self.search.clear();
                        self.gh_search(true);
                    }
                }
            });
            ui.add_space(6.0);
        }
        if let Some(e) = &self.gh_error {
            ui.label(RichText::new(e).color(RED));
            ui.add_space(4.0);
        }
        if self.gh_loading {
            ui.horizontal(|ui| {
                kit::spinner(ui, 16.0);
                ui.label(RichText::new("Searching GitHub...").color(DIM));
            });
            return;
        }
        let items: Vec<Item> = self.gh_results.iter().map(gh_item).collect();
        if items.is_empty() {
            if self.gh_error.is_none() {
                self.empty_state(ui, "No projects found", "Try a different name or topic.");
            }
        } else {
            self.grid(ui, &items, "opensource", actions);
        }
    }

    fn gh_confirm_modal(&mut self, ctx: &Context) {
        let Some(c) = self.gh_confirm.as_ref() else { return };
        let (name, repo, tag, asset) = (c.item.name.clone(), c.item.id.trim_start_matches("gh:").to_string(), c.tag.clone(), c.asset.clone());
        let (mut install, mut close) = (false, false);
        let dim = ctx.screen_rect();
        egui::Area::new(Id::new("gh_scrim")).order(egui::Order::Foreground).fixed_pos(dim.min).show(ctx, |ui| {
            let (r, _) = ui.allocate_exact_size(dim.size(), Sense::click());
            ui.painter().rect_filled(r, 0.0, Color32::from_black_alpha(140));
        });
        egui::Area::new(Id::new("gh_confirm")).order(egui::Order::Tooltip).anchor(Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            Frame::new().fill(Color32::from_rgb(26, 26, 33)).corner_radius(kit::cr(16.0)).stroke(egui::Stroke::new(1.0, Color32::from_white_alpha(30))).inner_margin(Margin::same(22)).show(ui, |ui| {
                ui.set_width(420.0);
                ui.label(RichText::new(format!("Install {name}?")).font(theme::semibold(18.0)));
                ui.add_space(6.0);
                ui.label(RichText::new(format!("Source: github.com/{repo}")).size(13.0).color(DIM));
                ui.label(RichText::new(format!("Release {tag}  -  {}  ({:.1} MB)", asset.name, asset.size as f64 / 1_048_576.0)).size(13.0).color(DIM));
                let (txt, col) = if asset.sha256.is_some() { ("Checksum will be verified against GitHub's SHA-256.", GREEN) } else { ("GitHub published no checksum for this file.", AMBER) };
                ui.label(RichText::new(txt).size(12.5).color(col));
                ui.add_space(6.0);
                ui.label(RichText::new("Only install software from projects you trust.").size(12.5).color(FAINT));
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    if kit::pill(ui, "Install", Pill::Primary, 100.0).clicked() {
                        install = true;
                    }
                    if kit::pill(ui, "Open on GitHub", Pill::Secondary, 120.0).clicked() {
                        open_url(&format!("https://github.com/{repo}"));
                    }
                    if kit::pill(ui, "Cancel", Pill::Secondary, 90.0).clicked() {
                        close = true;
                    }
                });
            });
        });
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            close = true;
        }
        if install {
            if let Some(c) = self.gh_confirm.take() {
                self.queue.enqueue_with(&c.item.id, &c.item.name, Kind::Install, Some(Payload::GhInstall { repo, tag: c.tag, asset: c.asset }));
            }
        } else if close {
            self.gh_confirm = None;
        }
    }

    fn installed_page(&mut self, ui: &mut Ui, actions: &mut Vec<Action>) {
        let items = self.installed_items();
        self.page_title(ui, "Installed apps", &format!("{} apps managed by winget and the Microsoft Store", items.len()));
        ui.horizontal(|ui| {
            if kit::pill(ui, "Store and winget", Pill::Chip(!self.installed_all), 56.0).clicked() {
                self.installed_all = false;
                self.list_t0 = ui.input(|i| i.time);
            }
            if kit::pill(ui, "Everything", Pill::Chip(self.installed_all), 56.0).clicked() {
                self.installed_all = true;
                self.list_t0 = ui.input(|i| i.time);
            }
            if kit::pill(ui, "Refresh", Pill::Secondary, 84.0).clicked() {
                self.sync();
            }
        });
        ui.add_space(6.0);
        if self.syncing && self.installed.is_empty() {
            ui.horizontal(|ui| {
                kit::spinner(ui, 16.0);
                ui.label(RichText::new("Reading your installed apps...").color(DIM));
            });
        } else if items.is_empty() {
            self.empty_state(ui, "Nothing here", "No installed apps match.");
        } else {
            self.grid(ui, &items, "installed", actions);
        }
    }

    fn updates_page(&mut self, ui: &mut Ui, actions: &mut Vec<Action>) {
        let items = self.update_items();
        let sub = if self.upgrades.is_empty() { "Everything is up to date".to_string() } else { format!("{} updates available", self.upgrades.len()) };
        self.page_title(ui, "Updates", &sub);
        ui.horizontal(|ui| {
            if !self.upgrades.is_empty() && kit::pill(ui, "Update all", Pill::Primary, 100.0).clicked() {
                for p in &self.upgrades {
                    self.queue.enqueue(&p.id, &p.name, Kind::Upgrade);
                }
                self.set_page(Page::Downloads);
            }
            if kit::pill(ui, "Check again", Pill::Secondary, 100.0).clicked() {
                self.sync();
            }
        });
        ui.add_space(6.0);
        if self.syncing && self.upgrades.is_empty() {
            ui.horizontal(|ui| {
                kit::spinner(ui, 16.0);
                ui.label(RichText::new("Checking for updates...").color(DIM));
            });
        } else if items.is_empty() {
            self.empty_state(ui, "You're all caught up", "New versions will show up here.");
        } else {
            self.grid(ui, &items, "updates", actions);
        }
    }

    fn downloads_page(&mut self, ui: &mut Ui, actions: &mut Vec<Action>) {
        let mut jobs = self.queue.snapshot();
        jobs.reverse();
        self.page_title(ui, "Downloads", "Installs keep running in the background, even if you close the window.");
        ui.horizontal(|ui| {
            if kit::pill(ui, "Clear finished", Pill::Secondary, 120.0).clicked() {
                self.queue.clear_finished();
            }
        });
        ui.add_space(6.0);
        if jobs.is_empty() {
            self.empty_state(ui, "No downloads yet", "Apps you install will appear here with live progress.");
            return;
        }
        const ROW_H: f32 = 80.0;
        ui.spacing_mut().item_spacing.y = 10.0;
        let avail = ui.available_width();
        ScrollArea::vertical().id_salt("downloads").auto_shrink([false, false]).show_rows(ui, ROW_H, jobs.len(), |ui, range| {
            for i in range {
                let j = &jobs[i];
                let (rect, _) = ui.allocate_exact_size(vec2(avail, ROW_H), Sense::hover());
                ui.painter().rect_filled(rect, cr(14.0), SURFACE);
                kit::card_border(ui, rect, BORDER);
                let tile = Rect::from_min_size(rect.min + vec2(16.0, 18.0), vec2(44.0, 44.0));
                self.paint_icon(ui, tile, &j.pkg_id, &j.name, 1.0);
                let verb = match j.kind {
                    Kind::Install => "Install",
                    Kind::Upgrade => "Update",
                    Kind::Uninstall => "Uninstall",
                };
                let tx = tile.right() + 14.0;
                let btn = Rect::from_min_size(pos2(rect.right() - 16.0 - 90.0, rect.center().y - 16.0), vec2(90.0, 32.0));
                let tw = btn.left() - 14.0 - tx;
                let p = ui.painter();
                let g = trunc(p, &format!("{verb} {}", j.name), theme::semibold(14.5), TEXT, tw, 1);
                p.galley(pos2(tx, rect.top() + 12.0), g, TEXT);
                let col = match j.state {
                    State::Done => GREEN,
                    State::Failed => RED,
                    _ => DIM,
                };
                let g = trunc(p, &j.status, theme::regular(12.0), col, tw, 1);
                p.galley(pos2(tx, rect.top() + 33.0), g, col);
                let bar = Rect::from_min_size(pos2(tx, rect.bottom() - 18.0), vec2(tw, 6.0));
                match j.state {
                    State::Running => kit::progress_at(ui, bar, Id::new(("job", j.id)), j.percent),
                    State::Done => kit::progress_at(ui, bar, Id::new(("job", j.id)), Some(1.0)),
                    State::Queued => kit::progress_at(ui, bar, Id::new(("job", j.id)), Some(0.0)),
                    _ => {}
                }
                match j.state {
                    State::Queued | State::Running => {
                        if kit::pill_at(ui, btn, Id::new(("cancel", j.id)), "Cancel", Pill::Secondary).clicked() {
                            self.queue.cancel(j.id);
                        }
                    }
                    State::Failed | State::Cancelled => {
                        if kit::pill_at(ui, btn, Id::new(("retry", j.id)), "Retry", Pill::Primary).clicked() {
                            actions.push(Action::Run(Item::new(j.pkg_id.clone(), j.name.clone(), ""), j.kind));
                        }
                    }
                    State::Done => {}
                }
            }
        });
    }

    // ---------- UI: details drawer ----------

    fn drawer(&mut self, ui: &mut Ui, actions: &mut Vec<Action>) {
        let Some(v) = self.details.as_ref() else { return };
        let item = v.item.clone();
        let data = v.data.clone();
        let loading = v.loading;
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            ui.add_space(4.0);
            ui.label(RichText::new("App details").size(12.0).color(FAINT));
            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                let (r, resp) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::click());
                let h = ui.ctx().animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.12);
                ui.painter().circle_filled(r.center(), 13.0, Color32::from_white_alpha((34.0 * h) as u8));
                ui.painter().text(r.center(), Align2::CENTER_CENTER, theme::ICON_CLOSE, theme::icon(12.0), mix(DIM, TEXT, h));
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    self.drawer_open = false;
                }
            });
        });
        ui.add_space(8.0);
        let (hdr, _) = ui.allocate_exact_size(vec2(ui.available_width(), 72.0), Sense::hover());
        let tile = Rect::from_min_size(hdr.min + vec2(4.0, 4.0), vec2(64.0, 64.0));
        self.paint_icon(ui, tile, &item.id, &item.name, 1.0);
        let p = ui.painter();
        let w = hdr.right() - tile.right() - 18.0;
        let g = trunc(p, &item.name, theme::semibold(20.0), TEXT, w, 2);
        p.galley(pos2(tile.right() + 14.0, hdr.top() + 6.0), g, TEXT);
        let g = trunc(p, &item.id, theme::regular(12.0), FAINT, w, 1);
        p.galley(pos2(tile.right() + 14.0, hdr.bottom() - 22.0), g, FAINT);

        ui.add_space(10.0);
        let st = self.card_state(&item.id);
        let (label, kind, enabled): (String, Pill, bool) = match &st {
            CardState::Install => ("Install".into(), Pill::Primary, true),
            CardState::Update => ("Update".into(), Pill::Primary, true),
            CardState::Installed => ("Uninstall".into(), Pill::Secondary, true),
            CardState::Busy(l, _) => (l.clone(), Pill::Secondary, false),
            CardState::External => ("Installed".into(), Pill::Secondary, false),
        };
        let (br, bresp) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
        match &st {
            CardState::Busy(l, f) => kit::paint_busy_pill(ui, br, l, *f, 1.0),
            _ => kit::paint_pill(ui, br, &bresp, &label, kind, 1.0),
        }
        if enabled && bresp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            match st {
                CardState::Install if item.is_gh() => actions.push(Action::GhResolve(item.clone())),
                CardState::Install => actions.push(Action::Run(item.clone(), Kind::Install)),
                CardState::Update => actions.push(Action::Run(item.clone(), Kind::Upgrade)),
                CardState::Installed => actions.push(Action::ConfirmUninstall(item.clone())),
                CardState::Busy(..) | CardState::External => {}
            }
        }
        ui.add_space(16.0);
        ScrollArea::vertical().id_salt("drawer").auto_shrink([false, false]).show(ui, |ui| {
            if loading {
                ui.horizontal(|ui| {
                    kit::spinner(ui, 16.0);
                    ui.label(RichText::new("Loading details...").color(DIM));
                });
                return;
            }
            let Some(d) = &data else { return };
            if d.version.is_empty() && d.description.is_empty() && d.stats.is_empty() {
                ui.label(RichText::new("No extra details available for this package.").color(DIM));
                return;
            }
            let row = |ui: &mut Ui, k: &str, v: &str| {
                if v.is_empty() {
                    return;
                }
                ui.horizontal_top(|ui| {
                    ui.add_sized([86.0, 18.0], egui::Label::new(RichText::new(k).size(12.5).color(FAINT)));
                    ui.add(egui::Label::new(RichText::new(v).size(13.0)).wrap());
                });
            };
            row(ui, "Popularity", &d.stats);
            row(ui, "Version", &d.version);
            row(ui, "Publisher", &d.publisher);
            row(ui, "License", &d.license);
            if !d.description.is_empty() {
                ui.add_space(10.0);
                ui.label(RichText::new("About").font(theme::semibold(14.0)));
                ui.add(egui::Label::new(RichText::new(&d.description).size(13.0).color(DIM)).wrap());
            }
            if !d.tags.is_empty() {
                ui.add_space(10.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                    for t in &d.tags {
                        kit::pill(ui, t, Pill::Chip(false), 0.0);
                    }
                });
            }
            if d.homepage.starts_with("http") {
                ui.add_space(14.0);
                if kit::pill(ui, "Open website", Pill::Secondary, 120.0).clicked() {
                    open_url(&d.homepage);
                }
            }
        });
    }

    fn confirm_modal(&mut self, ctx: &Context, actions: &mut Vec<Action>) {
        let Some(item) = self.confirm.clone() else { return };
        let dim = ctx.screen_rect();
        egui::Area::new(Id::new("scrim")).order(egui::Order::Foreground).fixed_pos(dim.min).show(ctx, |ui| {
            let (r, resp) = ui.allocate_exact_size(dim.size(), Sense::click());
            ui.painter().rect_filled(r, 0.0, Color32::from_black_alpha(140));
            let _ = resp;
        });
        egui::Area::new(Id::new("confirm")).order(egui::Order::Tooltip).anchor(Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            Frame::new().fill(Color32::from_rgb(26, 26, 33)).corner_radius(kit::cr(16.0)).stroke(egui::Stroke::new(1.0, Color32::from_white_alpha(30))).inner_margin(Margin::same(22)).show(ui, |ui| {
                ui.set_width(340.0);
                ui.label(RichText::new(format!("Uninstall {}?", item.name)).font(theme::semibold(18.0)));
                ui.add_space(4.0);
                ui.label(RichText::new("The app will be removed from this PC.").size(13.0).color(DIM));
                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    if kit::pill(ui, "Uninstall", Pill::Primary, 110.0).clicked() {
                        actions.push(Action::Run(item.clone(), Kind::Uninstall));
                        self.confirm = None;
                    }
                    if kit::pill(ui, "Cancel", Pill::Secondary, 90.0).clicked() {
                        self.confirm = None;
                    }
                });
            });
        });
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.confirm = None;
        }
    }
}

/// Names of models already pulled into Ollama (lowercase, with and without the tag).
fn ollama_models() -> HashSet<String> {
    let mut set = HashSet::new();
    let Some(exe) = crate::queue::ollama_exe() else { return set };
    let Ok(out) = std::process::Command::new(exe).arg("list").creation_flags(CREATE_NO_WINDOW).output() else { return set };
    for line in String::from_utf8_lossy(&out.stdout).lines().skip(1) {
        if let Some(name) = line.split_whitespace().next() {
            let name = name.to_lowercase();
            if let Some((base, _)) = name.split_once(':') {
                set.insert(base.to_string());
            }
            set.insert(name);
        }
    }
    set
}

/// Card model for a GitHub repository.
fn gh_item(r: &GhRepo) -> Item {
    Item {
        id: r.id(),
        name: r.name().to_string(),
        sub: if r.description.is_empty() { r.full_name.clone() } else { r.description.clone() },
        gh: Some(r.clone()),
        stats: r.stats(),
    }
}

/// Splits an app name into lowercase word tokens, dropping version numbers like "3.13.5".
fn tokens(name: &str) -> Vec<String> {
    name.to_lowercase()
        .split(|c: char| !(c.is_alphanumeric() || c == '.'))
        .map(|t| t.trim_matches('.'))
        .filter(|t| !t.is_empty())
        .filter(|t| !(t.starts_with(|c: char| c.is_ascii_digit()) && t.contains('.')))
        .map(String::from)
        .collect()
}

/// Does an installed app name (`i`) correspond to a catalog name (`k`)?
fn tokens_match(k: &[String], i: &[String]) -> bool {
    if k.len() == 1 {
        return if k[0].len() >= 5 { i.contains(&k[0]) } else { i.first() == Some(&k[0]) };
    }
    if i.len() >= k.len() && i.windows(k.len()).any(|w| w == k) {
        return true;
    }
    i.join("").len() >= 4 && k.starts_with(i)
}

/// Lays out text that is truncated with an ellipsis after `rows` lines.
fn trunc(p: &egui::Painter, text: &str, font: egui::FontId, color: Color32, width: f32, rows: usize) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple(text.to_string(), font, color, width);
    job.wrap.max_rows = rows;
    job.wrap.break_anywhere = rows == 1;
    p.layout_job(job)
}

fn open_url(url: &str) {
    if url.starts_with("http://") || url.starts_with("https://") {
        let _ = std::process::Command::new("rundll32")
            .args(["url.dll,FileProtocolHandler", url])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    }
}

/// Shows a Windows toast; optionally exits afterwards (used when running hidden in the tray).
fn toast(title: &str, msg: &str, then_exit: bool) {
    let esc = |s: &str| s.replace('\'', "''");
    let script = format!(
        "[Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] | Out-Null; \
         $t = [Windows.UI.Notifications.ToastNotificationManager]::GetTemplateContent('ToastText02'); \
         $n = $t.GetElementsByTagName('text'); \
         $n.Item(0).AppendChild($t.CreateTextNode('{}')) | Out-Null; \
         $n.Item(1).AppendChild($t.CreateTextNode('{}')) | Out-Null; \
         [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('{{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}}\\WindowsPowerShell\\v1.0\\powershell.exe').Show([Windows.UI.Notifications.ToastNotification]::new($t))",
        esc(title),
        esc(msg)
    );
    std::thread::spawn(move || {
        let _ = std::process::Command::new("powershell")
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script])
            .creation_flags(CREATE_NO_WINDOW)
            .status();
        if then_exit {
            std::thread::sleep(Duration::from_millis(800));
            std::process::exit(0);
        }
    });
}

impl eframe::App for ManuStore {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.pump(ctx);

        if ctx.input(|i| i.viewport().focused) == Some(true) {
            self.hidden = false;
        }
        if ctx.input(|i| i.viewport().close_requested()) && self.queue.pending_count() > 0 {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
            self.hidden = true;
        }
        if let Some(t) = self.search_edit_at {
            if t.elapsed() >= Duration::from_millis(450) {
                self.search_edit_at = None;
                self.apply_search();
            } else {
                ctx.request_repaint_after(Duration::from_millis(60));
            }
        }

        let mut actions: Vec<Action> = Vec::new();

        egui::SidePanel::left("nav")
            .exact_width(232.0)
            .resizable(false)
            .frame(Frame::new().fill(theme::SIDEBAR).inner_margin(Margin::symmetric(12, 0)))
            .show(ctx, |ui| self.sidebar(ui));

        egui::SidePanel::right("drawer")
            .exact_width(360.0)
            .resizable(false)
            .frame(Frame::new().fill(theme::SIDEBAR).inner_margin(Margin::symmetric(18, 0)))
            .show_animated(ctx, self.drawer_open, |ui| self.drawer(ui, &mut actions));

        egui::CentralPanel::default()
            .frame(Frame::new().fill(Color32::from_black_alpha(120)).inner_margin(Margin { left: 30, right: 30, top: 18, bottom: 6 }))
            .show(ctx, |ui| {
                self.search_box(ui);
                if !winget::available() {
                    ui.add_space(8.0);
                    ui.label(RichText::new("winget was not found. Install \"App Installer\" from the Microsoft Store.").color(RED));
                }
                match self.page {
                    Page::Explore => self.explore(ui, &mut actions),
                    Page::Ai => self.ai_page(ui, &mut actions),
                    Page::OpenSource => self.opensource_page(ui, &mut actions),
                    Page::Installed => self.installed_page(ui, &mut actions),
                    Page::Updates => self.updates_page(ui, &mut actions),
                    Page::Downloads => self.downloads_page(ui, &mut actions),
                }
            });

        self.confirm_modal(ctx, &mut actions);
        self.gh_confirm_modal(ctx);

        for a in actions {
            match a {
                Action::Run(it, kind) => {
                    if it.is_gh() && kind == Kind::Uninstall {
                        let key = it.id.trim_start_matches("gh:").to_lowercase();
                        if let Some(rec) = self.gh_installed.get(&key).cloned() {
                            self.queue.enqueue_with(&it.id, &it.name, kind, Some(Payload::GhRemove(rec)));
                        }
                    } else if let Some(model) = it.id.strip_prefix("ollama:") {
                        let payload = if kind == Kind::Uninstall { Payload::OllamaRemove(model.to_string()) } else { Payload::OllamaPull(model.to_string()) };
                        self.queue.enqueue_with(&it.id, &it.name, kind, Some(payload));
                    } else if it.is_gh() {
                        self.gh_resolve(it);
                    } else {
                        self.queue.enqueue(&it.id, &it.name, kind);
                    }
                }
                Action::GhResolve(it) => self.gh_resolve(it),
                Action::ConfirmUninstall(it) => self.confirm = Some(it),
                Action::Open(it) => self.open_details(it),
            }
        }
    }
}






#[cfg(test)]
mod tests {
    use super::*;

    fn m(catalog: &str, installed: &str) -> bool {
        tokens_match(&tokens(catalog), &tokens(installed))
    }

    #[test]
    fn matches_manually_installed_apps_by_name() {
        assert!(m("Google Chrome", "Google Chrome"));
        assert!(m("Firefox", "Mozilla Firefox (x64 en-US)"));
        assert!(m("Visual Studio Code", "Microsoft Visual Studio Code"));
        assert!(m("Python 3.13", "Python 3.13.5 (64-bit)"));
        assert!(m("7-Zip", "7-Zip 24.09 (x64)"));
        assert!(m("Node.js LTS", "Node.js"));
        assert!(m("Git", "Git"));
    }

    #[test]
    fn avoids_false_positives() {
        assert!(!m("Go", "Google Chrome"));
        assert!(!m("Git", "GitHub Desktop"));
        assert!(!m("Steam", "Steamless"));
        assert!(!m("Discord", "Disco"));
    }
}


