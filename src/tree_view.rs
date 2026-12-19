//! Pestaña del árbol de pasivas: dibujo con zoom y arrastre, búsqueda y builds.

use eframe::egui::{self, Color32, Pos2, RichText, Sense, Stroke, Vec2};
use poe2_companion::cache::data_dir;
use poe2_companion::planner::{delete_build, list_builds, load_build, save_build, Planner};
use poe2_companion::stats::{aggregate, node_lines};
use poe2_companion::tree::{Kind, Node, Tree};
use std::path::PathBuf;

const GOLD: Color32 = Color32::from_rgb(201, 162, 39);
const MUTED: Color32 = Color32::from_rgb(140, 132, 150);
const RED: Color32 = Color32::from_rgb(210, 90, 90);
const EDGE: Color32 = Color32::from_rgb(52, 46, 66);
const NODE: Color32 = Color32::from_rgb(88, 80, 110);
const FIT_SCALE: f32 = 0.0165;

pub struct TreeView {
    tree: Tree,
    planner: Planner,
    center: Pos2,
    scale: f32,
    query: String,
    results: Vec<u32>,
    build_name: String,
    builds_dir: PathBuf,
    builds: Vec<String>,
    message: Option<(bool, String)>,
}

impl TreeView {
    pub fn new() -> Self {
        let tree = Tree::bundled();
        let planner = Planner::new(&tree, 0).expect("el árbol tiene inicio de clase");
        let builds_dir = data_dir().join("builds");
        let builds = list_builds(&builds_dir);
        Self {
            tree,
            planner,
            center: Pos2::ZERO,
            scale: FIT_SCALE,
            query: String::new(),
            results: Vec::new(),
            build_name: String::new(),
            builds_dir,
            builds,
            message: None,
        }
    }

    fn focus(&mut self, id: u32) {
        if let Some(n) = self.tree.get(id) {
            self.center = Pos2::new(n.x, n.y);
            self.scale = self.scale.max(0.12);
        }
    }

