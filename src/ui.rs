use crate::desinstalar::*;
use crate::proteccion::*;
use crate::*;
use eframe::egui::{self, Align, Align2, Color32, FontId, Layout, Pos2, Rect, RichText, Sense, Stroke};
use std::f32::consts::{FRAC_PI_2, TAU};

// Paleta: neutros + un solo acento.
const BG: Color32 = Color32::from_rgb(11, 12, 15);
const NAV: Color32 = Color32::from_rgb(15, 16, 20);
const SUPERFICIE: Color32 = Color32::from_rgb(20, 22, 27);
const SUPERFICIE2: Color32 = Color32::from_rgb(28, 31, 38);
const LINEA: Color32 = Color32::from_rgb(38, 42, 50);
const USADO: Color32 = Color32::from_rgb(74, 80, 93);
const TEXTO: Color32 = Color32::from_rgb(236, 238, 242);
const SUAVE: Color32 = Color32::from_rgb(140, 146, 158);
const TENUE: Color32 = Color32::from_rgb(96, 102, 114);
const ACENTO: Color32 = Color32::from_rgb(94, 234, 212);
const ACENTO_HOVER: Color32 = Color32::from_rgb(140, 242, 226);
const SOBRE_ACENTO: Color32 = Color32::from_rgb(6, 24, 21);
const PELIGRO: Color32 = Color32::from_rgb(248, 113, 113);
const AVISO: Color32 = Color32::from_rgb(251, 191, 36);

pub fn tema(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.panel_fill = BG;
    v.window_fill = SUPERFICIE;
    v.window_stroke = Stroke::new(1.0, LINEA);
    v.window_corner_radius = 16.into();
    v.extreme_bg_color = SUPERFICIE;
    v.faint_bg_color = SUPERFICIE;
    v.hyperlink_color = ACENTO;
    v.selection.bg_fill = ACENTO.gamma_multiply(0.3);
    v.selection.stroke = Stroke::new(1.0, ACENTO);
    let w = &mut v.widgets;
    for x in [&mut w.noninteractive, &mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
        x.corner_radius = 8.into();
        x.expansion = 0.0;
        x.fg_stroke = Stroke::new(1.0, TEXTO);
    }
    w.noninteractive.bg_stroke = Stroke::new(1.0, LINEA);
    w.noninteractive.fg_stroke = Stroke::new(1.0, SUAVE);
    w.inactive.bg_fill = SUPERFICIE2;
    w.inactive.weak_bg_fill = SUPERFICIE2;
    w.inactive.bg_stroke = Stroke::NONE;
    w.hovered.bg_fill = LINEA;
    w.hovered.weak_bg_fill = LINEA;
    w.hovered.bg_stroke = Stroke::NONE;
    w.active.bg_fill = LINEA;
    w.active.weak_bg_fill = LINEA;
    w.active.bg_stroke = Stroke::new(1.0, ACENTO);
    ctx.set_visuals_of(egui::Theme::Dark, v);
    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = egui::vec2(8.0, 8.0);
        s.spacing.button_padding = egui::vec2(14.0, 7.0);
        s.spacing.interact_size.y = 30.0;
    });
}

#[derive(Clone, Copy, PartialEq)]
enum Vista {
    Resumen,
    Limpieza,
    Desinstalar,
    Espacio,
    Mantenimiento,
    Inicio,
    Proteccion,
    Historial,
    Programacion,
}

const VISTAS: [(Vista, &str); 9] = [
    (Vista::Resumen, "Resumen"),
    (Vista::Limpieza, "Limpieza"),
    (Vista::Desinstalar, "Desinstalar"),
    (Vista::Espacio, "Espacio"),
    (Vista::Mantenimiento, "Mantenimiento"),
    (Vista::Inicio, "Inicio"),
    (Vista::Proteccion, "Protección"),
    (Vista::Historial, "Historial"),
    (Vista::Programacion, "Programación"),
];

enum Pedido {
    Cancelar,
    Analizar,
    Limpiar,
    Espacio,
    Tarea,
    Proteccion,
    Apps,
    Huerfanos,
}

pub struct App {
    estado: Arc<Mutex<Estado>>,
    vista: Vista,
    confirmar: bool,
    historial: Vec<(u64, u64)>,
    programada: bool,
    estaba_ocupado: bool,
    /// (texto, momento en que aparecio).
    aviso: Option<(String, f64)>,
    /// Apps abiertas al pedir la limpieza.
    abiertas: Vec<String>,
    filtro: String,
    agentes: Vec<Agente>,
    ocultar_vacias: bool,
    seleccion_guardada: Vec<bool>,
    filtro_apps: String,
    /// App abierta en el diálogo de desinstalar (índice en `des.apps`) y si está en uso.
    app_modal: Option<(usize, bool)>,
    apps_pedidas: bool,
}

impl App {
    pub fn nuevo() -> Self {
        let mut items = items_iniciales();
        cargar_seleccion(&mut items);
        let seleccion_guardada = items.iter().map(|i| i.activo).collect();
        let estado = Arc::new(Mutex::new(Estado {
            items,
            tareas: tareas_iniciales(),
            espacio_ruta: home(),
            ..Default::default()
        }));
        let s = estado.clone();
        thread::spawn(move || escanear(s));
        Self {
            estado,
            vista: Vista::Resumen,
            confirmar: false,
            historial: leer_historial(),
            programada: programada(),
            estaba_ocupado: true,
            aviso: None,
            abiertas: vec![],
            filtro: String::new(),
            agentes: listar_agentes(),
            ocultar_vacias: true,
            seleccion_guardada,
            filtro_apps: String::new(),
            app_modal: None,
            apps_pedidas: false,
        }
    }
}

// ---------- utilidades ----------

fn miles(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(ch);
    }
    out
}

fn seleccion(e: &Estado) -> (u64, u64, usize) {
    let sel = e.items.iter().filter(|i| i.instalado && i.activo);
    let bytes = sel.clone().filter_map(|i| i.tamano).sum();
    let archivos = sel.clone().filter_map(|i| i.archivos).sum();
    (bytes, archivos, sel.count())
}

fn total_grupo(e: &Estado, g: Grupo) -> u64 {
    e.items.iter().filter(|i| i.instalado && i.grupo == g).filter_map(|i| i.tamano).sum()
}

fn t(texto: impl Into<String>, tam: f32, color: Color32) -> RichText {
    RichText::new(texto).size(tam).color(color)
}

fn ancho_texto(ui: &egui::Ui, s: &str, tam: f32) -> f32 {
    ui.painter().layout_no_wrap(s.to_string(), FontId::proportional(tam), TEXTO).size().x
}

// ---------- componentes ----------

/// Arco; angulos en radianes, 0 = derecha, sentido horario.
fn arco(p: &egui::Painter, c: Pos2, r: f32, desde: f32, hasta: f32, ancho: f32, color: Color32) {
    if hasta - desde < 0.002 {
        return;
    }
    let n = (((hasta - desde) * 48.0) as usize).max(2);
    let puntos: Vec<Pos2> = (0..=n)
        .map(|k| {
            let a = desde + (hasta - desde) * k as f32 / n as f32;
            c + r * egui::vec2(a.cos(), a.sin())
        })
        .collect();
    p.add(egui::Shape::line(puntos, Stroke::new(ancho, color)));
    // Extremos redondeados.
    p.circle_filled(c + r * egui::vec2(desde.cos(), desde.sin()), ancho / 2.0, color);
    p.circle_filled(c + r * egui::vec2(hasta.cos(), hasta.sin()), ancho / 2.0, color);
}

/// Marca circular: 0 vacia, 1 parcial, 2 completa.
fn marca(p: &egui::Painter, c: Pos2, estado: u8) {
    if estado == 0 {
        p.circle_stroke(c, 8.0, Stroke::new(1.5, TENUE));
        return;
    }
    p.circle_filled(c, 9.0, ACENTO);
    let s = Stroke::new(2.0, SOBRE_ACENTO);
    if estado == 2 {
        p.line_segment([c + egui::vec2(-4.0, 0.5), c + egui::vec2(-1.0, 3.5)], s);
        p.line_segment([c + egui::vec2(-1.0, 3.5), c + egui::vec2(4.5, -3.0)], s);
    } else {
        p.line_segment([c + egui::vec2(-4.0, 0.0), c + egui::vec2(4.0, 0.0)], s);
    }
}

