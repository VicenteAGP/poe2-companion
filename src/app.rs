//! Interfaz egui: economía, calculadora, checklist y buscador.

use eframe::egui::{self, Color32, RichText};
use poe2_companion::api::{Client, EXCHANGE_TYPES, STASH_TYPES};
use poe2_companion::cache::{data_dir, Cache};
use poe2_companion::calc::{craft_estimate, PriceTable};
use poe2_companion::checklist::Checklist;
use poe2_companion::models::{clean_mod_text, ExchangeResponse, League, StashLine};
use crate::build_view::{BuildView, Market};
use crate::tree_view::TreeView;
use std::path::PathBuf;
use std::sync::{mpsc, Arc};

const GOLD: Color32 = Color32::from_rgb(201, 162, 39);
const GREEN: Color32 = Color32::from_rgb(110, 190, 120);
const RED: Color32 = Color32::from_rgb(210, 90, 90);
const MUTED: Color32 = Color32::from_rgb(140, 132, 150);

/// Resultado de una tarea en segundo plano; descarta resultados obsoletos.
struct Loader<T> {
    rx: Option<mpsc::Receiver<Result<T, String>>>,
    data: Option<T>,
    error: Option<String>,
    key: String,
}

impl<T: Send + 'static> Loader<T> {
    fn new() -> Self {
        Self { rx: None, data: None, error: None, key: String::new() }
    }

    fn start(&mut self, ctx: &egui::Context, key: String, job: impl FnOnce() -> Result<T, String> + Send + 'static) {
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(job());
            ctx.request_repaint();
        });
        self.rx = Some(rx);
        self.key = key;
        self.error = None;
    }

    fn poll(&mut self) {
        if let Some(rx) = &self.rx {
            if let Ok(result) = rx.try_recv() {
                self.rx = None;
                match result {
                    Ok(v) => self.data = Some(v),
                    Err(e) => {
                        self.data = None;
                        self.error = Some(e);
                    }
                }
            }
        }
    }

    fn loading(&self) -> bool {
        self.rx.is_some()
    }
}

#[derive(PartialEq, Clone, Copy)]
enum Tab {
    Economy,
    Calculator,
    Checklist,
    Search,
    Tree,
    BuildFilter,
}

struct SearchData {
    primary: String,
    lines: Vec<(String, StashLine)>,
}

pub struct App {
    client: Arc<Client>,
    tab: Tab,
    leagues: Loader<Vec<League>>,
    league: String,
    // Economía
    economy: Loader<ExchangeResponse>,
    eco_kind: usize,
    eco_unit: String,
    eco_filter: String,
    // Calculadora
    currency: Loader<ExchangeResponse>,
    conv_amount: f64,
    conv_from: String,
    conv_to: String,
    craft_unit: String,
    craft_cost: f64,
    craft_chance: f64,
    // Checklist
    checklist: Checklist,
    checklist_path: PathBuf,
    selected: usize,
    new_char: String,
    new_task: String,
    // Buscador
    search: Loader<SearchData>,
    query: String,
    tree: Option<TreeView>,
    build_view: Option<BuildView>,
}

