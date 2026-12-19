//! Pestaña «Build y filtro»: únicos buscados, estadísticas y filtro de botín del build.

use eframe::egui::{self, Color32, RichText};
use poe2_companion::cache::data_dir;
use poe2_companion::calc::PriceTable;
use poe2_companion::filter::{generate, main_attributes, Currency, FilterSpec};
use poe2_companion::models::{ExchangeResponse, StashLine};
use poe2_companion::planner::{list_builds, load_build, save_build, Build, UniqueRef};
use poe2_companion::stats::{aggregate, attributes, node_lines};
use poe2_companion::tree::Tree;
use std::path::{Path, PathBuf};

const GOLD: Color32 = Color32::from_rgb(201, 162, 39);
const MUTED: Color32 = Color32::from_rgb(140, 132, 150);
const RED: Color32 = Color32::from_rgb(210, 90, 90);

/// Datos de mercado que la pestaña necesita de la app.
pub struct Market<'a> {
    pub primary: &'a str,
    pub uniques: &'a [(String, StashLine)],
    pub currency: Option<&'a ExchangeResponse>,
}

pub struct BuildView {
    tree: Tree,
    dir: PathBuf,
    names: Vec<String>,
    selected: Option<String>,
    build: Build,
    query: String,
    currency_min: f64,
    min_ilvl: u32,
    bases: Option<[bool; 3]>,
    message: Option<(bool, String)>,
}

impl BuildView {
    pub fn new() -> Self {
        let dir = data_dir().join("builds");
        let names = list_builds(&dir);
        Self {
            tree: Tree::bundled(),
            dir,
            names,
            selected: None,
            build: Build::default(),
            query: String::new(),
            currency_min: 1.0,
            min_ilvl: 82,
            bases: None,
            message: None,
        }
    }

    fn select(&mut self, name: &str) {
        match load_build(&self.dir, name) {
            Ok(b) => {
                self.build = b;
                self.selected = Some(name.to_string());
                self.bases = None;
                self.message = None;
            }
            Err(e) => self.message = Some((false, e)),
        }
    }