fn boton_primario(ui: &mut egui::Ui, texto: &str, activo: bool) -> bool {
    let ancho = ancho_texto(ui, texto, 14.0) + 48.0;
    let sentido = if activo { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ancho.max(140.0), 40.0), sentido);
    let fill = if !activo {
        SUPERFICIE2
    } else if resp.hovered() {
        ACENTO_HOVER
    } else {
        ACENTO
    };
    ui.painter().rect_filled(rect, 20.0, fill);
    let color = if activo { SOBRE_ACENTO } else { TENUE };
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, texto, FontId::proportional(14.0), color);
    if activo {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
    } else {
        false
    }
}

fn boton_secundario(ui: &mut egui::Ui, texto: &str, activo: bool) -> bool {
    let ancho = ancho_texto(ui, texto, 13.0) + 32.0;
    let sentido = if activo { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ancho, 32.0), sentido);
    let p = ui.painter();
    if activo && resp.hovered() {
        p.rect_filled(rect, 16.0, SUPERFICIE2);
    }
    p.rect_stroke(rect, 16.0, Stroke::new(1.0, LINEA), egui::StrokeKind::Inside);
    p.text(rect.center(), Align2::CENTER_CENTER, texto, FontId::proportional(13.0), if activo { TEXTO } else { TENUE });
    activo && resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

fn enlace(ui: &mut egui::Ui, texto: &str) -> bool {
    let ancho = ancho_texto(ui, texto, 13.0);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ancho, 24.0), Sense::click());
    let color = if resp.hovered() { TEXTO } else { SUAVE };
    ui.painter().text(rect.left_center(), Align2::LEFT_CENTER, texto, FontId::proportional(13.0), color);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

fn mezcla(a: Color32, b: Color32, f: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * f) as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

/// Interruptor animado. Devuelve true si cambia.
fn interruptor(ui: &mut egui::Ui, valor: &mut bool, activo: bool) -> bool {
    let sentido = if activo { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(40.0, 22.0), sentido);
    let cambio = activo && resp.clicked();
    if cambio {
        *valor = !*valor;
    }
    let f = ui.ctx().animate_bool_with_time(resp.id, *valor, 0.15);
    let p = ui.painter();
    p.rect_filled(rect, 11.0, mezcla(LINEA, ACENTO, f));
    let x = rect.left() + 11.0 + f * (rect.width() - 22.0);
    p.circle_filled(egui::pos2(x, rect.center().y), 8.0, if f > 0.5 { SOBRE_ACENTO } else { TEXTO });
    if activo {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    }
    cambio
}

fn linea_progreso(ui: &mut egui::Ui, ancho: f32, fraccion: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ancho, 4.0), Sense::hover());
    ui.painter().rect_filled(rect, 2.0, LINEA);
    let mut lleno = rect;
    lleno.set_width((ancho * fraccion.clamp(0.0, 1.0)).max(4.0));
    ui.painter().rect_filled(lleno, 2.0, ACENTO);
}

/// Progreso compacto con "Detener". Devuelve Pedido::Cancelar si se pulsa.
fn progreso(ui: &mut egui::Ui, e: &Estado) -> Option<Pedido> {
    let msg = e.ocupado.as_ref()?;
    let (hechos, total) = e.progreso.unwrap_or((0, 0));
    let fraccion = if total == 0 { 0.0 } else { hechos as f32 / total as f32 };
    let mut pedido = None;
    ui.horizontal(|ui| {
        let texto = if e.cancelar { "Deteniendo...".to_string() } else { msg.clone() };
        ui.label(t(texto, 13.0, SUAVE));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if !e.cancelar && enlace(ui, "Detener") {
                pedido = Some(Pedido::Cancelar);
            }
            if total > 0 {
                ui.label(t(format!("{hechos}/{total}"), 12.0, TENUE));
            }
        });
    });
    let ancho = ui.available_width();
    linea_progreso(ui, ancho, fraccion);
    ui.add_space(16.0);
    pedido
}

fn titulo(ui: &mut egui::Ui, texto: &str, sub: &str) {
    ui.label(t(texto, 26.0, TEXTO));
    ui.add_space(2.0);
    ui.label(t(sub, 13.0, SUAVE));
    ui.add_space(20.0);
}

fn etiqueta(ui: &mut egui::Ui, texto: &str) {
    ui.label(t(texto.to_uppercase(), 11.0, TENUE));
}

fn superficie<R>(ui: &mut egui::Ui, contenido: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::new()
        .fill(SUPERFICIE)
        .corner_radius(16.0)
        .inner_margin(20.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            contenido(ui)
        })
        .inner
}

/// Fila de cifras: (etiqueta, valor, detalle).
fn cifras(ui: &mut egui::Ui, datos: &[(&str, String, String)]) {
    superficie(ui, |ui| {
        ui.columns(datos.len(), |c| {
            for (k, (etq, valor, detalle)) in datos.iter().enumerate() {
                c[k].label(t(etq.to_uppercase(), 11.0, TENUE));
                c[k].label(t(valor, 22.0, TEXTO));
                c[k].label(t(detalle, 12.0, SUAVE));
            }
        });
    });
}

#[derive(Default)]
struct Fila<'a> {
    titulo: &'a str,
    sub: Option<String>,
    derecha: String,
    color_derecha: Option<Color32>,
    derecha2: String,
    fraccion: Option<f32>,
    marca: Option<u8>,
    enlace: bool,
    cabecera: bool,
    apagado: bool,
}

/// Fila dibujada a mano: ancho exacto, sin desbordes. Devuelve (respuesta, clic en "Mostrar").
fn fila(ui: &mut egui::Ui, f: Fila) -> (egui::Response, bool) {
    let alto = if f.cabecera {
        40.0
    } else if f.sub.is_some() {
        54.0
    } else {
        42.0
    };
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), alto), Sense::click());
    let p = ui.painter().clone();
    let hover = resp.hovered();
    if hover && !f.cabecera {
        p.rect_filled(rect, 10.0, SUPERFICIE);
    }
    let cy = rect.center().y;
    let mut x = rect.left() + 12.0;
    if let Some(m) = f.marca {
        marca(&p, egui::pos2(x + 9.0, cy), m);
        x += 32.0;
    }

    let mut xr = rect.right() - 12.0;
    let mut clic_enlace = false;
    if f.enlace {
        let r = Rect::from_min_max(egui::pos2(xr - 58.0, cy - 12.0), egui::pos2(xr, cy + 12.0));
        let lr = ui.interact(r, resp.id.with("mostrar"), Sense::click());
        if hover || lr.hovered() {
            let col = if lr.hovered() { TEXTO } else { SUAVE };
            p.text(r.right_center(), Align2::RIGHT_CENTER, "Mostrar", FontId::proportional(12.0), col);
        }
        clic_enlace = lr.clicked();
    }
    xr -= 70.0;
    let tam = if f.cabecera { 15.0 } else { 14.0 };
    p.text(egui::pos2(xr, cy), Align2::RIGHT_CENTER, &f.derecha, FontId::proportional(tam), f.color_derecha.unwrap_or(TEXTO));
    xr -= 96.0;
    p.text(egui::pos2(xr, cy), Align2::RIGHT_CENTER, &f.derecha2, FontId::proportional(12.0), TENUE);
    xr -= 104.0;

    let col_nombre = ((xr - x) * 0.5).clamp(150.0, 320.0);
    let zona = Rect::from_min_max(egui::pos2(x, rect.top()), egui::pos2(x + col_nombre, rect.bottom()));
    let pc = p.with_clip_rect(zona.intersect(p.clip_rect()));
    let color = if f.apagado { SUAVE } else { TEXTO };
    if let Some(sub) = &f.sub {
        pc.text(egui::pos2(x, cy - 9.0), Align2::LEFT_CENTER, f.titulo, FontId::proportional(tam), color);
        pc.text(egui::pos2(x, cy + 11.0), Align2::LEFT_CENTER, sub, FontId::proportional(12.0), TENUE);
    } else {
        pc.text(egui::pos2(x, cy), Align2::LEFT_CENTER, f.titulo, FontId::proportional(tam), color);
    }

    if let Some(fr) = f.fraccion {
        let (b0, b1) = (x + col_nombre + 16.0, xr);
        if b1 - b0 > 40.0 {
            let pista = Rect::from_min_max(egui::pos2(b0, cy - 1.5), egui::pos2(b1, cy + 1.5));
            p.rect_filled(pista, 2.0, LINEA);
            let mut lleno = pista;
            lleno.set_width(((b1 - b0) * fr.clamp(0.0, 1.0)).max(3.0));
            p.rect_filled(lleno, 2.0, if f.apagado { TENUE } else { ACENTO });
        }
    }
    (resp.on_hover_cursor(egui::CursorIcon::PointingHand), clic_enlace)
}