fn style(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.panel_fill = Color32::from_rgb(16, 13, 22);
    v.window_fill = Color32::from_rgb(22, 18, 30);
    v.extreme_bg_color = Color32::from_rgb(10, 8, 15);
    v.faint_bg_color = Color32::from_rgb(24, 20, 33);
    v.selection.bg_fill = Color32::from_rgb(110, 85, 20);
    v.selection.stroke.color = GOLD;
    v.hyperlink_color = GOLD;
    v.widgets.hovered.bg_stroke.color = GOLD;
    v.widgets.active.bg_stroke.color = GOLD;
    ctx.set_visuals(v);
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        style(&cc.egui_ctx);
        let dir = data_dir();
        let client = Arc::new(Client::new(Cache::new(dir.join("cache"))));
        let checklist_path = dir.join("checklist.json");
        let mut leagues = Loader::new();
        let c = client.clone();
        leagues.start(&cc.egui_ctx, "leagues".into(), move || c.leagues());
        Self {
            client,
            tab: Tab::Economy,
            leagues,
            league: String::new(),
            economy: Loader::new(),
            eco_kind: 0,
            eco_unit: String::new(),
            eco_filter: String::new(),
            currency: Loader::new(),
            conv_amount: 1.0,
            conv_from: "divine".into(),
            conv_to: "exalted".into(),
            craft_unit: "exalted".into(),
            craft_cost: 1.0,
            craft_chance: 25.0,
            checklist: Checklist::load(&checklist_path),
            checklist_path,
            selected: 0,
            new_char: String::new(),
            new_task: String::new(),
            search: Loader::new(),
            query: String::new(),
            tree: None,
            build_view: None,
        }
    }

    fn save(&self) {
        let _ = self.checklist.save(&self.checklist_path);
    }

    fn ensure_economy(&mut self, ctx: &egui::Context) {
        let kind = EXCHANGE_TYPES[self.eco_kind].0;
        let key = format!("{}|{kind}", self.league);
        if self.economy.key != key {
            let (c, l) = (self.client.clone(), self.league.clone());
            self.economy.start(ctx, key, move || c.exchange(&l, kind));
        }
    }

    fn ensure_currency(&mut self, ctx: &egui::Context) {
        if self.currency.key != self.league {
            let (c, l) = (self.client.clone(), self.league.clone());
            self.currency.start(ctx, self.league.clone(), move || c.exchange(&l, "Currency"));
        }
    }

    fn ensure_search(&mut self, ctx: &egui::Context) {
        if self.search.key != self.league {
            let (c, l) = (self.client.clone(), self.league.clone());
            self.search.start(ctx, self.league.clone(), move || {
                let mut primary = String::new();
                let mut lines = Vec::new();
                let mut last_err = None;
                for (kind, label) in STASH_TYPES {
                    match c.stash(&l, kind) {
                        Ok(r) => {
                            if primary.is_empty() {
                                primary = r.core.primary.clone();
                            }
                            lines.extend(r.lines.into_iter().map(|x| (label.to_string(), x)));
                        }
                        Err(e) => last_err = Some(e),
                    }
                }
                match (lines.is_empty(), last_err) {
                    (true, Some(e)) => Err(e),
                    _ => {
                        lines.sort_by(|a, b| b.1.primary_value.total_cmp(&a.1.primary_value));
                        Ok(SearchData { primary, lines })
                    }
                }
            });
        }
    }

    fn header(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("PoE 2 Companion").color(GOLD).heading());
            ui.add_space(16.0);
            for (tab, label) in [
                (Tab::Economy, "Economía"),
                (Tab::Calculator, "Calculadora"),
                (Tab::Checklist, "Checklist"),
                (Tab::Search, "Buscador"),
                (Tab::Tree, "Árbol de pasivas"),
                (Tab::BuildFilter, "Build y filtro"),
            ] {
                ui.selectable_value(&mut self.tab, tab, label);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if self.leagues.loading() {
                    ui.spinner();
                }
                let names: Vec<String> = self
                    .leagues
                    .data
                    .iter()
                    .flatten()
                    .map(|l| l.id.clone())
                    .collect();
                egui::ComboBox::from_id_salt("league")
                    .selected_text(if self.league.is_empty() { "Liga…" } else { &self.league })
                    .show_ui(ui, |ui| {
                        for n in names {
                            ui.selectable_value(&mut self.league, n.clone(), n);
                        }
                    });
                ui.label("Liga:");
            });
        });
    }

    fn economy_tab(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("kind")
                .selected_text(EXCHANGE_TYPES[self.eco_kind].1)
                .show_ui(ui, |ui| {
                    for (i, (_, label)) in EXCHANGE_TYPES.iter().enumerate() {
                        ui.selectable_value(&mut self.eco_kind, i, *label);
                    }
                });
            ui.label("Buscar:");
            ui.text_edit_singleline(&mut self.eco_filter);
            if let Some(d) = &self.economy.data {
                if self.eco_unit.is_empty() {
                    self.eco_unit = d.core.primary.clone();
                }
                ui.label("Unidad:");
                let mut ids = vec![d.core.primary.clone()];
                ids.extend(d.core.rates.keys().cloned());
                ids.sort();
                egui::ComboBox::from_id_salt("unit")
                    .selected_text(d.name_of(&self.eco_unit))
                    .show_ui(ui, |ui| {
                        for id in ids {
                            let name = d.name_of(&id);
                            ui.selectable_value(&mut self.eco_unit, id, name);
                        }
                    });
            }
            if self.economy.loading() {
                ui.spinner();
            }
        });
        ui.separator();
        if let Some(e) = &self.economy.error {
            ui.colored_label(RED, e);
        }
        let Some(d) = &self.economy.data else { return };
        let factor = d.core.rates.get(&self.eco_unit).copied().unwrap_or(1.0);
        let filter = self.eco_filter.to_lowercase();
        let mut rows: Vec<_> = d
            .lines
            .iter()
            .map(|l| (d.name_of(&l.id), l))
            .filter(|(n, _)| filter.is_empty() || n.to_lowercase().contains(&filter))
            .collect();
        rows.sort_by(|a, b| b.1.primary_value.total_cmp(&a.1.primary_value));
        egui::ScrollArea::vertical().show(ui, |ui| {
            egui::Grid::new("eco").striped(true).num_columns(3).spacing([28.0, 6.0]).show(ui, |ui| {
                for h in ["Objeto", "Precio", "Tendencia 7d"] {
                    ui.label(RichText::new(h).color(GOLD).strong());
                }
                ui.end_row();
                for (name, l) in rows {
                    ui.label(name);
                    ui.label(fmt_price(l.primary_value * factor));
                    trend(ui, l.sparkline.as_ref().and_then(|s| s.total_change));
                    ui.end_row();
                }
            });
        });
    }

    fn calculator_tab(&mut self, ui: &mut egui::Ui) {
        if let Some(e) = &self.currency.error {
            ui.colored_label(RED, e);
        }
        let Some(d) = &self.currency.data else {
            ui.spinner();
            return;
        };
        let table = PriceTable::from_exchange(d);
        if table.is_empty() {
            ui.label("Sin precios para esta liga.");
            return;
        }
        let ids = table.ids_by_value();
        ui.heading("Conversor de divisas");
        ui.horizontal(|ui| {
            ui.add(egui::DragValue::new(&mut self.conv_amount).speed(0.1).range(0.0..=1e9));
            currency_combo(ui, "from", &table, &ids, &mut self.conv_from);
            ui.label("→");
            currency_combo(ui, "to", &table, &ids, &mut self.conv_to);
            match table.convert(self.conv_amount, &self.conv_from, &self.conv_to) {
                Some(v) => ui.label(RichText::new(format!("= {}", fmt_price(v))).color(GOLD).strong()),
                None => ui.label("—"),
            };
        });
        ui.add_space(18.0);
        ui.heading("Coste de crafteo");
        ui.label(RichText::new("Para un crafteo que se repite hasta salir bien.").color(MUTED));
        ui.horizontal(|ui| {
            ui.label("Coste por intento:");
            ui.add(egui::DragValue::new(&mut self.craft_cost).speed(0.1).range(0.0..=1e9));
            currency_combo(ui, "craft", &table, &ids, &mut self.craft_unit);
            ui.label("Probabilidad de éxito:");
            ui.add(egui::DragValue::new(&mut self.craft_chance).speed(0.1).range(0.0..=100.0).suffix(" %"));
        });
        match craft_estimate(self.craft_cost, self.craft_chance / 100.0) {
            Some(e) => {
                let unit = table.name(&self.craft_unit);
                let prim = table.primary();
                let in_prim = |cost: f64| table.convert(cost, &self.craft_unit, prim).unwrap_or(0.0);
                egui::Grid::new("craft").num_columns(3).spacing([24.0, 6.0]).show(ui, |ui| {
                    ui.label("");
                    ui.label(RichText::new("Intentos").color(GOLD));
                    ui.label(RichText::new("Coste").color(GOLD));
                    ui.end_row();
                    ui.label("Esperado (media)");
                    ui.label(format!("{:.1}", e.expected_attempts));
                    ui.label(format!("{} ({} {})", fmt_price(e.expected_cost) + " " + unit, fmt_price(in_prim(e.expected_cost)), table.name(prim)));
                    ui.end_row();
                    ui.label("Con 90 % de seguridad");
                    ui.label(e.attempts_90.to_string());
                    ui.label(format!("{} ({} {})", fmt_price(e.cost_90) + " " + unit, fmt_price(in_prim(e.cost_90)), table.name(prim)));
                    ui.end_row();
                });
            }
            None => {
                ui.colored_label(RED, "La probabilidad debe estar entre 0 y 100 %.");
            }
        }
    }

    fn checklist_tab(&mut self, ui: &mut egui::Ui) {
        let mut changed = false;
        ui.horizontal(|ui| {
            ui.label("Nuevo personaje:");
            let r = ui.text_edit_singleline(&mut self.new_char);
            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if (ui.button("Añadir").clicked() || enter) && self.checklist.add_character(&self.new_char) {
                self.selected = self.checklist.characters.len() - 1;
                self.new_char.clear();
                changed = true;
            }
        });
        ui.separator();
        if self.checklist.characters.is_empty() {
            ui.label(RichText::new("Aún no hay personajes. Añade uno para empezar.").color(MUTED));
        } else {
            self.selected = self.selected.min(self.checklist.characters.len() - 1);
            let mut remove = None;
            ui.columns(2, |cols| {
                for (i, c) in self.checklist.characters.iter().enumerate() {
                    let (d, t) = c.progress();
                    cols[0].selectable_value(&mut self.selected, i, format!("{}  ({d}/{t})", c.name));
                }
                let ch = &mut self.checklist.characters[self.selected];
                let (d, t) = ch.progress();
                cols[1].label(RichText::new(&ch.name).color(GOLD).heading());
                cols[1].add(egui::ProgressBar::new(d as f32 / t.max(1) as f32).text(format!("{d}/{t}")));
                let mut del_task = None;
                for (i, task) in ch.tasks.iter_mut().enumerate() {
                    cols[1].horizontal(|ui| {
                        changed |= ui.checkbox(&mut task.done, &task.text).changed();
                        if ui.small_button("✕").clicked() {
                            del_task = Some(i);
                        }
                    });
                }
                if let Some(i) = del_task {
                    ch.tasks.remove(i);
                    changed = true;
                }
                cols[1].horizontal(|ui| {
                    ui.text_edit_singleline(&mut self.new_task);
                    if ui.button("Añadir tarea").clicked() && ch.add_task(&self.new_task) {
                        self.new_task.clear();
                        changed = true;
                    }
                });
                cols[1].horizontal(|ui| {
                    if ui.button("Reiniciar").clicked() {
                        ch.reset();
                        changed = true;
                    }
                    if ui.button("Eliminar personaje").clicked() {
                        remove = Some(self.selected);
                    }
                });
            });
            if let Some(i) = remove {
                self.checklist.characters.remove(i);
                changed = true;
            }
        }
        if changed {
            self.save();
        }
    }

    fn search_tab(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label("Buscar objeto único, base o modificador:");
            ui.text_edit_singleline(&mut self.query);
            if self.search.loading() {
                ui.spinner();
            }
        });
        ui.separator();
        if let Some(e) = &self.search.error {
            ui.colored_label(RED, e);
        }
        let Some(d) = &self.search.data else { return };
        let q = self.query.to_lowercase();
        let hits: Vec<_> = d
            .lines
            .iter()
            .filter(|(_, l)| q.is_empty() || matches_query(l, &q))
            .take(150)
            .collect();
        ui.label(RichText::new(format!("{} resultados (máx. 150) · precios en {}", hits.len(), d.primary)).color(MUTED));
        egui::ScrollArea::vertical().show(ui, |ui| {
            for (cat, l) in hits {
                egui::CollapsingHeader::new(format!("{}  ·  {}", l.name, fmt_price(l.primary_value)))
                    .id_salt((&l.name, &l.base_type, cat))
                    .show(ui, |ui| {
                        ui.label(RichText::new(format!("{cat} · {}", l.base_type)).color(MUTED));
                        if let Some(lv) = l.level_required {
                            ui.label(format!("Nivel requerido: {lv}"));
                        }
                        if let Some(n) = l.listing_count {
                            ui.label(format!("Anuncios: {n}"));
                        }
                        for m in l.implicit_modifiers.iter().chain(&l.explicit_modifiers) {
                            ui.label(clean_mod_text(&m.text));
                        }
                    });
            }
        });
    }
}