    fn persist(&mut self) {
        if let Some(n) = &self.selected {
            if let Err(e) = save_build(&self.dir, n, &self.build) {
                self.message = Some((false, e));
            }
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, market: &Market) {
        ui.horizontal(|ui| {
            ui.label("Build:");
            let shown = self.selected.clone().unwrap_or_else(|| "— elige uno —".into());
            let mut pick = None;
            egui::ComboBox::from_id_salt("bf_build").selected_text(shown).show_ui(ui, |ui| {
                for n in &self.names {
                    if ui.selectable_label(self.selected.as_deref() == Some(n), n).clicked() {
                        pick = Some(n.clone());
                    }
                }
            });
            if let Some(n) = pick {
                self.select(&n);
            }
            if ui.button("Actualizar lista").clicked() {
                self.names = list_builds(&self.dir);
            }
        });
        if let Some((ok, m)) = &self.message {
            ui.colored_label(if *ok { GOLD } else { RED }, m);
        }
        if self.selected.is_none() {
            ui.add_space(8.0);
            ui.label(RichText::new("Guarda un build en «Árbol de pasivas» y elígelo aquí para ver sus estadísticas y generar el filtro.").color(MUTED));
            return;
        }
        ui.separator();
        egui::SidePanel::right("bf_stats").default_width(340.0).show_inside(ui, |ui| self.stats_panel(ui));
        egui::ScrollArea::vertical().show(ui, |ui| {
            self.uniques_panel(ui, market);
            ui.separator();
            self.filter_panel(ui, market);
        });
    }

    fn lines(&self) -> Vec<&str> {
        node_lines(&self.tree, &self.build.allocated)
    }

    fn stats_panel(&mut self, ui: &mut egui::Ui) {
        let lines = self.lines();
        let a = attributes(self.build.class, &lines);
        ui.label(RichText::new("Atributos (clase + árbol)").color(GOLD).strong());
        ui.label(format!("Fuerza {}   Destreza {}   Inteligencia {}", a.strength, a.dexterity, a.intelligence));
        if a.free > 0 {
            ui.label(RichText::new(format!("+{} puntos libres a repartir a elección", a.free)).color(MUTED));
        }
        ui.label(RichText::new("No incluye objetos ni gemas.").small().color(MUTED));
        ui.separator();
        ui.label(RichText::new(format!("{} nodos · totales del árbol", self.build.allocated.len())).color(GOLD).strong());
        let totals = aggregate(lines);
        egui::ScrollArea::vertical().id_salt("bf_totals").show(ui, |ui| {
            for t in totals {
                ui.label(t.display());
            }
        });
    }

    fn uniques_panel(&mut self, ui: &mut egui::Ui, market: &Market) {
        ui.label(RichText::new("Únicos del build").color(GOLD).strong());
        let price = |name: &str| market.uniques.iter().find(|(_, l)| l.name == name).map(|(_, l)| l.primary_value);
        let mut remove = None;
        let mut total = 0.0;
        for (i, u) in self.build.uniques.iter().enumerate() {
            ui.horizontal(|ui| {
                let p = price(&u.name);
                total += p.unwrap_or(0.0);
                ui.label(format!("{}  ·  {}", u.name, u.base));
                ui.label(RichText::new(p.map_or("sin precio".into(), |v| format!("{v:.2} {}", market.primary))).color(MUTED));
                if ui.small_button("✕").clicked() {
                    remove = Some(i);
                }
            });
        }
        if let Some(i) = remove {
            self.build.uniques.remove(i);
            self.persist();
        }
        if !self.build.uniques.is_empty() {
            ui.label(RichText::new(format!("Coste estimado: {total:.2} {}", market.primary)).color(GOLD));
        }
        ui.horizontal(|ui| {
            ui.label("Añadir único:");
            ui.text_edit_singleline(&mut self.query);
        });
        if market.uniques.is_empty() {
            ui.label(RichText::new("Cargando precios de poe.ninja…").color(MUTED));
        }
        let q = self.query.trim().to_lowercase();
        if q.len() >= 2 {
            let mut add = None;
            for (_, l) in market.uniques.iter().filter(|(_, l)| l.name.to_lowercase().contains(&q)).take(8) {
                if ui.small_button(format!("+ {}  ·  {}", l.name, l.base_type)).clicked() {
                    add = Some(UniqueRef { name: l.name.clone(), base: l.base_type.clone() });
                }
            }
            if let Some(u) = add {
                if !self.build.uniques.contains(&u) {
                    self.build.uniques.push(u);
                    self.persist();
                }
            }
        }
        ui.label("Notas:");
        if ui.add(egui::TextEdit::multiline(&mut self.build.notes).desired_rows(3).desired_width(f32::INFINITY)).lost_focus() {
            self.persist();
        }
    }

    fn filter_panel(&mut self, ui: &mut egui::Ui, market: &Market) {
        ui.label(RichText::new("Filtro de botín").color(GOLD).strong());
        ui.label(
            RichText::new("Resalta en el juego, con el sistema oficial de filtros, lo que le sirve a este build. La app no lee ni modifica el juego.")
                .small()
                .color(MUTED),
        );
        let lines = self.lines();
        let auto = main_attributes(&attributes(self.build.class, &lines));
        let bases = self.bases.get_or_insert(auto);
        ui.horizontal(|ui| {
            ui.label("Bases de armadura:");
            ui.checkbox(&mut bases[0], "Fuerza");
            ui.checkbox(&mut bases[1], "Destreza");
            ui.checkbox(&mut bases[2], "Inteligencia");
        });
        ui.horizontal(|ui| {
            ui.label("Nivel de objeto mínimo:");
            ui.add(egui::DragValue::new(&mut self.min_ilvl).range(1..=100));
            ui.label(format!("Divisas desde ({}):", market.primary));
            ui.add(egui::DragValue::new(&mut self.currency_min).speed(0.1).range(0.0..=100_000.0));
        });
        let bases = *bases;
        if ui.button("Guardar filtro").clicked() {
            let spec = self.spec(market, bases);
            let name = format!("{}.filter", self.selected.clone().unwrap_or_default());
            self.message = Some(match write_filter(&name, &generate(&spec)) {
                Ok(p) => (true, format!("Filtro guardado en {}. En el juego: Opciones › Juego › Filtro de botín (y Recargar).", p.display())),
                Err(e) => (false, e),
            });
        }
    }

    fn spec(&self, market: &Market, bases: [bool; 3]) -> FilterSpec {
        let currencies = market
            .currency
            .map(|r| {
                let table = PriceTable::from_exchange(r);
                table.ids_by_value().into_iter().filter_map(|id| Some(Currency { name: table.name(&id).to_string(), value: table.value_of(&id)? })).collect()
            })
            .unwrap_or_default();
        FilterSpec {
            title: self.selected.clone().unwrap_or_default(),
            unique_bases: self.build.uniques.iter().map(|u| (u.name.clone(), u.base.clone())).collect(),
            currencies,
            currency_min: self.currency_min,
            bases,
            min_item_level: self.min_ilvl,
        }
    }
}

/// Carpeta de filtros del juego si existe; si no, una carpeta propia de la app.
fn filters_dir() -> PathBuf {
    let home = std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_default();
    [home.join("Documents"), home.join("OneDrive").join("Documents"), home.join("Documentos")]
        .into_iter()
        .map(|d| d.join("My Games").join("Path of Exile 2"))
        .find(|d| d.is_dir())
        .unwrap_or_else(|| data_dir().join("filters"))
}

fn write_filter(file: &str, text: &str) -> Result<PathBuf, String> {
    let file: String = file.chars().filter(|c| !matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')).collect();
    let dir = filters_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path: &Path = &dir;
    let path = path.join(file);
    std::fs::write(&path, text).map_err(|e| e.to_string())?;
    Ok(path)
}