    fn set_class(&mut self, class: usize) {
        if let Some(p) = Planner::new(&self.tree, class) {
            self.planner = p;
            self.focus(self.planner.start());
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui) {
        egui::SidePanel::right("tree_side").default_width(300.0).show_inside(ui, |ui| self.side(ui));
        self.canvas(ui);
    }

    fn side(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label("Clase:");
            let mut class = self.planner.class();
            egui::ComboBox::from_id_salt("tree_class")
                .selected_text(&self.tree.classes[class])
                .show_ui(ui, |ui| {
                    for (i, c) in self.tree.classes.iter().enumerate() {
                        ui.selectable_value(&mut class, i, c);
                    }
                });
            if class != self.planner.class() {
                self.set_class(class);
            }
        });
        let c = self.planner.counts(&self.tree);
        ui.label(RichText::new(format!("Pasivas: {}   Ascendencia: {}", c.passive, c.ascendancy)).color(GOLD));
        if self.planner.ascendancies(&self.tree).len() > 1 {
            ui.colored_label(RED, "Hay más de una ascendencia asignada.");
        }
        ui.horizontal(|ui| {
            if ui.button("Centrar").clicked() {
                self.focus(self.planner.start());
            }
            if ui.button("Ver todo").clicked() {
                self.center = Pos2::ZERO;
                self.scale = FIT_SCALE;
            }
            if ui.button("Reiniciar").clicked() {
                self.planner.clear();
            }
        });
        if let Some((ok, m)) = &self.message {
            ui.colored_label(if *ok { GOLD } else { RED }, m);
        }
        ui.separator();
        ui.label(RichText::new("Buscar nodo").color(GOLD).strong());
        if ui.text_edit_singleline(&mut self.query).changed() {
            self.results = self.tree.search(&self.query).iter().take(40).map(|n| n.id).collect();
        }
        egui::ScrollArea::vertical().id_salt("results").max_height(120.0).show(ui, |ui| {
            let mut go = None;
            for id in &self.results {
                if let Some(n) = self.tree.get(*id) {
                    if ui.small_button(&n.name).clicked() {
                        go = Some(*id);
                    }
                }
            }
            if let Some(id) = go {
                self.focus(id);
            }
        });
        ui.separator();
        ui.label(RichText::new("Builds").color(GOLD).strong());
        ui.horizontal(|ui| {
            ui.text_edit_singleline(&mut self.build_name);
            if ui.button("Guardar").clicked() {
                // conserva únicos y notas si el build ya existía
                let mut build = self.planner.to_build();
                if let Ok(old) = load_build(&self.builds_dir, &self.build_name) {
                    build.uniques = old.uniques;
                    build.notes = old.notes;
                    build.gear = old.gear;
                }
                self.message = Some(match save_build(&self.builds_dir, &self.build_name, &build) {
                    Ok(()) => (true, "Build guardado".into()),
                    Err(e) => (false, e),
                });
                self.builds = list_builds(&self.builds_dir);
            }
        });
        let mut action = None;
        for name in &self.builds {
            ui.horizontal(|ui| {
                ui.label(name);
                if ui.small_button("Cargar").clicked() {
                    action = Some((name.clone(), false));
                }
                if ui.small_button("✕").clicked() {
                    action = Some((name.clone(), true));
                }
            });
        }
        match action {
            Some((name, true)) => {
                delete_build(&self.builds_dir, &name);
                self.builds = list_builds(&self.builds_dir);
            }
            Some((name, false)) => {
                match load_build(&self.builds_dir, &name)
                    .and_then(|b| Planner::from_build(&self.tree, &b).ok_or_else(|| "Clase desconocida".to_string()))
                {
                    Ok(p) => {
                        self.planner = p;
                        self.build_name = name;
                        self.message = None;
                    }
                    Err(e) => self.message = Some((false, e)),
                }
            }
            None => {}
        }
        ui.separator();
        ui.label(RichText::new("Estadísticas").color(GOLD).strong());
        egui::ScrollArea::vertical().id_salt("stats").show(ui, |ui| {
            let ids: Vec<u32> = self.planner.allocated().iter().copied().collect();
            for t in aggregate(node_lines(&self.tree, &ids)) {
                ui.label(t.display());
            }
        });
    }

    fn canvas(&mut self, ui: &mut egui::Ui) {
        let (resp, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        let rect = resp.rect;
        if resp.dragged() {
            self.center -= resp.drag_delta() / self.scale;
        }
        if resp.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll != 0.0 {
                let before = resp.hover_pos().map(|p| to_tree(p, rect, self.center, self.scale));
                self.scale = (self.scale * (scroll * 0.0015).exp()).clamp(0.008, 0.6);
                if let (Some(b), Some(p)) = (before, resp.hover_pos()) {
                    // mantiene fijo el punto bajo el cursor
                    let after = to_tree(p, rect, self.center, self.scale);
                    self.center += b - after;
                }
            }
        }
        painter.rect_filled(rect, 0.0, Color32::from_rgb(10, 8, 15));
        let painter = painter.with_clip_rect(rect);
        let (c, s) = (self.center, self.scale);
        let view = rect.expand(40.0);
        let sp = |n: &Node| to_screen(n.x, n.y, rect, c, s);

        for n in self.tree.iter() {
            let a = sp(n);
            for &o in &n.adj {
                if o < n.id {
                    continue;
                }
                let Some(m) = self.tree.get(o) else { continue };
                let b = sp(m);
                if !view.contains(a) && !view.contains(b) {
                    continue;
                }
                let on = self.planner.is_allocated(n.id) && self.planner.is_allocated(o);
                let stroke = if on { Stroke::new(2.5_f32, GOLD) } else { Stroke::new(1.0_f32, EDGE) };
                painter.line_segment([a, b], stroke);
            }
        }
        let mut hover: Option<&Node> = None;
        let mut best = f32::MAX;
        let pointer = resp.hover_pos();
        let query = self.query.trim().to_lowercase();
        for n in self.tree.iter() {
            let p = sp(n);
            if !view.contains(p) || (n.kind == Kind::Mastery && n.stats.is_empty()) {
                continue;
            }
            let (units, min_px) = match n.kind {
                Kind::Small | Kind::Mastery => (55.0, 1.6),
                Kind::Notable | Kind::Socket => (90.0, 2.8),
                Kind::Keystone | Kind::Start => (140.0, 4.0),
            };
            let r = (units * s).max(min_px);
            let on = self.planner.is_allocated(n.id);
            let color = if on {
                GOLD
            } else if n.kind == Kind::Mastery {
                Color32::from_rgb(60, 56, 78)
            } else if n.ascendancy.is_some() {
                Color32::from_rgb(110, 90, 150)
            } else {
                NODE
            };
            painter.circle_filled(p, r, color);
            if !query.is_empty() && matches_node(n, &query) {
                painter.circle_stroke(p, r + 4.0, Stroke::new(1.5_f32, Color32::from_rgb(90, 200, 230)));
            }
            if let Some(m) = pointer {
                let d = p.distance(m);
                if d <= r.max(6.0) && d < best && n.allocatable() {
                    best = d;
                    hover = Some(n);
                }
            }
        }
        if let Some(n) = hover {
            if resp.clicked() {
                let id = n.id;
                self.message = self.planner.toggle(&self.tree, id).err().map(|e| (false, e));
            }
            let allocated = self.planner.is_allocated(n.id);
            resp.on_hover_ui_at_pointer(|ui| {
                ui.label(RichText::new(&n.name).color(GOLD).strong());
                if n.kind != Kind::Small {
                    ui.label(RichText::new(format!("{:?}", n.kind)).color(MUTED));
                }
                for st in &n.stats {
                    ui.label(st);
                }
                ui.label(RichText::new(if allocated { "Clic: quitar" } else { "Clic: asignar camino" }).color(MUTED));
            });
        }
    }
}

fn matches_node(n: &Node, q: &str) -> bool {
    n.name.to_lowercase().contains(q) || n.stats.iter().any(|s| s.to_lowercase().contains(q))
}

fn to_screen(x: f32, y: f32, rect: egui::Rect, center: Pos2, scale: f32) -> Pos2 {
    rect.center() + (Vec2::new(x, y) - center.to_vec2()) * scale
}

fn to_tree(p: Pos2, rect: egui::Rect, center: Pos2, scale: f32) -> Vec2 {
    (p - rect.center()) / scale + center.to_vec2()
}