fn matches_query(l: &StashLine, q: &str) -> bool {
    l.name.to_lowercase().contains(q)
        || l.base_type.to_lowercase().contains(q)
        || l.implicit_modifiers
            .iter()
            .chain(&l.explicit_modifiers)
            .any(|m| clean_mod_text(&m.text).to_lowercase().contains(q))
}

fn currency_combo(ui: &mut egui::Ui, id: &str, table: &PriceTable, ids: &[String], value: &mut String) {
    egui::ComboBox::from_id_salt(id)
        .selected_text(table.name(value))
        .show_ui(ui, |ui| {
            for i in ids {
                ui.selectable_value(value, i.clone(), table.name(i));
            }
        });
}

fn trend(ui: &mut egui::Ui, change: Option<f64>) {
    match change {
        Some(c) if c > 0.0 => ui.colored_label(GREEN, format!("▲ {c:.1} %")),
        Some(c) if c < 0.0 => ui.colored_label(RED, format!("▼ {:.1} %", c.abs())),
        Some(_) => ui.colored_label(MUTED, "= 0 %"),
        None => ui.colored_label(MUTED, "—"),
    };
}

fn fmt_price(v: f64) -> String {
    if v >= 100.0 {
        format!("{v:.0}")
    } else if v >= 1.0 {
        format!("{v:.2}")
    } else {
        format!("{v:.4}")
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Al cerrar la ventana se sale del proceso sin esperar al cierre del contexto gráfico.
        if ctx.input(|i| i.viewport().close_requested()) {
            std::process::exit(0);
        }
        self.leagues.poll();
        self.economy.poll();
        self.currency.poll();
        self.search.poll();
        if self.league.is_empty() {
            if let Some(first) = self.leagues.data.as_ref().and_then(|l| l.first()) {
                self.league = first.id.clone();
            }
        }
        if !self.league.is_empty() {
            match self.tab {
                Tab::Economy => self.ensure_economy(ctx),
                Tab::Calculator => self.ensure_currency(ctx),
                Tab::Search => self.ensure_search(ctx),
                Tab::BuildFilter => {
                    self.ensure_currency(ctx);
                    self.ensure_search(ctx);
                }
                Tab::Checklist | Tab::Tree => {}
            }
        }
        egui::TopBottomPanel::top("top").show(ctx, |ui| {
            ui.add_space(6.0);
            self.header(ui);
            ui.add_space(6.0);
        });
        egui::CentralPanel::default().show(ctx, |ui| {
            if let Some(e) = &self.leagues.error {
                ui.colored_label(RED, e);
            }
            match self.tab {
                Tab::Economy => self.economy_tab(ui),
                Tab::Calculator => self.calculator_tab(ui),
                Tab::Checklist => self.checklist_tab(ui),
                Tab::Search => self.search_tab(ui),
                Tab::Tree => self.tree.get_or_insert_with(TreeView::new).show(ui),
                Tab::BuildFilter => {
                    let (primary, uniques) = match &self.search.data {
                        Some(d) => (d.primary.as_str(), d.lines.as_slice()),
                        None => ("", &[][..]),
                    };
                    let market = Market { primary, uniques, currency: self.currency.data.as_ref() };
                    self.build_view.get_or_insert_with(BuildView::new).show(ui, &market);
                }
            }
            ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                ui.label(RichText::new("Datos: poe.ninja · proyecto no oficial, sin relación con Grinding Gear Games").small().color(MUTED));
            });
        });
    }
}