fn vacio(ui: &mut egui::Ui, texto: &str) {
    superficie(ui, |ui| {
        ui.add_space(24.0);
        ui.vertical_centered(|ui| ui.label(t(texto, 13.0, SUAVE)));
        ui.add_space(24.0);
    });
}

impl App {
    // ---------- barra lateral ----------

    fn nav(&mut self, ui: &mut egui::Ui, e: &Estado) {
        ui.add_space(4.0);
        let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 32.0), Sense::hover());
        let c = r.left_center() + egui::vec2(10.0, 0.0);
        let p = ui.painter();
        p.circle_stroke(c, 8.0, Stroke::new(2.5, ACENTO));
        p.circle_filled(c, 2.5, ACENTO);
        p.text(c + egui::vec2(18.0, 0.0), Align2::LEFT_CENTER, "Limpiador", FontId::proportional(17.0), TEXTO);
        ui.add_space(28.0);

        let (sel_bytes, _, _) = seleccion(e);
        for (k, (vista, nombre)) in VISTAS.iter().enumerate() {
            let extra = match vista {
                Vista::Limpieza if sel_bytes > 0 => formato(sel_bytes),
                Vista::Programacion if self.programada => "Activa".into(),
                Vista::Proteccion => match &e.proteccion {
                    Some(inf) => match inf.hallazgos.iter().filter(|h| h.nivel == Nivel::Alto).count() {
                        0 if inf.completo => "OK".into(),
                        0 => String::new(),
                        n => n.to_string(),
                    },
                    None => String::new(),
                },
                _ => String::new(),
            };
            let activo = self.vista == *vista;
            let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 36.0), Sense::click());
            let p = ui.painter();
            if activo {
                p.rect_filled(rect, 8.0, SUPERFICIE2);
            } else if resp.hovered() {
                p.rect_filled(rect, 8.0, SUPERFICIE);
            }
            let col = if activo { TEXTO } else { SUAVE };
            p.text(rect.left_center() + egui::vec2(12.0, 0.0), Align2::LEFT_CENTER, *nombre, FontId::proportional(14.0), col);
            p.text(rect.right_center() - egui::vec2(12.0, 0.0), Align2::RIGHT_CENTER, extra, FontId::proportional(12.0), TENUE);
            if resp
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(format!("{CTRL}+{}", k + 1))
                .clicked()
            {
                self.vista = *vista;
            }
            ui.add_space(2.0);
        }

        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            if let (Some(total), Some(libre)) = (e.disco_total, e.libre_despues.or(e.libre_antes)) {
                ui.label(t(format!("{} libres de {}", formato(libre), formato(total)), 12.0, SUAVE));
                let ancho = ui.available_width();
                let (rect, _) = ui.allocate_exact_size(egui::vec2(ancho, 4.0), Sense::hover());
                ui.painter().rect_filled(rect, 2.0, LINEA);
                let mut lleno = rect;
                lleno.set_width(ancho * total.saturating_sub(libre) as f32 / total.max(1) as f32);
                ui.painter().rect_filled(lleno, 2.0, SUAVE);
                ui.label(t("DISCO", 11.0, TENUE));
            }
        });
    }

    // ---------- resumen ----------

    fn resumen(&mut self, ui: &mut egui::Ui, e: &Estado) -> Option<Pedido> {
        let mut pedido = None;
        let (sel_bytes, sel_archivos, sel_n) = seleccion(e);
        let medido = e.items.iter().any(|i| i.tamano.is_some());
        let liberado: Option<u64> = e.items.iter().filter_map(|i| i.liberado).reduce(|a, b| a + b);
        let libre = e.libre_despues.or(e.libre_antes);
        let ocupado = e.ocupado.is_some();
        let ctx = ui.ctx().clone();

        // Anillo central.
        let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 300.0), Sense::hover());
        let p = ui.painter_at(rect);
        let c = egui::pos2(rect.center().x, rect.top() + 140.0);
        let r = 118.0;
        let a0 = -FRAC_PI_2;
        arco(&p, c, r, 0.0, TAU - 0.001, 10.0, SUPERFICIE2);
        let (usado_obj, rec_obj) = match (e.disco_total, libre) {
            (Some(total), Some(libre)) if total > 0 => {
                let usado = total.saturating_sub(libre) as f32 / total as f32;
                // Minimo visible para que lo recuperable no desaparezca en discos grandes.
                let rec = if !ocupado && liberado.is_none() && sel_bytes > 0 {
                    (sel_bytes as f32 / total as f32).max(0.012).min(usado)
                } else {
                    0.0
                };
                (usado, rec)
            }
            _ => (0.0, 0.0),
        };
        let usado = ctx.animate_value_with_time(egui::Id::unique("anillo_usado"), usado_obj, 0.8);
        let rec = ctx.animate_value_with_time(egui::Id::unique("anillo_rec"), rec_obj, 0.8);
        arco(&p, c, r, a0, a0 + TAU * (usado - rec), 10.0, USADO);
        arco(&p, c, r, a0 + TAU * (usado - rec), a0 + TAU * usado, 10.0, ACENTO);
        if ocupado {
            let a = ui.input(|i| i.time) as f32 * 2.6;
            arco(&p, c, r, a, a + 0.9, 10.0, ACENTO);
        }
        let (grande, pequeno) = if let Some(msg) = &e.ocupado {
            let (h, n) = e.progreso.unwrap_or((0, 0));
            let pct = if n == 0 { 0 } else { h * 100 / n };
            let accion = if msg.starts_with("Limpiando") { "limpiando" } else { "analizando" };
            (format!("{pct}%"), accion.to_string())
        } else if let Some(l) = liberado {
            (formato(l), "liberados".into())
        } else if medido {
            (formato(sel_bytes), "para limpiar".into())
        } else {
            ("-".into(), "sin analizar".into())
        };
        p.text(c - egui::vec2(0.0, 8.0), Align2::CENTER_CENTER, grande, FontId::proportional(40.0), TEXTO);
        p.text(c + egui::vec2(0.0, 26.0), Align2::CENTER_CENTER, pequeno, FontId::proportional(13.0), SUAVE);
        if let (Some(total), Some(libre)) = (e.disco_total, libre) {
            let txt = format!("{} libres de {}", formato(libre), formato(total));
            p.text(egui::pos2(c.x, rect.bottom() - 10.0), Align2::CENTER_CENTER, txt, FontId::proportional(13.0), SUAVE);
        }

        // Accion principal.
        ui.add_space(8.0);
        ui.vertical_centered(|ui| {
            if let Some(msg) = &e.ocupado {
                ui.label(t(if e.cancelar { "Deteniendo..." } else { msg.as_str() }, 13.0, SUAVE));
                ui.add_space(6.0);
                if !e.cancelar && enlace(ui, "Detener") {
                    pedido = Some(Pedido::Cancelar);
                }
            } else if medido && liberado.is_none() {
                if boton_primario(ui, &format!("Limpiar {}", formato(sel_bytes)), sel_n > 0) {
                    pedido = Some(Pedido::Limpiar);
                }
                ui.add_space(4.0);
                ui.label(t(format!("{} archivos en {} apps detectadas", miles(sel_archivos), e.apps), 12.0, TENUE));
            } else {
                if boton_primario(ui, "Analizar", true) {
                    pedido = Some(Pedido::Analizar);
                }
                if liberado.is_some() {
                    ui.add_space(4.0);
                    let txt = if e.errores.is_empty() { "Sin errores".to_string() } else { format!("{} errores", e.errores.len()) };
                    ui.label(t(txt, 12.0, TENUE));
                }
            }
        });
        ui.add_space(36.0);

        // Cifras.
        let acumulado: u64 = self.historial.iter().map(|h| h.1).sum();
        let (ult_valor, ult_sub) = match self.historial.last() {
            Some((ts, b)) => (formato(*b), fecha(*ts)),
            None => ("-".to_string(), "sin limpiezas".to_string()),
        };
        let aplican = e.items.iter().filter(|i| i.instalado).count();
        cifras(
            ui,
            &[
                ("Apps", e.apps.to_string(), format!("{aplican} categorías aplican")),
                ("Última limpieza", ult_valor, ult_sub),
                ("Total liberado", formato(acumulado), format!("{} limpiezas", self.historial.len())),
            ],
        );
        ui.add_space(28.0);

        // Lo que mas ocupa.
        ui.horizontal(|ui| {
            etiqueta(ui, "Lo que más ocupa");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if enlace(ui, "Ver todo") {
                    self.vista = Vista::Limpieza;
                }
            });
        });
        ui.add_space(4.0);
        let mut top: Vec<&Item> = e.items.iter().filter(|i| i.instalado && i.tamano.unwrap_or(0) > 0).collect();
        top.sort_by(|a, b| b.tamano.cmp(&a.tamano));
        let maximo = top.first().and_then(|i| i.tamano).unwrap_or(1).max(1);
        if top.is_empty() {
            ui.label(t("Analiza para ver qué ocupa más espacio.", 13.0, SUAVE));
        }
        for it in top.into_iter().take(5) {
            let (r, _) = fila(
                ui,
                Fila {
                    titulo: it.nombre,
                    derecha: formato(it.tamano.unwrap_or(0)),
                    derecha2: it.grupo.nombre().to_string(),
                    fraccion: Some(it.tamano.unwrap_or(0) as f32 / maximo as f32),
                    apagado: !it.activo,
                    ..Default::default()
                },
            );
            if r.clicked() {
                self.vista = Vista::Limpieza;
            }
        }
        self.errores(ui, e);
        pedido
    }

    // ---------- limpieza ----------

    fn limpieza(&mut self, ui: &mut egui::Ui, e: &mut Estado) -> Option<Pedido> {
        let libre = e.ocupado.is_none();
        let mut pedido = None;
        titulo(ui, "Limpieza", "Solo aparecen categorías de apps instaladas. Todo se regenera cuando hace falta.");

        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.filtro).hint_text("Buscar").desired_width(220.0).margin(egui::vec2(10.0, 7.0)));
            ui.add_space(12.0);
            interruptor(ui, &mut self.ocultar_vacias, true);
            ui.label(t("Ocultar vacías", 13.0, SUAVE));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if boton_secundario(ui, "Analizar", libre) {
                    pedido = Some(Pedido::Analizar);
                }
                ui.add_space(8.0);
                if libre && enlace(ui, "Ninguno") {
                    e.items.iter_mut().for_each(|i| i.activo = false);
                }
                if libre && enlace(ui, "Todo") {
                    e.items.iter_mut().for_each(|i| i.activo = true);
                }
            });
        });
        ui.add_space(20.0);
        if let Some(p) = progreso(ui, e) {
            pedido = Some(p);
        }

        let filtro = self.filtro.to_lowercase();
        let mut ocultas = 0;
        for g in Grupo::TODOS {
            let mut idx: Vec<usize> = (0..e.items.len()).filter(|&i| e.items[i].grupo == g && e.items[i].instalado).collect();
            let antes = idx.len();
            idx.retain(|&i| {
                let it = &e.items[i];
                (filtro.is_empty() || it.nombre.to_lowercase().contains(&filtro))
                    && !(self.ocultar_vacias && it.tamano == Some(0) && it.liberado.is_none())
            });
            ocultas += antes - idx.len();
            idx.sort_by(|&a, &b| e.items[b].tamano.cmp(&e.items[a].tamano));
            if idx.is_empty() {
                continue;
            }
            let maximo = idx.iter().filter_map(|&i| e.items[i].tamano).max().unwrap_or(0).max(1);
            let todos = idx.iter().all(|&i| e.items[i].activo);
            let alguno = idx.iter().any(|&i| e.items[i].activo);
            let (r, _) = fila(
                ui,
                Fila {
                    titulo: g.nombre(),
                    derecha: formato(total_grupo(e, g)),
                    color_derecha: Some(SUAVE),
                    marca: Some(if todos { 2 } else if alguno { 1 } else { 0 }),
                    cabecera: true,
                    ..Default::default()
                },
            );
            if r.on_hover_text(g.descripcion()).clicked() && libre {
                idx.iter().for_each(|&i| e.items[i].activo = !todos);
            }
            for &i in &idx {
                let it = &mut e.items[i];
                let detalle = match &it.tipo {
                    Tipo::Comando { programa, args } => format!("Ejecuta: {programa} {}", args.join(" ")),
                    Tipo::Abs(v) => {
                        let base = home().join("Library/Application Support");
                        let mut apps: Vec<String> = v
                            .iter()
                            .filter_map(|p| p.strip_prefix(&base).ok()?.components().next())
                            .map(|c| c.as_os_str().to_string_lossy().to_string())
                            .collect();
                        apps.sort();
                        apps.dedup();
                        format!("Cachés descubiertas en: {}", apps.join(", "))
                    }
                    _ => it.carpeta().map(|c| c.display().to_string()).unwrap_or_default(),
                };
                let carpeta = it.carpeta().filter(|c| c.exists());
                let (derecha, color) = match (it.liberado, it.tamano) {
                    (Some(l), _) => (format!("-{}", formato(l)), Some(ACENTO)),
                    (None, Some(tam)) => (formato(tam), None),
                    (None, None) if matches!(it.tipo, Tipo::Comando { .. }) => ("al limpiar".into(), Some(TENUE)),
                    (None, None) => ("...".into(), Some(TENUE)),
                };
                let (r, mostrar) = fila(
                    ui,
                    Fila {
                        titulo: it.nombre,
                        derecha,
                        color_derecha: color,
                        derecha2: it.archivos.map(|n| format!("{} {}", miles(n), if n == 1 { "archivo" } else { "archivos" })).unwrap_or_default(),
                        fraccion: it.tamano.map(|tam| tam as f32 / maximo as f32),
                        marca: Some(if it.activo { 2 } else { 0 }),
                        enlace: carpeta.is_some(),
                        apagado: !it.activo,
                        ..Default::default()
                    },
                );
                if mostrar {
                    if let Some(c) = &carpeta {
                        mostrar_en_finder(c);
                    }
                } else if r.on_hover_text(detalle).clicked() && libre {
                    it.activo = !it.activo;
                }
            }
            ui.add_space(20.0);
        }

        if ocultas > 0 {
            ui.label(t(format!("{ocultas} categorías ocultas (vacías o filtradas)"), 12.0, TENUE));
        }
        let no_aplican: Vec<&str> = e.items.iter().filter(|i| !i.instalado).map(|i| i.nombre).collect();
        if !no_aplican.is_empty() {
            ui.label(t(format!("No aplican, app no instalada: {}", no_aplican.join(", ")), 12.0, TENUE));
        }
        self.errores(ui, e);
        pedido
    }

    fn pie_limpieza(&self, ui: &mut egui::Ui, e: &Estado) -> Option<Pedido> {
        let (bytes, archivos, n) = seleccion(e);
        let mut pedido = None;
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(t(format!("{} seleccionados", formato(bytes)), 15.0, TEXTO));
                ui.label(t(format!("{n} categorías, {} archivos", miles(archivos)), 12.0, SUAVE));
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if boton_primario(ui, "Limpiar", e.ocupado.is_none() && n > 0) {
                    pedido = Some(Pedido::Limpiar);
                }
            });
        });
        pedido
    }

    // ---------- espacio ----------

    fn espacio(&mut self, ui: &mut egui::Ui, e: &mut Estado) -> Option<Pedido> {
        let libre = e.ocupado.is_none();
        let mut pedido = None;
        let mut ir: Option<PathBuf> = None;
        titulo(ui, "Espacio", "Qué ocupa el disco, carpeta por carpeta. Solo lectura: aquí no se borra nada.");

        let casa = home();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let mut acum = casa.clone();
            if enlace(ui, "Inicio") {
                ir = Some(acum.clone());
            }
            if let Ok(rel) = e.espacio_ruta.strip_prefix(&casa) {
                for c in rel.components() {
                    acum.push(c);
                    ui.label(t("/", 13.0, TENUE));
                    if enlace(ui, &c.as_os_str().to_string_lossy()) {
                        ir = Some(acum.clone());
                    }
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if boton_secundario(ui, "Medir de nuevo", libre) {
                    e.espacio_cache.remove(&e.espacio_ruta);
                }
            });
        });
        ui.add_space(16.0);
        if let Some(p) = progreso(ui, e) {
            pedido = Some(p);
        }

        if let Some(ents) = e.espacio_cache.get(&e.espacio_ruta) {
            let total: u64 = ents.iter().map(|x| x.bytes).sum();
            let maximo = ents.first().map(|x| x.bytes).unwrap_or(1).max(1);
            etiqueta(ui, &format!("{} elementos, {}", ents.len(), formato(total)));
            ui.add_space(4.0);
            if ents.is_empty() {
                vacio(ui, "Carpeta vacía o sin permiso de lectura.");
            }
            for en in ents.iter().take(200) {
                let nombre = en.ruta.file_name().unwrap_or_default().to_string_lossy().to_string();
                let (r, mostrar) = fila(
                    ui,
                    Fila {
                        titulo: &nombre,
                        derecha: formato(en.bytes),
                        derecha2: if en.es_dir { "carpeta".into() } else { "archivo".into() },
                        fraccion: Some(en.bytes as f32 / maximo as f32),
                        enlace: true,
                        ..Default::default()
                    },
                );
                if mostrar {
                    mostrar_en_finder(&en.ruta);
                } else if r.clicked() && en.es_dir && libre {
                    ir = Some(en.ruta.clone());
                }
            }
            if ents.len() > 200 {
                ui.label(t(format!("... y {} más pequeños", ents.len() - 200), 12.0, TENUE));
            }
        }

        if let Some(destino) = ir {
            e.espacio_ruta = destino;
        }
        if libre && pedido.is_none() && !e.espacio_cache.contains_key(&e.espacio_ruta) {
            pedido = Some(Pedido::Espacio);
        }
        self.errores(ui, e);
        pedido
    }

    // ---------- desinstalar ----------

    fn desinstalar(&mut self, ui: &mut egui::Ui, e: &mut Estado) -> Option<Pedido> {
        let libre = e.ocupado.is_none();
        let mut pedido = None;
        titulo(
            ui,
            "Desinstalar",
            "Quita apps junto con sus archivos de soporte. Los restos van a la papelera: se pueden recuperar.",
        );
        if let Some(p) = progreso(ui, e) {
            pedido = Some(p);
        }
        if !e.des.listo {
            if libre && !self.apps_pedidas {
                self.apps_pedidas = true;
                return Some(Pedido::Apps);
            }
            if libre {
                superficie(ui, |ui| {
                    ui.label(t("Busca las apps instaladas y lo que dejan en el disco.", 13.0, SUAVE));
                    ui.add_space(12.0);
                    if boton_primario(ui, "Buscar apps", true) {
                        pedido = Some(Pedido::Apps);
                    }
                });
            }
            return pedido;
        }

        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.filtro_apps)
                    .hint_text("Buscar app")
                    .desired_width(260.0),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if boton_secundario(ui, "Buscar de nuevo", libre) {
                    pedido = Some(Pedido::Apps);
                }
            });
        });
        ui.add_space(16.0);

        let filtro = self.filtro_apps.to_lowercase();
        let visibles: Vec<usize> = (0..e.des.apps.len()).filter(|&i| e.des.apps[i].nombre.to_lowercase().contains(&filtro)).collect();
        let total: u64 = e.des.apps.iter().map(|a| a.total()).sum();
        etiqueta(ui, &format!("{} apps, {}", e.des.apps.len(), formato(total)));
        ui.add_space(4.0);
        let maximo = e.des.apps.first().map(|a| a.total()).unwrap_or(1).max(1);
        if visibles.is_empty() {
            vacio(ui, "Ninguna app coincide.");
        }
        for &i in &visibles {
            let a = &e.des.apps[i];
            let restos: u64 = a.restos.iter().map(|r| r.bytes).sum();
            let sub = if a.restos.is_empty() {
                format!("App {}", formato(a.bytes))
            } else {
                format!("App {} · {} en {} restos", formato(a.bytes), formato(restos), a.restos.len())
            };
            let (r, mostrar) = fila(
                ui,
                Fila {
                    titulo: &a.nombre,
                    sub: Some(sub),
                    derecha: formato(a.total()),
                    derecha2: if a.gestor == "app" { String::new() } else { a.gestor.to_string() },
                    fraccion: Some(a.total() as f32 / maximo as f32),
                    enlace: a.ruta.is_some(),
                    ..Default::default()
                },
            );
            if mostrar {
                if let Some(ruta) = &a.ruta {
                    mostrar_en_finder(ruta);
                }
            } else if r.clicked() && libre {
                self.app_modal = Some((i, app_abierta(a)));
            }
        }

        if !e.des.huerfanos.is_empty() {
            ui.add_space(28.0);
            let marcados: u64 = e.des.huerfanos.iter().filter(|r| r.marcado).map(|r| r.bytes).sum();
            ui.horizontal(|ui| {
                etiqueta(ui, &format!("Restos de apps ya desinstaladas ({})", e.des.huerfanos.len()));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if boton_primario(ui, &format!("Mover {} a la papelera", formato(marcados)), libre && marcados > 0) {
                        pedido = Some(Pedido::Huerfanos);
                    }
                });
            });
            ui.label(t("Revisa antes de marcar: alguno puede ser de una herramienta que sigues usando.", 12.0, TENUE));
            ui.add_space(4.0);
            for k in 0..e.des.huerfanos.len() {
                let h = &e.des.huerfanos[k];
                let nombre = h.ruta.file_name().unwrap_or_default().to_string_lossy().to_string();
                let sub = h.ruta.parent().map(|p| p.display().to_string());
                let (r, mostrar) = fila(
                    ui,
                    Fila {
                        titulo: &nombre,
                        sub,
                        derecha: formato(h.bytes),
                        marca: Some(h.marcado as u8),
                        enlace: true,
                        apagado: !h.marcado,
                        ..Default::default()
                    },
                );
                if mostrar {
                    mostrar_en_finder(&h.ruta);
                } else if r.clicked() && libre {
                    e.des.huerfanos[k].marcado = !e.des.huerfanos[k].marcado;
                }
            }
        }
        self.errores(ui, e);
        pedido
    }

    /// Diálogo de desinstalar: la app y sus restos, cada uno con su casilla.
    fn confirmar_desinstalar(&self, ctx: &egui::Context, e: &mut Estado, i: usize, abierta: bool) -> Option<bool> {
        let Some(a) = e.des.apps.get_mut(i) else {
            return Some(false);
        };
        let mut decision = None;
        let marco = egui::Frame::new().fill(SUPERFICIE).stroke(Stroke::new(1.0, LINEA)).corner_radius(18.0).inner_margin(28.0);
        let r = egui::Modal::new(egui::Id::unique("confirmar_desinstalar"))
            .frame(marco)
            .backdrop_color(Color32::from_black_alpha(170))
            .show(ctx, |ui| {
                ui.set_width(520.0);
                let restos: u64 = a.restos.iter().filter(|r| r.marcado).map(|r| r.bytes).sum();
                ui.label(t(format!("Desinstalar {}", a.nombre), 22.0, TEXTO));
                ui.label(t(format!("Se quitan {} en total.", formato(a.bytes + restos)), 13.0, SUAVE));
                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    ui.label(t("La app", 13.0, TEXTO));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(t(formato(a.bytes), 13.0, TEXTO));
                    });
                });
                if a.restos.is_empty() {
                    ui.label(t("No se encontraron restos.", 12.0, TENUE));
                } else {
                    ui.add_space(8.0);
                    etiqueta(ui, "Restos");
                    egui::ScrollArea::vertical().max_height(240.0).show(ui, |ui| {
                        for resto in a.restos.iter_mut() {
                            ui.horizontal(|ui| {
                                ui.checkbox(&mut resto.marcado, "");
                                let ancho = (ui.available_width() - 80.0).max(80.0);
                                ui.add_sized(
                                    [ancho, 18.0],
                                    egui::Label::new(t(resto.ruta.display().to_string(), 12.0, SUAVE)).truncate(),
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.label(t(formato(resto.bytes), 12.0, TEXTO));
                                });
                            });
                        }
                    });
                }
                ui.add_space(12.0);
                if abierta {
                    ui.label(t("La app está abierta: ciérrala antes para no perder trabajo.", 12.0, AVISO));
                }
                if a.gestor == "registro" {
                    ui.label(t("Se abrirá el desinstalador de la app. Los restos se quitan al terminar.", 12.0, SUAVE));
                }
                ui.add_space(20.0);
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if boton_primario(ui, "Desinstalar", true) {
                            decision = Some(true);
                        }
                        ui.add_space(8.0);
                        if enlace(ui, "Cancelar") {
                            decision = Some(false);
                        }
                    });
                });
            });
        if r.should_close() && decision.is_none() {
            decision = Some(false);
        }
        decision
    }

    // ---------- mantenimiento ----------

    fn mantenimiento(&mut self, ui: &mut egui::Ui, e: &mut Estado) -> Option<Pedido> {
        let libre = e.ocupado.is_none();
        let mut pedido = None;
        titulo(
            ui,
            "Mantenimiento",
            &format!("Las tareas que piden contraseña usan el diálogo de {DIALOGO_ADMIN}. La app nunca la ve."),
        );
        if let Some(p) = progreso(ui, e) {
            pedido = Some(p);
        }
        for i in 0..e.tareas.len() {
            let tarea = e.tareas[i].clone();
            superficie(ui, |ui| {
                ui.horizontal(|ui| {
                    let ancho = (ui.available_width() - 130.0).max(120.0);
                    ui.allocate_ui(egui::vec2(ancho, 20.0), |ui| {
                        ui.set_width(ancho);
                        ui.vertical(|ui| {
                            ui.label(t(tarea.nombre, 15.0, TEXTO));
                            ui.label(t(tarea.detalle, 12.0, SUAVE));
                            if tarea.admin {
                                ui.label(t("Pide contraseña de administrador", 11.0, TENUE));
                            }
                            match &tarea.resultado {
                                Some(Ok(())) => {
                                    ui.label(t("Hecho", 12.0, ACENTO));
                                }
                                Some(Err(m)) => {
                                    let m = if m.is_empty() { "No se completó".to_string() } else { m.clone() };
                                    ui.label(t(m, 12.0, PELIGRO));
                                }
                                None => {}
                            }
                        });
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if boton_secundario(ui, "Ejecutar", libre) {
                            e.tarea_actual = i;
                            pedido = Some(Pedido::Tarea);
                        }
                    });
                });
            });
            ui.add_space(12.0);
        }
        pedido
    }

    // ---------- inicio ----------

    fn inicio(&mut self, ui: &mut egui::Ui, e: &mut Estado) {
        let libre = e.ocupado.is_none();
        titulo(
            ui,
            "Inicio",
            &format!("Programas que {SO} abre al iniciar sesión. Desactivar es reversible: no se borra nada."),
        );
        ui.horizontal(|ui| {
            etiqueta(ui, "Tus programas de inicio");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if enlace(ui, "Actualizar") {
                    self.agentes = listar_agentes();
                }
            });
        });
        ui.add_space(8.0);

        let mut cambio: Option<(usize, bool)> = None;
        let propios: Vec<usize> = (0..self.agentes.len()).filter(|&i| self.agentes[i].usuario).collect();
        if propios.is_empty() {
            vacio(ui, "No hay programas de inicio de usuario.");
        } else {
            superficie(ui, |ui| {
                for (k, &i) in propios.iter().enumerate() {
                    if k > 0 {
                        ui.add_space(10.0);
                    }
                    let a = &self.agentes[i];
                    ui.horizontal(|ui| {
                        let ancho = (ui.available_width() - 60.0).max(120.0);
                        ui.allocate_ui(egui::vec2(ancho, 20.0), |ui| {
                            ui.set_width(ancho);
                            ui.vertical(|ui| {
                                ui.add(egui::Label::new(t(&a.etiqueta, 14.0, TEXTO)).truncate());
                                ui.add(egui::Label::new(t(&a.programa, 12.0, TENUE)).truncate());
                            });
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let mut v = a.activo;
                            if interruptor(ui, &mut v, libre) {
                                cambio = Some((i, v));
                            }
                        });
                    });
                }
            });
        }
        if let Some((i, v)) = cambio {
            match alternar_agente(&self.agentes[i], v) {
                Ok(()) => self.agentes[i].activo = v,
                Err(m) => e.errores.push(format!("{}: {m}", self.agentes[i].etiqueta)),
            }
        }

        let sistema: Vec<&Agente> = self.agentes.iter().filter(|a| !a.usuario).collect();
        if !sistema.is_empty() {
            ui.add_space(28.0);
            etiqueta(ui, &format!("Del sistema y de apps instaladas ({}). Solo lectura", sistema.len()));
            ui.add_space(4.0);
            ui.add_space(4.0);
            superficie(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                for a in sistema.iter().take(60) {
                    ui.add(egui::Label::new(t(&a.etiqueta, 13.0, SUAVE)).truncate());
                }
            });
        }
        self.errores(ui, e);
    }

    // ---------- protección ----------

    fn proteccion(&mut self, ui: &mut egui::Ui, e: &mut Estado) -> Option<Pedido> {
        let libre = e.ocupado.is_none();
        let mut pedido = None;
        titulo(
            ui,
            "Protección",
            "Busca amenazas con las firmas de malware de Apple (XProtect). Solo avisa: nunca borra nada.",
        );
        if let Some(p) = progreso(ui, e) {
            pedido = Some(p);
        }
        let Some(inf) = e.proteccion.clone() else {
            superficie(ui, |ui| {
                ui.label(t("Tu equipo aún no se ha revisado", 18.0, TEXTO));
                ui.label(t(
                    &format!("Revisa la protección de {SO}, lo que arranca solo, extensiones del navegador y archivos con {MOTOR_DESC}. Tarda unos minutos."),
                    13.0,
                    SUAVE,
                ));
                ui.add_space(12.0);
                if boton_primario(ui, "Revisar equipo", libre) {
                    pedido = Some(Pedido::Proteccion);
                }
            });
            return pedido;
        };

        // Resumen.
        let altos = inf.hallazgos.iter().filter(|h| h.nivel == Nivel::Alto).count();
        let revisar = inf.hallazgos.iter().filter(|h| h.nivel == Nivel::Medio).count();
        let (texto, color) = match (inf.completo, altos, revisar) {
            (false, _, _) => ("Revisión en curso o detenida".to_string(), SUAVE),
            (true, 0, 0) => ("Sin amenazas".to_string(), ACENTO),
            (true, 0, n) => (format!("{n} cosas para revisar"), AVISO),
            (true, n, _) => (format!("{n} avisos importantes"), PELIGRO),
        };
        superficie(ui, |ui| {
            ui.horizontal(|ui| {
                let ancho = (ui.available_width() - 170.0).max(120.0);
                ui.allocate_ui(egui::vec2(ancho, 20.0), |ui| {
                    ui.set_width(ancho);
                    ui.vertical(|ui| {
                        ui.label(t(texto, 20.0, color));
                        ui.label(t(format!("{} comprobaciones · {}", miles(inf.revisados as u64), fecha(inf.fecha)), 12.0, TENUE));
                    });
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if boton_secundario(ui, "Revisar de nuevo", libre) {
                        pedido = Some(Pedido::Proteccion);
                    }
                });
            });
        });
        if !inf.motor {
            ui.add_space(12.0);
            superficie(ui, |ui| {
                ui.label(t(format!("{MOTOR_DESC}: no disponible"), 14.0, AVISO));
                ui.label(t(format!("Sin él no se buscan amenazas en archivos. {AYUDA_MOTOR}"), 12.0, SUAVE));
            });
        }

        ui.add_space(28.0);
        etiqueta(ui, &format!("Estado de {SO}"));
        ui.add_space(8.0);
        superficie(ui, |ui| {
            for (k, (nombre, ok, detalle)) in inf.sistema.iter().enumerate() {
                if k > 0 {
                    ui.add_space(8.0);
                }
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), Sense::hover());
                    ui.painter().circle_filled(r.center(), 4.0, if *ok { ACENTO } else { AVISO });
                    ui.label(t(*nombre, 14.0, TEXTO));
                    ui.label(t(detalle, 12.0, SUAVE));
                });
            }
        });

        let mut quitar: Option<usize> = None;
        let secciones = ["Malware", "Arranque automático", "Extensiones del navegador", "Perfiles de configuración"];
        for seccion in secciones {
            let mut idx: Vec<usize> = (0..inf.hallazgos.len()).filter(|&i| inf.hallazgos[i].seccion == seccion).collect();
            if idx.is_empty() {
                continue;
            }
            idx.sort_by(|a, b| inf.hallazgos[*b].nivel.partial_cmp(&inf.hallazgos[*a].nivel).unwrap());
            ui.add_space(28.0);
            etiqueta(ui, &format!("{seccion} ({})", idx.len()));
            ui.add_space(8.0);
            superficie(ui, |ui| {
                for (k, &i) in idx.iter().enumerate() {
                    if k > 0 {
                        ui.add_space(12.0);
                    }
                    let h = &inf.hallazgos[i];
                    let color = match h.nivel {
                        Nivel::Alto => PELIGRO,
                        Nivel::Medio => AVISO,
                        Nivel::Info => TENUE,
                    };
                    ui.horizontal(|ui| {
                        let botones = if h.agente.is_some() { 200.0 } else { 100.0 };
                        let ancho = (ui.available_width() - botones).max(120.0);
                        ui.allocate_ui(egui::vec2(ancho, 20.0), |ui| {
                            ui.set_width(ancho);
                            ui.horizontal_top(|ui| {
                                let (r, _) = ui.allocate_exact_size(egui::vec2(10.0, 18.0), Sense::hover());
                                ui.painter().circle_filled(r.center(), 4.0, color);
                                ui.vertical(|ui| {
                                    ui.add(egui::Label::new(t(&h.titulo, 14.0, TEXTO)).truncate());
                                    ui.add(egui::Label::new(t(&h.detalle, 12.0, SUAVE)).wrap());
                                });
                            });
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if let Some(ruta) = &h.ruta {
                                if enlace(ui, "Mostrar") {
                                    mostrar_en_finder(ruta);
                                }
                            }
                            if let Some(a) = &h.agente {
                                if boton_secundario(ui, "Desactivar", libre) {
                                    match alternar_agente(a, false) {
                                        Ok(()) => quitar = Some(i),
                                        Err(m) => e.errores.push(format!("{}: {m}", a.etiqueta)),
                                    }
                                }
                            }
                        });
                    });
                }
            });
        }
        if let Some(i) = quitar {
            if let Some(inf) = e.proteccion.as_mut() {
                let etiqueta = inf.hallazgos[i].agente.as_ref().map(|a| a.etiqueta.clone()).unwrap_or_default();
                inf.hallazgos.remove(i);
                self.aviso = Some((format!("{etiqueta} desactivado"), ui.input(|i| i.time)));
            }
            self.agentes = listar_agentes();
        }
        if inf.completo && inf.hallazgos.is_empty() {
            ui.add_space(20.0);
            vacio(ui, "Nada sospechoso en lo que arranca solo, extensiones ni perfiles.");
        }
        self.errores(ui, e);
        pedido
    }

    // ---------- historial ----------

    fn historial(&mut self, ui: &mut egui::Ui) {
        titulo(ui, "Historial", "Espacio liberado en cada limpieza, manual o automática.");
        if self.historial.is_empty() {
            vacio(ui, "Todavía no hay limpiezas.");
            return;
        }
        let acumulado: u64 = self.historial.iter().map(|h| h.1).sum();
        let n = self.historial.len() as u64;
        cifras(
            ui,
            &[
                ("Total liberado", formato(acumulado), "desde la primera".into()),
                ("Limpiezas", n.to_string(), "registradas".into()),
                ("Promedio", formato(acumulado / n.max(1)), "por limpieza".into()),
            ],
        );
        ui.add_space(28.0);

        etiqueta(ui, "Últimas limpiezas");
        ui.add_space(8.0);
        superficie(ui, |ui| {
            let ultimas: Vec<&(u64, u64)> = self.historial.iter().rev().take(16).rev().collect();
            let maximo = ultimas.iter().map(|h| h.1).max().unwrap_or(1).max(1);
            let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 180.0), Sense::hover());
            let p = ui.painter_at(rect);
            let alto = rect.height() - 40.0;
            let paso = rect.width() / ultimas.len().max(8) as f32;
            let base = rect.top() + 18.0 + alto;
            p.line_segment([egui::pos2(rect.left(), base), egui::pos2(rect.right(), base)], Stroke::new(1.0, LINEA));
            for (k, (ts, b)) in ultimas.iter().enumerate() {
                let h = (alto * *b as f32 / maximo as f32).max(3.0);
                let cx = rect.left() + paso * (k as f32 + 0.5);
                let ancho = (paso * 0.4).min(28.0);
                let col = Rect::from_min_max(egui::pos2(cx - ancho / 2.0, base - h), egui::pos2(cx + ancho / 2.0, base));
                p.rect_filled(col, 6.0, ACENTO);
                p.text(egui::pos2(cx, base - h - 9.0), Align2::CENTER_CENTER, formato(*b), FontId::proportional(10.0), SUAVE);
                p.text(egui::pos2(cx, base + 13.0), Align2::CENTER_CENTER, &fecha(*ts)[5..10], FontId::proportional(10.0), TENUE);
            }
        });
        ui.add_space(28.0);

        etiqueta(ui, "Registro");
        ui.add_space(4.0);
        let lista: Vec<(u64, u64)> = self.historial.iter().rev().take(30).copied().collect();
        for (ts, b) in lista {
            fila(ui, Fila { titulo: &fecha(ts), derecha: formato(b), ..Default::default() });
        }
    }

    // ---------- programacion ----------

    fn programacion(&mut self, ui: &mut egui::Ui, e: &mut Estado) {
        titulo(ui, "Programación", &format!("Limpieza automática con {PROGRAMADOR}, sin abrir la app."));
        superficie(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(t("Limpieza semanal", 15.0, TEXTO));
                    ui.label(t("Domingos a las 10:00 con tu selección actual de Limpieza.", 12.0, SUAVE));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let mut valor = self.programada;
                    if interruptor(ui, &mut valor, e.ocupado.is_none()) {
                        let r = if valor { programar() } else { desprogramar() };
                        if let Err(err) = r {
                            e.errores.push(format!("programación: {err}"));
                        }
                        self.programada = programada();
                    }
                });
            });
        });
        ui.add_space(28.0);
        ui.horizontal(|ui| {
            etiqueta(ui, "Registro de la limpieza automática");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if enlace(ui, "Abrir carpeta") {
                    mostrar_en_finder(&dir_datos());
                }
            });
        });
        ui.add_space(8.0);
        superficie(ui, |ui| {
            let log = leer_log();
            if log.is_empty() {
                ui.label(t("Sin ejecuciones todavía.", 13.0, SUAVE));
            }
            for l in log {
                ui.label(RichText::new(l).monospace().size(12.0).color(SUAVE));
            }
        });
        self.errores(ui, e);
    }

    // ---------- errores y dialogo ----------

    fn errores(&self, ui: &mut egui::Ui, e: &Estado) {
        if e.errores.is_empty() {
            return;
        }
        ui.add_space(28.0);
        egui::Frame::new()
            .fill(SUPERFICIE)
            .stroke(Stroke::new(1.0, PELIGRO.gamma_multiply(0.35)))
            .corner_radius(16.0)
            .inner_margin(20.0)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(t(format!("{} errores", e.errores.len()), 15.0, PELIGRO));
                    let permisos = e.errores.iter().any(|x| x.contains("not permitted") || x.contains("Permission denied"));
                    #[cfg(target_os = "macos")]
                    if permisos {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if boton_secundario(ui, "Dar acceso total al disco", true) {
                                let _ = cmd("open")
                                    .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles")
                                    .spawn();
                            }
                        });
                    }
                    #[cfg(not(target_os = "macos"))]
                    let _ = permisos;
                });
                ui.label(t(&format!("Archivos en uso o protegidos por {SO}. Cierra las apps e inténtalo de nuevo."), 12.0, SUAVE));
                ui.add_space(8.0);
                egui::ScrollArea::vertical().id_salt("errores").max_height(140.0).show(ui, |ui| {
                    for err in &e.errores {
                        ui.label(t(err, 12.0, TENUE));
                    }
                });
            });
    }

    /// Devuelve Some(true) si se confirma, Some(false) si se cancela.
    fn confirmar_limpieza(&self, ctx: &egui::Context, e: &Estado) -> Option<bool> {
        let sel: Vec<&Item> = e.items.iter().filter(|i| i.instalado && i.activo).collect();
        let (bytes, archivos, n) = seleccion(e);
        let irreversibles = sel.iter().any(|i| i.grupo == Grupo::Usuario);
        let mut decision = None;
        let marco = egui::Frame::new().fill(SUPERFICIE).stroke(Stroke::new(1.0, LINEA)).corner_radius(18.0).inner_margin(28.0);
        let r = egui::Modal::new(egui::Id::unique("confirmar_limpieza"))
            .frame(marco)
            .backdrop_color(Color32::from_black_alpha(170))
            .show(ctx, |ui| {
                ui.set_width(440.0);
                ui.label(t(format!("Limpiar {}", formato(bytes)), 24.0, TEXTO));
                ui.label(t(format!("{n} categorías, {} archivos.", miles(archivos)), 13.0, SUAVE));
                ui.add_space(16.0);
                egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                    for it in &sel {
                        ui.horizontal(|ui| {
                            ui.label(t(it.nombre, 13.0, SUAVE));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let tam = it.tamano.map(formato).unwrap_or_else(|| "al limpiar".into());
                                ui.label(t(tam, 13.0, TEXTO));
                            });
                        });
                    }
                });
                ui.add_space(12.0);
                if irreversibles {
                    ui.label(t("Incluye la Papelera: no se puede recuperar.", 12.0, AVISO));
                }
                if !self.abiertas.is_empty() {
                    ui.label(t(format!("Abiertas: {}. Se limpian igual; lo que estén usando lo recrean al momento.", self.abiertas.join(", ")), 12.0, AVISO));
                }
                // Enter solo, sin Cmd/Ctrl: Cmd/Ctrl+Enter es el atajo que abre este dialogo.
                if ui.input(|i| i.key_pressed(egui::Key::Enter) && !i.modifiers.command) {
                    decision = Some(true);
                }
                ui.add_space(20.0);
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if boton_primario(ui, "Limpiar ahora", true) {
                            decision = Some(true);
                        }
                        ui.add_space(8.0);
                        if enlace(ui, "Cancelar") {
                            decision = Some(false);
                        }
                    });
                });
            });
        if r.should_close() && decision.is_none() {
            decision = Some(false);
        }
        decision
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let estado = self.estado.clone();
        let mut guard = estado.lock().unwrap();
        let e: &mut Estado = &mut guard;

        let ocupado = e.ocupado.is_some();
        if ocupado {
            ctx.request_repaint();
        }
        if self.estaba_ocupado && !ocupado {
            self.historial = leer_historial();
        }
        self.estaba_ocupado = ocupado;
        let ahora_ui = ctx.input(|i| i.time);
        if let Some(a) = e.aviso.take() {
            self.aviso = Some((a, ahora_ui));
        }

        // Guarda la seleccion cuando cambia (la usa tambien la limpieza semanal).
        let seleccion_actual: Vec<bool> = e.items.iter().map(|i| i.activo).collect();
        if seleccion_actual != self.seleccion_guardada {
            guardar_seleccion(&e.items);
            self.seleccion_guardada = seleccion_actual;
        }

        // Atajos: Cmd/Ctrl+1..9 vistas, +R analizar, +Enter limpiar, Esc detener.
        let mut atajo: Option<Pedido> = None;
        let hay_seleccion = e.items.iter().any(|i| i.instalado && i.activo);
        ctx.input(|i| {
            let teclas = [egui::Key::Num1, egui::Key::Num2, egui::Key::Num3, egui::Key::Num4, egui::Key::Num5, egui::Key::Num6, egui::Key::Num7, egui::Key::Num8, egui::Key::Num9];
            if i.modifiers.command {
                for (k, (v, _)) in teclas.iter().zip(VISTAS) {
                    if i.key_pressed(*k) {
                        self.vista = v;
                    }
                }
                if i.key_pressed(egui::Key::R) && !ocupado {
                    atajo = Some(Pedido::Analizar);
                }
                if i.key_pressed(egui::Key::Enter) && !ocupado && !self.confirmar && hay_seleccion {
                    atajo = Some(Pedido::Limpiar);
                }
            }
            if i.key_pressed(egui::Key::Escape) && ocupado {
                atajo = Some(Pedido::Cancelar);
            }
        });

        egui::Panel::left("nav")
            .exact_size(220.0)
            .resizable(false)
            .frame(egui::Frame::new().fill(NAV).inner_margin(egui::Margin::symmetric(16, 20)))
            .show(ui, |ui| self.nav(ui, e));

        let mut pedido_pie = None;
        let con_pie = self.vista == Vista::Limpieza;
        if con_pie {
            egui::Panel::bottom("pie")
                .resizable(false)
                .frame(egui::Frame::new().fill(NAV).inner_margin(egui::Margin::symmetric(32, 16)))
                .show(ui, |ui| {
                    pedido_pie = self.pie_limpieza(ui, e);
                });
        }

        let pedido = egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BG).inner_margin(egui::Margin::symmetric(32, 28)))
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink(false)
                    .show(ui, |ui| {
                        // Ancho de lectura comodo, sin pasar del visible.
                        let ancho = ui.available_width().min(960.0);
                        ui.set_max_width(ancho);
                        match self.vista {
                            Vista::Resumen => self.resumen(ui, e),
                            Vista::Limpieza => self.limpieza(ui, e),
                            Vista::Desinstalar => self.desinstalar(ui, e),
                            Vista::Espacio => self.espacio(ui, e),
                            Vista::Mantenimiento => self.mantenimiento(ui, e),
                            Vista::Inicio => {
                                self.inicio(ui, e);
                                None
                            }
                            Vista::Proteccion => self.proteccion(ui, e),
                            Vista::Historial => {
                                self.historial(ui);
                                None
                            }
                            Vista::Programacion => {
                                self.programacion(ui, e);
                                None
                            }
                        }
                    })
                    .inner
            })
            .inner;

        // Aviso flotante.
        if let Some((texto, desde)) = self.aviso.clone() {
            if ahora_ui - desde < 6.0 {
                ctx.request_repaint_after(std::time::Duration::from_millis(500));
                let alto_pie = if con_pie { 90.0 } else { 24.0 };
                egui::Area::new(egui::Id::unique("aviso"))
                    .anchor(Align2::CENTER_BOTTOM, egui::vec2(110.0, -alto_pie))
                    .order(egui::Order::Foreground)
                    .show(&ctx, |ui| {
                        egui::Frame::new()
                            .fill(SUPERFICIE2)
                            .stroke(Stroke::new(1.0, LINEA))
                            .corner_radius(14.0)
                            .inner_margin(egui::Margin::symmetric(18, 12))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    let (r, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), Sense::hover());
                                    ui.painter().circle_filled(r.center(), 4.0, ACENTO);
                                    ui.label(t(&texto, 13.0, TEXTO));
                                    ui.add_space(8.0);
                                    if enlace(ui, "Cerrar") {
                                        self.aviso = None;
                                    }
                                });
                            });
                    });
            } else {
                self.aviso = None;
            }
        }

        let mut lanzar: Option<fn(Arc<Mutex<Estado>>)> = None;
        match pedido_pie.or(pedido).or(atajo) {
            Some(Pedido::Cancelar) => e.cancelar = true,
            Some(Pedido::Analizar) => lanzar = Some(escanear),
            Some(Pedido::Espacio) => lanzar = Some(escanear_espacio),
            Some(Pedido::Tarea) => lanzar = Some(ejecutar_tarea),
            Some(Pedido::Proteccion) => lanzar = Some(escanear_proteccion),
            Some(Pedido::Apps) => lanzar = Some(escanear_apps),
            Some(Pedido::Huerfanos) => lanzar = Some(quitar_huerfanos),
            Some(Pedido::Limpiar) => {
                self.abiertas = apps_abiertas(&e.items);
                self.confirmar = true;
            }
            None => {}
        }
        if let Some((i, abierta)) = self.app_modal {
            match self.confirmar_desinstalar(&ctx, e, i, abierta) {
                Some(true) => {
                    self.app_modal = None;
                    e.des.pedido = e.des.apps.get(i).cloned();
                    lanzar = Some(desinstalar);
                }
                Some(false) => self.app_modal = None,
                None => {}
            }
        }
        if self.confirmar {
            match self.confirmar_limpieza(&ctx, e) {
                Some(true) => {
                    self.confirmar = false;
                    preparar_limpieza(e);
                    self.vista = Vista::Resumen;
                    lanzar = Some(limpiar);
                }
                Some(false) => self.confirmar = false,
                None => {}
            }
        }

        if let Some(f) = lanzar {
            e.ocupado = Some("Iniciando...".into());
            e.progreso = None;
            e.cancelar = false;
            self.aviso = None;
            drop(guard);
            thread::spawn(move || f(estado));
        }
    }
}

fn preparar_limpieza(e: &mut Estado) {
    e.errores.clear();
    e.libre_despues = None;
    for it in e.items.iter_mut() {
        it.liberado = None;
    }
}
