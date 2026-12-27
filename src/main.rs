// Legend Code - VS Code-like IDE in Rust/egui. Dockable/floating panels, AI (Groq/Gemini/Ollama/HF/custom), plugins, everything configurable.
use eframe::egui;
use egui::{Color32, FontId, Key, Modifiers, RichText, TextFormat};
use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{channel, Receiver};

const VERSION: &str = "1.0.3";

// ---------- colours / themes ----------
#[derive(Clone, PartialEq)]
struct Palette {
    bg: Color32, fg: Color32, gutter_bg: Color32, gutter_fg: Color32,
    cursor: Color32, select_bg: Color32, keyword: Color32, string: Color32,
    comment: Color32, number: Color32, function: Color32, tag: Color32,
    attr: Color32, accent: Color32, panel_bg: Color32, panel_fg: Color32,
}
fn hex(s: &str) -> Color32 {
    let s = s.trim_start_matches('#');
    let v = u32::from_str_radix(s, 16).unwrap_or(0);
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}
fn to_hex(c: Color32) -> String { format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b()) }

fn theme_palette(name: &str) -> Palette {
    match name {
        "Midnight" => Palette { bg: hex("0a0f1e"), fg: hex("dbeafe"), gutter_bg: hex("0d1428"), gutter_fg: hex("4a5a7a"), cursor: hex("60a5fa"), select_bg: hex("1e3a5f"), keyword: hex("93c5fd"), string: hex("86efac"), comment: hex("64748b"), number: hex("fca5a5"), function: hex("67e8f9"), tag: hex("93c5fd"), attr: hex("a5f3fc"), accent: hex("60a5fa"), panel_bg: hex("0d1428"), panel_fg: hex("c9d4e8") },
        "Matrix" => Palette { bg: hex("000000"), fg: hex("00ff41"), gutter_bg: hex("001a05"), gutter_fg: hex("008f11"), cursor: hex("00ff41"), select_bg: hex("003b00"), keyword: hex("00ff41"), string: hex("7dff9a"), comment: hex("008f11"), number: hex("ccffcc"), function: hex("00e5ff"), tag: hex("00ff41"), attr: hex("7dff9a"), accent: hex("00ff41"), panel_bg: hex("001a05"), panel_fg: hex("00ff41") },
        "Dracula" => Palette { bg: hex("282a36"), fg: hex("f8f8f2"), gutter_bg: hex("21222c"), gutter_fg: hex("6272a4"), cursor: hex("f8f8f2"), select_bg: hex("44475a"), keyword: hex("ff79c6"), string: hex("f1fa8c"), comment: hex("6272a4"), number: hex("bd93f9"), function: hex("50fa7b"), tag: hex("ff79c6"), attr: hex("50fa7b"), accent: hex("bd93f9"), panel_bg: hex("21222c"), panel_fg: hex("f8f8f2") },
        "Solarized Dark" => Palette { bg: hex("002b36"), fg: hex("93a1a1"), gutter_bg: hex("073642"), gutter_fg: hex("586e75"), cursor: hex("93a1a1"), select_bg: hex("073642"), keyword: hex("859900"), string: hex("2aa198"), comment: hex("586e75"), number: hex("d33682"), function: hex("268bd2"), tag: hex("268bd2"), attr: hex("2aa198"), accent: hex("b58900"), panel_bg: hex("073642"), panel_fg: hex("93a1a1") },
        "Legend Light" => Palette { bg: hex("ffffff"), fg: hex("1a1a2e"), gutter_bg: hex("f0f0f5"), gutter_fg: hex("8a8aa3"), cursor: hex("1a1a2e"), select_bg: hex("b3d7ff"), keyword: hex("d73a49"), string: hex("22863a"), comment: hex("6a737d"), number: hex("e36209"), function: hex("6f42c1"), tag: hex("22863a"), attr: hex("6f42c1"), accent: hex("b58900"), panel_bg: hex("f0f0f5"), panel_fg: hex("1a1a2e") },
        _ => Palette { bg: hex("0a0d13"), fg: hex("eef2f8"), gutter_bg: hex("0e1219"), gutter_fg: hex("66738c"), cursor: hex("ffd60a"), select_bg: hex("2b4a73"), keyword: hex("ff5fd2"), string: hex("b6f09c"), comment: hex("6b7a99"), number: hex("ffb86c"), function: hex("38e1ff"), tag: hex("ff5fd2"), attr: hex("8be9fd"), accent: hex("ffd60a"), panel_bg: hex("151b2c"), panel_fg: hex("dde5f2") },
    }
}
const THEME_NAMES: [&str; 6] = ["Legend Dark", "Midnight", "Matrix", "Dracula", "Solarized Dark", "Legend Light"];

// ---------- UI styles: modern layered / liquid glass ----------
// Modern (default): floating cards on a darker base, depth from colour
// layers, subtle borders, gaps, rounded corners, no shadows.
// Liquid glass: translucent frosted cards over a soft colour backdrop
// (egui has no real backdrop blur, so blurred colour blobs behind the
// translucent panels give the frosted look), glossy bright edges,
// bigger rounding, soft shadow under floating windows.
const UI_STYLES: [(&str, &str); 2] = [("modern", "Modern layered"), ("glass", "Liquid glass")];
fn is_glass(style: &str) -> bool { style == "glass" }
fn ui_style_label(style: &str) -> &'static str {
    if is_glass(style) { "Liquid glass" } else { "Modern layered" }
}
fn alpha(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}
fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()))
}
impl Palette {
    /// Backdrop behind the cards (one layer below panel_bg).
    fn base(&self) -> Color32 { mix(self.panel_bg, Color32::BLACK, 0.38) }
    /// Raised layer above panel_bg (buttons, inputs, hover).
    fn raised(&self) -> Color32 { mix(self.panel_bg, self.panel_fg, 0.08) }
    fn hover(&self) -> Color32 { mix(self.panel_bg, self.panel_fg, 0.15) }
    fn border(&self) -> Color32 { mix(self.panel_bg, self.panel_fg, 0.20) }
}
/// Outer panel frame: base colour + gap so cards float with space around.
/// In glass mode it is transparent so the colour backdrop shows through.
fn gap_frame(pal: &Palette, _glass: bool) -> egui::Frame {
    let _ = pal;
    egui::Frame::none().fill(Color32::TRANSPARENT).inner_margin(7.0)
}
/// A floating card. Modern: opaque layered fill, subtle border, no shadow.
/// Glass: translucent frosted fill (editor card a touch more opaque so
/// code stays readable), glossy bright edge, bigger rounding.
fn card_frame(pal: &Palette, fill: Color32, glass: bool) -> egui::Frame {
    if glass {
        let a = if fill == pal.bg { 212 } else { 168 };
        let frosted = alpha(mix(fill, Color32::WHITE, 0.07), a);
        let edge = alpha(mix(pal.border(), Color32::WHITE, 0.55), 170);
        egui::Frame::none().fill(frosted).rounding(18.0)
            .stroke(egui::Stroke::new(1.0_f32, edge))
            .inner_margin(10.0)
    } else {
        egui::Frame::none().fill(fill).rounding(16.0)
            .stroke(egui::Stroke::new(1.0_f32, mix(pal.border(), pal.accent, 0.22)))
            .inner_margin(12.0)
    }
}
/// Glass backdrop: vertical gradient plus soft colour blobs. The blobs
/// sit behind the translucent cards, which is what reads as frosted
/// blur. Painted on the background layer every frame in glass mode.
fn paint_backdrop(ctx: &egui::Context, pal: &Palette, glass: bool) {
    let rect = ctx.screen_rect();
    let painter = ctx.layer_painter(egui::LayerId::background());
    let (ta, ba) = if glass { (0.16, 0.13) } else { (0.07, 0.05) };
    let top = mix(pal.base(), pal.accent, ta);
    let bottom = mix(pal.base(), pal.keyword, ba);
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), mix(top, pal.function, 0.25));
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.colored_vertex(rect.left_bottom(), mix(bottom, pal.accent, 0.20));
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(egui::Shape::mesh(mesh));
    // soft blobs: concentric translucent circles, faintest outside
    let blobs = [
        (egui::pos2(rect.left() + rect.width() * 0.12, rect.top() + rect.height() * 0.10), pal.accent),
        (egui::pos2(rect.right() - rect.width() * 0.10, rect.top() + rect.height() * 0.28), pal.function),
        (egui::pos2(rect.left() + rect.width() * 0.55, rect.bottom() - rect.height() * 0.08), pal.keyword),
        (egui::pos2(rect.right() - rect.width() * 0.35, rect.bottom() - rect.height() * 0.35), pal.string),
    ];
    let r_max = rect.width().max(rect.height()) * 0.42;
    for (centre, colour) in blobs {
        for i in (1..=10).rev() {
            let t = i as f32 / 10.0;
            painter.circle_filled(centre, r_max * t, alpha(colour, if glass { 7 } else { 3 }));
        }
    }
    if !glass { return; }
    // glossy sheen sweeping down from the top edge
    let sheen = egui::Rect::from_min_max(rect.left_top(),
        egui::pos2(rect.right(), rect.top() + rect.height() * 0.22));
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(sheen.left_top(), alpha(Color32::WHITE, 26));
    mesh.colored_vertex(sheen.right_top(), alpha(Color32::WHITE, 10));
    mesh.colored_vertex(sheen.right_bottom(), alpha(Color32::WHITE, 0));
    mesh.colored_vertex(sheen.left_bottom(), alpha(Color32::WHITE, 0));
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(egui::Shape::mesh(mesh));
}
fn apply_ui_style(ctx: &egui::Context, pal: &Palette, glass: bool) {
    let lum = 0.2126 * pal.panel_bg.r() as f32
        + 0.7152 * pal.panel_bg.g() as f32
        + 0.0722 * pal.panel_bg.b() as f32;
    let mut v = if lum > 150.0 { egui::Visuals::light() } else { egui::Visuals::dark() };
    if glass {
        v.panel_fill = Color32::TRANSPARENT;
        v.window_fill = alpha(mix(pal.panel_bg, Color32::WHITE, 0.07), 188);
        v.faint_bg_color = alpha(pal.raised(), 130);
        v.extreme_bg_color = alpha(pal.bg, 205);
        v.code_bg_color = alpha(pal.raised(), 150);
    } else {
        v.panel_fill = Color32::TRANSPARENT;
        v.window_fill = pal.panel_bg;
        v.faint_bg_color = pal.raised();
        v.extreme_bg_color = pal.bg;
        v.code_bg_color = pal.raised();
    }
    v.hyperlink_color = pal.accent;
    v.selection.bg_fill = pal.select_bg;
    v.selection.stroke = egui::Stroke::new(1.0_f32, pal.accent);
    if glass {
        v.window_rounding = egui::Rounding::same(20.0);
        v.menu_rounding = egui::Rounding::same(16.0);
        // glossy bright edge, like light catching the rim of the glass
        v.window_stroke = egui::Stroke::new(1.0_f32,
            alpha(mix(pal.border(), Color32::WHITE, 0.60), 190));
        let soft = egui::Shadow { offset: egui::vec2(0.0, 10.0), blur: 28.0,
            spread: 0.0, color: alpha(Color32::BLACK, 95) };
        v.window_shadow = soft;
        v.popup_shadow = soft;
    } else {
        v.window_rounding = egui::Rounding::same(18.0);
        v.menu_rounding = egui::Rounding::same(14.0);
        v.window_stroke = egui::Stroke::new(1.0_f32, pal.border());
        v.window_shadow = egui::Shadow::NONE;
        v.popup_shadow = egui::Shadow::NONE;
    }
    v.window_highlight_topmost = false;
    let r = egui::Rounding::same(if glass { 13.0 } else { 11.0 });
    v.widgets.noninteractive.bg_fill = pal.raised();
    v.widgets.noninteractive.weak_bg_fill = pal.raised();
    v.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, pal.border());
    v.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0_f32, pal.panel_fg);
    v.widgets.noninteractive.rounding = r;
    v.widgets.inactive.bg_fill = pal.raised();
    v.widgets.inactive.weak_bg_fill = pal.raised();
    v.widgets.inactive.bg_stroke = egui::Stroke::new(1.0_f32, pal.border());
    v.widgets.inactive.fg_stroke = egui::Stroke::new(1.0_f32, pal.panel_fg);
    v.widgets.inactive.rounding = r;
    v.widgets.hovered.bg_fill = mix(pal.hover(), pal.accent, 0.14);
    v.widgets.hovered.weak_bg_fill = mix(pal.hover(), pal.accent, 0.14);
    v.widgets.hovered.bg_stroke = egui::Stroke::new(1.0_f32, mix(pal.border(), pal.accent, 0.45));
    v.widgets.hovered.fg_stroke = egui::Stroke::new(1.0_f32, pal.panel_fg);
    v.widgets.hovered.rounding = r;
    v.widgets.active.bg_fill = mix(pal.panel_bg, pal.accent, 0.34);
    v.widgets.active.weak_bg_fill = mix(pal.panel_bg, pal.accent, 0.34);
    v.widgets.active.bg_stroke = egui::Stroke::new(1.0_f32, pal.accent);
    v.widgets.active.fg_stroke = egui::Stroke::new(1.0_f32, pal.accent);
    v.widgets.active.rounding = r;
    v.widgets.open = v.widgets.hovered;
    if glass {
        // widgets become frosted too, with a glossy hover edge
        for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive] {
            w.bg_fill = alpha(mix(pal.raised(), Color32::WHITE, 0.08), 140);
            w.weak_bg_fill = alpha(mix(pal.raised(), Color32::WHITE, 0.08), 110);
            w.bg_stroke = egui::Stroke::new(1.0_f32,
                alpha(mix(pal.border(), Color32::WHITE, 0.45), 150));
        }
        for w in [&mut v.widgets.hovered, &mut v.widgets.open] {
            w.bg_fill = alpha(mix(pal.hover(), Color32::WHITE, 0.12), 185);
            w.weak_bg_fill = alpha(mix(pal.hover(), Color32::WHITE, 0.12), 160);
            w.bg_stroke = egui::Stroke::new(1.0_f32,
                alpha(mix(pal.accent, Color32::WHITE, 0.45), 210));
        }
        v.widgets.active.bg_fill = alpha(mix(pal.panel_bg, pal.accent, 0.30), 195);
        v.widgets.active.weak_bg_fill = alpha(mix(pal.panel_bg, pal.accent, 0.30), 175);
    }
    ctx.set_visuals(v);
    ctx.style_mut(|s| {
        s.spacing.item_spacing = egui::vec2(10.0, 7.0);
        s.spacing.button_padding = egui::vec2(13.0, 6.0);
        s.spacing.scroll.floating = true;
        s.spacing.scroll.bar_width = 10.0;
        s.text_styles.insert(egui::TextStyle::Heading,
            FontId::proportional(21.0));
        s.text_styles.insert(egui::TextStyle::Body,
            FontId::proportional(14.0));
        s.text_styles.insert(egui::TextStyle::Button,
            FontId::proportional(14.0));
        s.text_styles.insert(egui::TextStyle::Small,
            FontId::proportional(12.0));
        s.spacing.window_margin = egui::Margin::same(12.0);
        s.spacing.menu_margin = egui::Margin::symmetric(10.0, 8.0);
        s.spacing.indent = 18.0;
        s.spacing.interact_size = egui::vec2(44.0, 27.0);
    });
}
const COLOUR_KEYS: [&str; 16] = ["bg","fg","gutter_bg","gutter_fg","cursor","select_bg","keyword","string","comment","number","function","tag","attr","accent","panel_bg","panel_fg"];
impl Palette {
    fn get(&self, k: &str) -> Color32 {
        match k { "bg"=>self.bg,"fg"=>self.fg,"gutter_bg"=>self.gutter_bg,"gutter_fg"=>self.gutter_fg,
            "cursor"=>self.cursor,"select_bg"=>self.select_bg,"keyword"=>self.keyword,"string"=>self.string,
            "comment"=>self.comment,"number"=>self.number,"function"=>self.function,"tag"=>self.tag,
            "attr"=>self.attr,"accent"=>self.accent,"panel_bg"=>self.panel_bg,_=>self.panel_fg }
    }
    fn set(&mut self, k: &str, c: Color32) {
        match k { "bg"=>self.bg=c,"fg"=>self.fg=c,"gutter_bg"=>self.gutter_bg=c,"gutter_fg"=>self.gutter_fg=c,
            "cursor"=>self.cursor=c,"select_bg"=>self.select_bg=c,"keyword"=>self.keyword=c,"string"=>self.string=c,
            "comment"=>self.comment=c,"number"=>self.number=c,"function"=>self.function=c,"tag"=>self.tag=c,
            "attr"=>self.attr=c,"accent"=>self.accent=c,"panel_bg"=>self.panel_bg=c,_=>self.panel_fg=c }
    }
}

// ---------- config ----------
#[derive(Clone)]
struct Config {
    theme: String, ui_style: String, custom: HashMap<String, String>, font_size: f32, font_file: String,
    tab_width: usize, indent_spaces: bool, line_numbers: bool, word_wrap: bool,
    auto_indent: bool, show_output: bool, output_height: f32,
    keys: HashMap<String, String>, run_commands: HashMap<String, String>,
    recent: Vec<String>,
    workspace_root: String, ai_provider: String,
    groq_key: String, groq_model: String, groq_complete_model: String,
    gemini_key: String, gemini_model: String, gemini_complete_model: String,
    ollama_url: String, ollama_model: String, ollama_complete_model: String,
    custom_base_url: String, custom_key: String,
    custom_model: String, custom_complete_model: String,
    hf_token: String, hf_model: String, hf_complete_model: String,
    ai_autocomplete: bool,
    layout: HashMap<String, String>, plugin_enabled: HashMap<String, bool>,
}
const ACTIONS: [(&str, &str, &str); 33] = [
    ("new","New tab","ctrl+n"), ("open","Open file","ctrl+o"), ("save","Save","ctrl+s"),
    ("save_as","Save as","ctrl+shift+s"), ("close_tab","Close tab","ctrl+w"), ("quit","Quit","ctrl+q"),
    ("find","Find","ctrl+f"), ("replace","Replace","ctrl+h"), ("goto_line","Go to line","ctrl+g"),
    ("run","Run","f5"), ("run_alt","Run (alt)","ctrl+r"), ("stop_run","Stop run","shift+f5"),
    ("comment","Toggle comment","ctrl+/"), ("zoom_in","Zoom in","ctrl+="),
    ("zoom_out","Zoom out","ctrl+-"), ("zoom_reset","Zoom reset","ctrl+0"),
    ("settings","Settings","ctrl+,"), ("next_tab","Next tab","ctrl+tab"),
    ("duplicate_line","Duplicate line","ctrl+d"), ("output_toggle","Toggle output","ctrl+j"),
    ("cut","Cut","ctrl+x"), ("copy","Copy","ctrl+c"), ("paste","Paste","ctrl+v"),
    ("select_all","Select all","ctrl+a"), ("update","Update from GitHub","ctrl+u"),
    ("toggle_explorer","Toggle Explorer panel","ctrl+b"),
    ("toggle_ai","Toggle AI panel","ctrl+alt+a"),
    ("toggle_terminal","Toggle Terminal panel","ctrl+`"),
    ("toggle_workspace","Toggle Workspace panel","ctrl+alt+w"),
    ("toggle_plugins","Toggle Plugins panel","ctrl+alt+p"),
    ("ai_complete","AI autocomplete","ctrl+space"),
    ("open_folder","Open folder (workspace)","ctrl+shift+o"),
    ("save_all","Save all","ctrl+alt+s"),
];
const UPDATE_REPO: &str = "mathurMaster47/LegendCode";
// Groq shut down llama-3.3-70b-versatile / llama-3.1-8b-instant for
// free/developer tiers on 2026-08-16; these are Groq's named replacements
// (verified against the account model list 2026-12-26).
const DEFAULT_GROQ_MODEL: &str = "openai/gpt-oss-120b";
const DEFAULT_GROQ_COMPLETE_MODEL: &str = "openai/gpt-oss-20b";
const RETIRED_GROQ_MODELS: [&str; 2] = ["llama-3.3-70b-versatile", "llama-3.1-8b-instant"];
/// Saved configs from older versions still name the retired Llama models;
/// swap those (or blanks) for the current defaults on load.
fn migrate_groq_models(c: &mut Config) {
    if c.groq_model.trim().is_empty() || RETIRED_GROQ_MODELS.contains(&c.groq_model.trim()) {
        c.groq_model = DEFAULT_GROQ_MODEL.into();
    }
    if c.groq_complete_model.trim().is_empty()
        || RETIRED_GROQ_MODELS.contains(&c.groq_complete_model.trim()) {
        c.groq_complete_model = DEFAULT_GROQ_COMPLETE_MODEL.into();
    }
}
impl Default for Config {
    fn default() -> Self {
        Config { theme: "Legend Dark".into(), ui_style: "modern".into(), custom: HashMap::new(), font_size: 14.0,
            font_file: String::new(), tab_width: 4, indent_spaces: true, line_numbers: true,
            word_wrap: false, auto_indent: true, show_output: true, output_height: 170.0,
            keys: ACTIONS.iter().map(|(a,_,d)| (a.to_string(), d.to_string())).collect(),
            run_commands: HashMap::new(), recent: Vec::new(),
            workspace_root: String::new(), ai_provider: "groq".into(),
            groq_key: String::new(),
            groq_model: DEFAULT_GROQ_MODEL.into(),
            groq_complete_model: DEFAULT_GROQ_COMPLETE_MODEL.into(),
            gemini_key: String::new(), gemini_model: "gemini-3.8-flash".into(),
            gemini_complete_model: "gemini-3.1-flash-lite".into(),
            ollama_url: "http://localhost:11434".into(),
            ollama_model: "llama3.2".into(), ollama_complete_model: String::new(),
            custom_base_url: "https://api.openai.com/v1".into(), custom_key: String::new(),
            custom_model: String::new(), custom_complete_model: String::new(),
            hf_token: String::new(), hf_model: "openai/gpt-oss-120b".into(),
            hf_complete_model: "openai/gpt-oss-20b".into(),
            ai_autocomplete: true, layout: HashMap::new(), plugin_enabled: HashMap::new() }
    }
}
fn config_path() -> PathBuf {
    let base = std::env::var("XDG_CONFIG_HOME").map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".config"));
    base.join("legend-code").join("config.txt")
}
impl Config {
    fn load() -> Self {
        let mut c = Config::default();
        if let Ok(text) = std::fs::read_to_string(config_path()) {
            for line in text.lines() {
                let Some((k, v)) = line.split_once('=') else { continue };
                let (k, v) = (k.trim(), v.trim());
                match k {
                    "theme" => c.theme = v.into(),
                    "ui_style" => c.ui_style = if is_glass(v) { "glass".into() } else { "modern".into() },
                    "font_size" => c.font_size = v.parse().unwrap_or(14.0),
                    "font_file" => c.font_file = v.into(),
                    "tab_width" => c.tab_width = v.parse().unwrap_or(4),
                    "indent_spaces" => c.indent_spaces = v == "true",
                    "line_numbers" => c.line_numbers = v == "true",
                    "word_wrap" => c.word_wrap = v == "true",
                    "auto_indent" => c.auto_indent = v == "true",
                    "show_output" => c.show_output = v == "true",
                    "output_height" => c.output_height = v.parse().unwrap_or(170.0),
                    "workspace_root" => c.workspace_root = v.into(),
                    "ai_provider" => c.ai_provider = v.into(),
                    "groq_key" => c.groq_key = v.into(),
                    "groq_model" => c.groq_model = v.into(),
                    "groq_complete_model" => c.groq_complete_model = v.into(),
                    "gemini_key" => c.gemini_key = v.into(),
                    "gemini_model" => c.gemini_model = v.into(),
                    "gemini_complete_model" => c.gemini_complete_model = v.into(),
                    "ollama_url" => c.ollama_url = v.into(),
                    "ollama_model" => c.ollama_model = v.into(),
                    "ollama_complete_model" => c.ollama_complete_model = v.into(),
                    "custom_base_url" => c.custom_base_url = v.into(),
                    "custom_key" => c.custom_key = v.into(),
                    "custom_model" => c.custom_model = v.into(),
                    "custom_complete_model" => c.custom_complete_model = v.into(),
                    "hf_token" => c.hf_token = v.into(),
                    "hf_model" => c.hf_model = v.into(),
                    "hf_complete_model" => c.hf_complete_model = v.into(),
                    "ai_autocomplete" => c.ai_autocomplete = v == "true",
                    _ => {
                        if let Some(x) = k.strip_prefix("colour.") { c.custom.insert(x.into(), v.into()); }
                        else if let Some(x) = k.strip_prefix("key.") { c.keys.insert(x.into(), v.into()); }
                        else if let Some(x) = k.strip_prefix("run.") { c.run_commands.insert(x.into(), v.into()); }
                        else if k == "recent" { c.recent.push(v.into()); }
                        else if let Some(x) = k.strip_prefix("panel.") { c.layout.insert(x.into(), v.into()); }
                        else if let Some(x) = k.strip_prefix("plugin.") {
                            if let Some(name) = x.strip_suffix(".enabled") {
                                c.plugin_enabled.insert(name.into(), v == "true");
                            }
                        }
                    }
                }
            }
        }
        migrate_groq_models(&mut c);
        c
    }
    fn save(&self) {
        let p = config_path();
        if let Some(d) = p.parent() { let _ = std::fs::create_dir_all(d); }
        let mut s = format!("theme={}\nui_style={}\nfont_size={}\nfont_file={}\ntab_width={}\nindent_spaces={}\nline_numbers={}\nword_wrap={}\nauto_indent={}\nshow_output={}\noutput_height={}\n",
            self.theme, self.ui_style, self.font_size, self.font_file, self.tab_width, self.indent_spaces,
            self.line_numbers, self.word_wrap, self.auto_indent, self.show_output, self.output_height);
        for (k, v) in &self.custom { s += &format!("colour.{k}={v}\n"); }
        for (k, v) in &self.keys { s += &format!("key.{k}={v}\n"); }
        for (k, v) in &self.run_commands { if !v.trim().is_empty() { s += &format!("run.{k}={v}\n"); } }
        for r in &self.recent { s += &format!("recent={r}\n"); }
        s += &format!("workspace_root={}\nai_provider={}\ngroq_key={}\ngroq_model={}\ngroq_complete_model={}\ngemini_key={}\ngemini_model={}\ngemini_complete_model={}\nollama_url={}\nollama_model={}\nollama_complete_model={}\ncustom_base_url={}\ncustom_key={}\ncustom_model={}\ncustom_complete_model={}\nhf_token={}\nhf_model={}\nhf_complete_model={}\nai_autocomplete={}\n",
            self.workspace_root, self.ai_provider,
            self.groq_key, self.groq_model, self.groq_complete_model,
            self.gemini_key, self.gemini_model, self.gemini_complete_model,
            self.ollama_url, self.ollama_model, self.ollama_complete_model,
            self.custom_base_url, self.custom_key,
            self.custom_model, self.custom_complete_model,
            self.hf_token, self.hf_model, self.hf_complete_model,
            self.ai_autocomplete);
        for (k, v) in &self.layout { s += &format!("panel.{k}={v}\n"); }
        for (k, v) in &self.plugin_enabled { s += &format!("plugin.{k}.enabled={v}\n"); }
        let _ = std::fs::write(&p, s);
        #[cfg(unix)]
        { use std::os::unix::fs::PermissionsExt;
          let _ = std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600)); }
    }
    fn palette(&self) -> Palette {
        let mut p = theme_palette(&self.theme);
        for (k, v) in &self.custom { p.set(k, hex(v)); }
        p
    }
}

// ---------- keybindings ----------
fn parse_key(s: &str) -> Option<(Modifiers, Key)> {
    let mut m = Modifiers::NONE; let mut key = None;
    for part in s.to_lowercase().split('+') {
        match part.trim() {
            "ctrl" | "control" => m.ctrl = true,
            "shift" => m.shift = true,
            "alt" => m.alt = true,
            "cmd" | "command" | "super" => m.command = true,
            other => key = key_from_name(other),
        }
    }
    key.map(|k| (m, k))
}
fn key_from_name(s: &str) -> Option<Key> {
    use Key::*;
    Some(match s {
        "a"=>A,"b"=>B,"c"=>C,"d"=>D,"e"=>E,"f"=>F,"g"=>G,"h"=>H,"i"=>I,"j"=>J,"k"=>K,"l"=>L,
        "m"=>M,"n"=>N,"o"=>O,"p"=>P,"q"=>Q,"r"=>R,"s"=>S,"t"=>T,"u"=>U,"v"=>V,"w"=>W,"x"=>X,
        "y"=>Y,"z"=>Z,"0"=>Num0,"1"=>Num1,"2"=>Num2,"3"=>Num3,"4"=>Num4,"5"=>Num5,"6"=>Num6,
        "7"=>Num7,"8"=>Num8,"9"=>Num9,"f1"=>F1,"f2"=>F2,"f3"=>F3,"f4"=>F4,"f5"=>F5,"f6"=>F6,
        "f7"=>F7,"f8"=>F8,"f9"=>F9,"f10"=>F10,"f11"=>F11,"f12"=>F12,"tab"=>Tab,"enter"=>Enter,
        "escape"|"esc"=>Escape,"space"=>Space,"backspace"=>Backspace,"delete"=>Delete,
        "/"| "slash"=>Slash, ","|"comma"=>Comma, "."|"period"=>Period, "="|"plus"|"equals"=>Equals,
        "-"|"minus"=>Minus, ";"|"semicolon"=>Semicolon, "'"|"quote"=>Quote,
        "["|"openbracket"=>OpenBracket, "]"|"closebracket"=>CloseBracket,
        "`"|"backtick"|"grave"=>Backtick,
        _ => return None,
    })
}
fn key_name(k: Key) -> String {
    format!("{:?}", k).to_lowercase()
        .replace("num", "").replace("slash", "/").replace("comma", ",")
        .replace("period", ".").replace("equals", "=").replace("minus", "-")
}

// ---------- languages ----------
fn language_for(path: Option<&Path>) -> &'static str {
    let Some(p) = path else { return "Python" };
    match p.file_name().and_then(|n| n.to_str()).unwrap_or("") {
        "Makefile" | "Dockerfile" | ".bashrc" | ".zshrc" => return "Shell",
        _ => {}
    }
    match p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase().as_str() {
        "py"|"pyw" => "Python", "js"|"mjs"|"jsx" => "JavaScript", "ts"|"tsx" => "TypeScript",
        "html"|"htm" => "HTML", "css"|"scss" => "CSS", "rs" => "Rust",
        "c"|"h" => "C", "cpp"|"cc"|"hpp" => "C++", "sh"|"bash"|"zsh" => "Shell",
        "json" => "JSON", "md"|"markdown" => "Markdown", "java" => "Java", "go" => "Go",
        "rb" => "Ruby", "php" => "PHP", "lua" => "Lua", "sql" => "SQL",
        "yaml"|"yml" => "YAML", "toml" => "TOML", "xml" => "XML", "ini"|"cfg" => "INI",
        _ => "Text",
    }
}
const ALL_LANGS: [&str; 20] = ["Python","JavaScript","TypeScript","HTML","CSS","Rust","C","C++","Shell","JSON","Markdown","Java","Go","Ruby","PHP","Lua","SQL","YAML","TOML","Text"];
fn keywords(lang: &str) -> &'static str {
    match lang {
        "Python" => "and as assert async await break class continue def del elif else except finally for from global if import in is lambda nonlocal not or pass raise return try while with yield True False None print len range str int float list dict set tuple bool type isinstance super self",
        "JavaScript" => "const let var function return if else for while do switch case break continue new class extends super this typeof instanceof in of try catch finally throw async await yield import export from default delete void null undefined true false console",
        "TypeScript" => "const let var function return if else for while switch case break continue new class extends implements interface type enum namespace public private protected readonly abstract async await import export from default null undefined true false this typeof instanceof in of try catch throw",
        "Rust" => "fn let mut const static ref move return if else match for while loop break continue struct enum impl trait pub use mod crate self Self super where async await dyn box type unsafe extern true false Some None Ok Err println vec",
        "C" => "int char void float double long short unsigned signed const static struct union enum typedef return if else for while do switch case break continue sizeof extern volatile NULL printf scanf malloc free",
        "C++" => "int char void float double long short unsigned const static struct class public private protected virtual template typename namespace using return if else for while do switch case break continue new delete this nullptr true false cout cin endl std",
        "Java" => "public private protected class interface extends implements static final void int long double float boolean char byte short new return if else for while do switch case break continue try catch finally throw throws this super null true false System String",
        "Go" => "func var const type struct interface map chan go defer return if else for range switch case break continue select package import nil true false fmt string int bool error make len append",
        "Shell" => "if then else elif fi for while do done case esac function return echo exit local export source in set shift",
        "Ruby" => "def end class module if elsif else unless while until for return yield require puts nil true false self begin rescue ensure then do",
        "PHP" => "function return if else elseif while for foreach as switch case break continue class public private protected static new echo null true false try catch throw use namespace",
        "Lua" => "local function end if then else elseif while do for in return break repeat until nil true false and or not print pairs ipairs require",
        "SQL" => "SELECT FROM WHERE INSERT INTO VALUES UPDATE SET DELETE CREATE TABLE DROP ALTER JOIN LEFT RIGHT INNER OUTER ON GROUP BY ORDER HAVING LIMIT AS AND OR NOT NULL PRIMARY KEY",
        "CSS" => "important media keyframes from to",
        _ => "",
    }
}
fn comment_prefix(lang: &str) -> &'static str {
    match lang {
        "Python"|"Shell"|"Ruby"|"YAML"|"TOML"|"INI" => "#",
        "SQL"|"Lua" => "--",
        _ => "//",
    }
}
fn run_argv(path: &Path, overrides: &HashMap<String, String>) -> Result<Vec<String>, String> {
    let lang = language_for(Some(path));
    if let Some(cmd) = overrides.get(lang).filter(|c| !c.trim().is_empty()) {
        let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        let filled = cmd.replace("{file}", &path.display().to_string())
            .replace("{dir}", &path.parent().map(|p| p.display().to_string()).unwrap_or_default())
            .replace("{name}", stem);
        return Ok(vec!["sh".into(), "-c".into(), filled]);
    }
    let f = path.display().to_string();
    let exe = path.with_extension("").display().to_string();
    let argv: Vec<String> = match lang {
        "Python" => vec!["python3".into(), f],
        "JavaScript" => vec!["node".into(), f],
        "TypeScript" => vec!["npx".into(), "tsx".into(), f],
        "Shell" => vec!["bash".into(), f],
        "Rust" => vec!["sh".into(), "-c".into(), format!("rustc '{f}' -o '{exe}' && '{exe}'")],
        "C" => vec!["sh".into(), "-c".into(), format!("gcc '{f}' -o '{exe}' && '{exe}'")],
        "C++" => vec!["sh".into(), "-c".into(), format!("g++ '{f}' -o '{exe}' && '{exe}'")],
        "Go" => vec!["go".into(), "run".into(), f],
        "Ruby" => vec!["ruby".into(), f],
        "PHP" => vec!["php".into(), f],
        "Lua" => vec!["lua".into(), f],
        "Java" => vec!["sh".into(), "-c".into(), format!("cd '{}' && javac '{}' && java '{}'",
            path.parent().map(|p| p.display().to_string()).unwrap_or_default(),
            path.file_name().and_then(|n| n.to_str()).unwrap_or(""),
            path.file_stem().and_then(|s| s.to_str()).unwrap_or(""))],
        "JSON" => vec!["python3".into(), "-m".into(), "json.tool".into(), f],
        "HTML" => vec!["xdg-open".into(), f],
        _ => return Err(format!("No runner for {lang} - set one in Settings -> Run commands.")),
    };
    Ok(argv)
}

// ---------- syntax highlighting ----------

/// Map galley rows to logical line numbers. A row starts a new logical line
/// if it is the first row or the previous row ended with a newline; wrapped
/// continuation rows get no number. Returns (row_index, line_number) pairs.
/// Painting numbers from the TextEdit galley (instead of a separate Label,
/// whose height clipped partway inside the ScrollArea) keeps the gutter
/// aligned with the text all the way down, wrapped or not.
fn line_number_rows(ends_with_newline: &[bool]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut line = 1usize;
    for (i, _) in ends_with_newline.iter().enumerate() {
        if i == 0 || ends_with_newline[i - 1] {
            out.push((i, line));
            line += 1;
        }
    }
    out
}

fn highlight_job(text: &str, lang: &str, pal: &Palette, size: f32, wrap: f32) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob { wrap: egui::text::TextWrapping { max_width: wrap, ..Default::default() }, ..Default::default() };
    let kw: std::collections::HashSet<&str> = keywords(lang).split_whitespace().collect();
    let fmt = |c: Color32, italic: bool| TextFormat {
        font_id: FontId::monospace(size), color: c, italics: italic,
        line_height: Some(size * 1.35), ..Default::default()
    };
    for (li, line) in text.split('\n').enumerate() {
        if li > 0 { job.append("\n", 0.0, fmt(pal.fg, false)); }
        if lang == "Markdown" && line.trim_start().starts_with('#') {
            job.append(line, 0.0, fmt(pal.keyword, false)); continue;
        }
        let chars: Vec<char> = line.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            let rest: String = chars[i..].iter().collect();
            // comments
            let is_comment = (rest.starts_with('#') && matches!(lang, "Python"|"Shell"|"Ruby"|"YAML"|"TOML"|"INI"))
                || (rest.starts_with("//") && matches!(lang, "JavaScript"|"TypeScript"|"Rust"|"C"|"C++"|"Java"|"Go"|"PHP"|"CSS"))
                || (rest.starts_with("--") && matches!(lang, "SQL"|"Lua"))
                || (rest.starts_with("<!--") && matches!(lang, "HTML"|"XML"));
            if is_comment {
                job.append(&rest, 0.0, fmt(pal.comment, true)); break;
            }
            if rest.starts_with("/*") && matches!(lang, "CSS"|"C"|"C++"|"Java"|"JavaScript"|"TypeScript"|"Rust"|"Go"|"PHP") {
                let end = rest.find("*/").map(|e| e + 2).unwrap_or(rest.len());
                job.append(&rest[..end], 0.0, fmt(pal.comment, true));
                i += rest[..end].chars().count(); continue;
            }
            let ch = chars[i];
            if ch == '"' || ch == '\'' || ch == '`' {
                let mut j = i + 1;
                while j < chars.len() {
                    if chars[j] == '\\' { j += 2; continue; }
                    if chars[j] == ch { j += 1; break; }
                    j += 1;
                }
                let s: String = chars[i..j.min(chars.len())].iter().collect();
                job.append(&s, 0.0, fmt(pal.string, false)); i = j; continue;
            }
            if ch.is_ascii_digit() {
                let mut j = i;
                while j < chars.len() && (chars[j].is_alphanumeric() || chars[j] == '.' || chars[j] == '_') { j += 1; }
                let s: String = chars[i..j].iter().collect();
                job.append(&s, 0.0, fmt(pal.number, false)); i = j; continue;
            }
            if ch == '<' && matches!(lang, "HTML"|"XML") {
                let mut j = i + 1;
                if j < chars.len() && chars[j] == '/' { j += 1; }
                while j < chars.len() && (chars[j].is_alphanumeric() || chars[j] == '-') { j += 1; }
                let s: String = chars[i..j].iter().collect();
                job.append(&s, 0.0, fmt(pal.tag, false)); i = j; continue;
            }
            if ch.is_alphabetic() || ch == '_' {
                let mut j = i;
                while j < chars.len() && (chars[j].is_alphanumeric() || chars[j] == '_') { j += 1; }
                let word: String = chars[i..j].iter().collect();
                let next = chars.get(j).copied();
                let colour = if kw.contains(word.as_str()) { pal.keyword }
                    else if next == Some('(') { pal.function }
                    else if next == Some('=') && matches!(lang, "HTML"|"XML") { pal.attr }
                    else if next == Some(':') && matches!(lang, "CSS"|"JSON"|"YAML") { pal.attr }
                    else { pal.fg };
                job.append(&word, 0.0, fmt(colour, false)); i = j; continue;
            }
            job.append(&ch.to_string(), 0.0, fmt(pal.fg, false)); i += 1;
        }
    }
    job
}

// ---------- dockable panels ----------
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Dock { Left, Right, Top, Bottom, Float, Hidden }
impl Dock {
    fn as_str(&self) -> &'static str {
        match self { Dock::Left=>"left", Dock::Right=>"right", Dock::Top=>"top",
            Dock::Bottom=>"bottom", Dock::Float=>"float", Dock::Hidden=>"hidden" }
    }
    fn from_str(s: &str) -> Dock {
        match s { "right"=>Dock::Right, "top"=>Dock::Top, "bottom"=>Dock::Bottom,
            "float"=>Dock::Float, "hidden"=>Dock::Hidden, _=>Dock::Left }
    }
    fn label(&self) -> &'static str {
        match self { Dock::Left=>"< Left", Dock::Right=>"Right >", Dock::Top=>"^ Top",
            Dock::Bottom=>"v Bottom", Dock::Float=>"[] Floating", Dock::Hidden=>"x Hidden" }
    }
}
const DOCKS: [Dock; 6] = [Dock::Left, Dock::Right, Dock::Top, Dock::Bottom, Dock::Float, Dock::Hidden];
// (id, title, default dock, default size)
const PANELS: [(&str, &str, Dock, f32); 6] = [
    ("explorer", "Explorer", Dock::Left, 240.0),
    ("workspace", "Workspace", Dock::Hidden, 240.0),
    ("ai", "AI", Dock::Right, 320.0),
    ("terminal", "Terminal", Dock::Bottom, 190.0),
    ("output", "Output", Dock::Hidden, 170.0),
    ("plugins", "Plugins", Dock::Hidden, 280.0),
];
fn panel_title(id: &str) -> &'static str {
    PANELS.iter().find(|p| p.0 == id).map(|p| p.1).unwrap_or("Panel")
}
impl Config {
    fn dock_of(&self, id: &str) -> Dock {
        if let Some(v) = self.layout.get(&format!("{id}.dock")) { return Dock::from_str(v); }
        PANELS.iter().find(|p| p.0 == id).map(|p| p.2).unwrap_or(Dock::Hidden)
    }
    fn set_dock(&mut self, id: &str, d: Dock) {
        self.layout.insert(format!("{id}.dock"), d.as_str().into());
    }
    fn panel_size(&self, id: &str) -> f32 {
        self.layout.get(&format!("{id}.size")).and_then(|v| v.parse().ok())
            .unwrap_or_else(|| PANELS.iter().find(|p| p.0 == id).map(|p| p.3).unwrap_or(240.0))
    }
    fn set_panel_size(&mut self, id: &str, size: f32) {
        self.layout.insert(format!("{id}.size"), format!("{size:.0}"));
    }
    fn float_rect(&self, id: &str) -> Option<egui::Rect> {
        let v = self.layout.get(&format!("{id}.float"))?;
        let n: Vec<f32> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
        if n.len() == 4 { Some(egui::Rect::from_min_size(egui::pos2(n[0], n[1]), egui::vec2(n[2], n[3]))) }
        else { None }
    }
    fn set_float_rect(&mut self, id: &str, r: egui::Rect) {
        self.layout.insert(format!("{id}.float"),
            format!("{:.0},{:.0},{:.0},{:.0}", r.min.x, r.min.y, r.width(), r.height()));
    }
    fn reset_layout(&mut self) { self.layout.clear(); }
}

// ---------- AI providers (all OpenAI-compatible chat completions) ----------
// Groq, Gemini, Ollama (local), Hugging Face router, or any custom
// OpenAI-compatible endpoint (OpenAI, OpenRouter, ...). Keys come from
// Settings, environment variables, or ~/.config/la-discoteca.env, and are
// never printed or logged; they reach curl via a 0600 temp config file.
const AI_PROVIDERS: [(&str, &str); 5] = [
    ("groq", "Groq"), ("gemini", "Gemini"), ("ollama", "Ollama"),
    ("huggingface", "Hugging Face"), ("custom", "Custom"),
];
fn ai_provider_label(cfg: &Config) -> &'static str {
    AI_PROVIDERS.iter().find(|(id, _)| *id == cfg.ai_provider)
        .map(|(_, label)| *label).unwrap_or("Groq")
}
fn env_file_value(needles: &[&str]) -> Option<String> {
    let home = std::env::var("HOME").unwrap_or_default();
    let text = std::fs::read_to_string(
        PathBuf::from(home).join(".config/la-discoteca.env")).ok()?;
    for line in text.lines() {
        let line = line.trim().trim_start_matches("export ").trim();
        if let Some((k, v)) = line.split_once('=') {
            let k = k.trim().to_uppercase();
            if needles.iter().all(|n| k.contains(n)) {
                let v = v.trim().trim_matches('"').trim_matches('\'');
                if !v.is_empty() { return Some(v.to_string()); }
            }
        }
    }
    None
}
fn ai_key(cfg: &Config) -> Option<String> {
    let (field, envs, needles): (&str, &[&str], &[&str]) = match cfg.ai_provider.as_str() {
        "gemini" => (&cfg.gemini_key, &["GEMINI_API_KEY", "GOOGLE_API_KEY"], &["GEMINI", "KEY"]),
        "huggingface" => (&cfg.hf_token, &["HF_TOKEN", "HUGGINGFACE_API_KEY"], &["HF", "TOKEN"]),
        "custom" => (&cfg.custom_key, &[], &[]),
        "ollama" => return None,
        _ => (&cfg.groq_key, &["GROQ_API_KEY"], &["GROQ", "KEY"]),
    };
    if !field.trim().is_empty() { return Some(field.trim().to_string()); }
    for e in envs {
        if let Ok(k) = std::env::var(e) {
            if !k.trim().is_empty() { return Some(k.trim().to_string()); }
        }
    }
    if needles.is_empty() { None } else { env_file_value(needles) }
}
fn chat_url(base: &str) -> String {
    let b = base.trim().trim_end_matches('/');
    if b.ends_with("/chat/completions") { b.to_string() }
    else { format!("{b}/chat/completions") }
}
/// (url, key, model) for the selected provider; `complete` picks the fast model.
fn ai_endpoint(cfg: &Config, complete: bool) -> (String, Option<String>, String) {
    let pick = |chat: &String, fast: &String| {
        if complete && !fast.trim().is_empty() { fast.clone() } else { chat.clone() }
    };
    match cfg.ai_provider.as_str() {
        "gemini" => ("https://generativelanguage.googleapis.com/v1beta/openai/chat/completions".into(),
            ai_key(cfg), pick(&cfg.gemini_model, &cfg.gemini_complete_model)),
        "ollama" => {
            let base = if cfg.ollama_url.trim().is_empty() { "http://localhost:11434" } else { cfg.ollama_url.trim() };
            let b = base.trim_end_matches('/');
            let url = if b.ends_with("/v1") || b.ends_with("/chat/completions") {
                chat_url(b)
            } else { format!("{b}/v1/chat/completions") };
            (url, None, pick(&cfg.ollama_model, &cfg.ollama_complete_model))
        }
        "huggingface" => ("https://router.huggingface.co/v1/chat/completions".into(),
            ai_key(cfg), pick(&cfg.hf_model, &cfg.hf_complete_model)),
        "custom" => (chat_url(&cfg.custom_base_url), ai_key(cfg),
            pick(&cfg.custom_model, &cfg.custom_complete_model)),
        _ => ("https://api.groq.com/openai/v1/chat/completions".into(),
            ai_key(cfg), pick(&cfg.groq_model, &cfg.groq_complete_model)),
    }
}
fn ai_ready(cfg: &Config) -> bool {
    match cfg.ai_provider.as_str() {
        "ollama" => true,
        "custom" => !cfg.custom_base_url.trim().is_empty() && !cfg.custom_model.trim().is_empty(),
        _ => ai_key(cfg).is_some(),
    }
}
fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 16);
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""), '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"), '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}
/// Extract the first `"content":"..."` (or error `"message":"..."`) string.
fn json_extract(json: &str, field: &str) -> Option<String> {
    let needle = format!("\"{field}\"");
    let mut search_from = 0;
    while let Some(pos) = json[search_from..].find(&needle) {
        let after = search_from + pos + needle.len();
        let rest = json[after..].trim_start();
        if let Some(rest) = rest.strip_prefix(':') {
            let rest = rest.trim_start();
            if let Some(rest) = rest.strip_prefix('"') {
                let mut out = String::new();
                let mut chars = rest.chars();
                while let Some(c) = chars.next() {
                    match c {
                        '"' => return Some(out),
                        '\\' => match chars.next() {
                            Some('n') => out.push('\n'), Some('t') => out.push('\t'),
                            Some('r') => out.push('\r'), Some('"') => out.push('"'),
                            Some('\\') => out.push('\\'), Some('/') => out.push('/'),
                            Some('u') => {
                                let hex: String = chars.by_ref().take(4).collect();
                                if let Some(ch) = u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
                                    out.push(ch);
                                }
                            }
                            Some(other) => out.push(other), None => break,
                        },
                        c => out.push(c),
                    }
                }
                return Some(out);
            }
        }
        search_from = after;
    }
    None
}

// ---------- big-file AI context ----------
// Like Copilot, never send a whole big file: autocomplete sends a window
// around the cursor, chat/explain sends a cached outline (definitions with
// line numbers) plus the most relevant chunks, and every request is trimmed
// to a per-provider input-token cap, oldest history first.
fn estimate_tokens(s: &str) -> usize { (s.chars().count() + 3) / 4 }
/// Conservative input-token budget per provider (free tiers have low
/// tokens-per-minute limits, e.g. Groq; Ollama local context is small).
fn ai_input_token_cap(cfg: &Config, complete: bool) -> usize {
    match (cfg.ai_provider.as_str(), complete) {
        ("gemini", false) => 60_000, ("gemini", true) => 12_000,
        ("ollama", false) => 3_000, ("ollama", true) => 2_000,
        ("huggingface", false) => 8_000, ("huggingface", true) => 3_000,
        ("custom", false) => 16_000, ("custom", true) => 4_000,
        (_, false) => 5_000, (_, true) => 2_500, // Groq (default)
    }
}
fn truncate_middle(s: &str, max_chars: usize) -> String {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= max_chars { return s.to_string(); }
    if max_chars < 40 { return chars[..max_chars].iter().collect(); }
    let marker = "\n... [trimmed to fit AI token cap] ...\n";
    let keep = max_chars - marker.chars().count();
    let head = keep * 2 / 3;
    let tail = keep - head;
    let mut out: String = chars[..head].iter().collect();
    out += marker;
    out += &chars[chars.len() - tail..].iter().collect::<String>();
    out
}
/// Drop oldest messages first until system+messages fit the cap; if the
/// newest message alone is still too big, trim its middle.
fn trim_messages_to_cap(system: &str, messages: &[(String, String)],
                        cap_tokens: usize) -> Vec<(String, String)> {
    let budget = cap_tokens.saturating_mul(4)
        .saturating_sub(system.chars().count() + 64).max(256);
    let mut out: Vec<(String, String)> = messages.to_vec();
    let total = |v: &[(String, String)]| v.iter().map(|(_, c)| c.chars().count()).sum::<usize>();
    while out.len() > 1 && total(&out) > budget { out.remove(0); }
    if let Some(last) = out.last_mut() {
        if last.1.chars().count() > budget {
            last.1 = truncate_middle(&last.1, budget);
        }
    }
    out
}
/// Autocomplete context: ~100 lines before the cursor, 20 after, with
/// <CURSOR> at the exact spot, fitted to the token cap (oldest lines go
/// first, then farthest suffix lines, then a char window for huge lines).
fn cursor_context(text: &str, cursor_char: usize, cap_tokens: usize) -> String {
    let lines: Vec<&str> = text.split('\n').collect();
    let mut remaining = cursor_char;
    let mut cur_line = lines.len() - 1;
    let mut cur_col = lines[cur_line].chars().count();
    for (i, line) in lines.iter().enumerate() {
        let n = line.chars().count();
        if remaining <= n { cur_line = i; cur_col = remaining; break; }
        remaining -= n + 1;
    }
    let mut start = cur_line.saturating_sub(100);
    let mut end = (cur_line + 21).min(lines.len());
    let render = |start: usize, end: usize| -> String {
        let mut parts: Vec<String> = Vec::new();
        for i in start..end {
            if i == cur_line {
                let chars: Vec<char> = lines[i].chars().collect();
                let col = cur_col.min(chars.len());
                let before: String = chars[col.saturating_sub(4000)..col].iter().collect();
                let after: String = chars[col..(col + 2000).min(chars.len())].iter().collect();
                parts.push(format!("{before}<CURSOR>{after}"));
            } else {
                parts.push(truncate_middle(lines[i], 500));
            }
        }
        parts.join("\n")
    };
    let mut out = render(start, end);
    while estimate_tokens(&out) > cap_tokens && start < cur_line {
        start += 1; out = render(start, end);
    }
    while estimate_tokens(&out) > cap_tokens && end > cur_line + 1 {
        end -= 1; out = render(start, end);
    }
    if estimate_tokens(&out) > cap_tokens {
        // One huge line (minified code): keep a char window around the cursor.
        let budget = cap_tokens.saturating_mul(4).max(256);
        if let Some(pos) = out.find("<CURSOR>") {
            let chars: Vec<char> = out.chars().collect();
            let marker = out[..pos].chars().count();
            let lo = marker.saturating_sub(budget * 3 / 4);
            let hi = (lo + budget).min(chars.len());
            out = chars[lo..hi].iter().collect();
        } else {
            out = truncate_middle(&out, budget);
        }
    }
    out
}
#[derive(Clone)]
struct AiFileIndex {
    hash: u64, line_count: usize,
    outline: Vec<String>, chunks: Vec<(usize, usize)>, // line ranges, end exclusive
}
#[derive(Default)]
struct AiIndexCache { map: HashMap<String, AiFileIndex>, builds: usize }
fn ai_text_hash(text: &str) -> u64 {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let mut h = DefaultHasher::new();
    text.hash(&mut h);
    h.finish()
}
fn is_outline_line(trimmed: &str) -> bool {
    const PREFIXES: &[&str] = &[
        "fn ", "pub fn ", "pub async fn ", "async fn ", "def ", "async def ",
        "class ", "pub struct ", "struct ", "pub enum ", "enum ", "trait ",
        "pub trait ", "impl ", "interface ", "function ", "export function ",
        "export class ", "export const ", "const ", "static ", "type ",
        "pub type ", "pub const ", "pub static ", "mod ", "pub mod ",
        "func ", "public ", "private ", "protected ", "# ", "## ", "### ",
    ];
    PREFIXES.iter().any(|p| trimmed.starts_with(p))
        || (trimmed.contains('(') && trimmed.ends_with('{')
            && !trimmed.starts_with("if ") && !trimmed.starts_with("for ")
            && !trimmed.starts_with("while ") && trimmed.len() < 120)
}
fn build_ai_file_index(text: &str) -> AiFileIndex {
    let lines: Vec<&str> = text.split('\n').collect();
    let mut outline = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let t = line.trim();
        if !t.is_empty() && is_outline_line(t) {
            outline.push(format!("{}: {}", i + 1, truncate_middle(t, 160)));
        }
    }
    if outline.len() > 300 {
        let tail: Vec<String> = outline.split_off(outline.len() - 150);
        outline.truncate(150);
        outline.push("... [outline trimmed] ...".into());
        outline.extend(tail);
    }
    let mut chunks = Vec::new();
    let mut start = 0usize;
    let mut chars = 0usize;
    for i in 0..lines.len() {
        chars += lines[i].chars().count() + 1;
        if (i + 1 - start >= 80 || chars >= 6000) && i + 1 < lines.len() {
            chunks.push((start, i + 1));
            start = i + 1; chars = 0;
        }
    }
    if start < lines.len() || chunks.is_empty() { chunks.push((start, lines.len())); }
    AiFileIndex { hash: ai_text_hash(text), line_count: lines.len(), outline, chunks }
}
/// Cached per file: repeated asks reuse the outline/chunk index until the
/// text actually changes (hash check), so big files stay fast.
fn cached_ai_file_index(cache: &mut AiIndexCache, key: &str, text: &str) -> AiFileIndex {
    let hash = ai_text_hash(text);
    if cache.map.get(key).map(|ix| ix.hash) != Some(hash) {
        cache.builds += 1;
        cache.map.insert(key.to_string(), build_ai_file_index(text));
    }
    cache.map.get(key).unwrap().clone()
}
fn ai_query_keywords(query: &str) -> Vec<String> {
    const STOP: &[&str] = &["the", "this", "that", "file", "code", "explain",
        "briefly", "find", "bugs", "improvements", "show", "corrected",
        "what", "does", "how", "why", "with", "from", "into", "please"];
    let mut out: Vec<String> = Vec::new();
    for w in query.to_lowercase().split(|c: char| !c.is_alphanumeric() && c != '_') {
        if w.len() >= 3 && !STOP.contains(&w) && !out.iter().any(|x| x == w) {
            out.push(w.to_string());
        }
    }
    out.truncate(24);
    out
}
/// Chat/explain context. Small files go whole; big files send the outline
/// plus the chunks most relevant to the question and the cursor, fitted to
/// the provider cap. The rest of the file is chunked in the cached index,
/// not sent.
fn ai_file_context(cache: &mut AiIndexCache, key: &str, text: &str, lang: &str,
                   query: &str, cursor_line: Option<usize>,
                   cap_tokens: usize) -> String {
    let budget_chars = cap_tokens.saturating_mul(4);
    if text.chars().count() <= budget_chars / 2 {
        return format!("```{lang}\n{text}\n```");
    }
    let index = cached_ai_file_index(cache, key, text);
    let lines: Vec<&str> = text.split('\n').collect();
    let keywords = ai_query_keywords(query);
    let mut scored: Vec<(i64, usize)> = index.chunks.iter().enumerate().map(|(ci, &(s, e))| {
        let chunk = lines[s..e].join("\n").to_lowercase();
        let mut score: i64 = keywords.iter()
            .map(|k| chunk.matches(k.as_str()).count().min(8) as i64 * 10).sum();
        if ci == 0 { score += 5; } // imports / top of file
        if let Some(cur) = cursor_line {
            if cur >= s && cur < e { score += 100; }
            else {
                let dist = if cur < s { s - cur } else { cur - e };
                if dist < 200 { score += 20; }
            }
        }
        (score, ci)
    }).collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0));
    // Outline gets at most a quarter of the budget.
    let mut outline = String::new();
    for entry in &index.outline {
        if outline.chars().count() + entry.chars().count() + 1 > budget_chars / 4 { break; }
        outline += entry; outline += "\n";
    }
    let header = format!(
        "Large {lang} file: {} lines, {} chunks. Only the outline and the most relevant sections are included; line numbers are shown. Do not assume the omitted sections are empty.\n\nOutline:\n{}\nRelevant sections:\n",
        index.line_count, index.chunks.len(),
        if outline.is_empty() { "(no definitions found)\n".to_string() } else { outline });
    let mut selected: Vec<usize> = Vec::new();
    let mut used = header.chars().count();
    for &(_, ci) in &scored {
        let (s, e) = index.chunks[ci];
        let size: usize = lines[s..e].iter().map(|l| l.chars().count() + 24).sum();
        if used + size <= budget_chars || selected.is_empty() {
            selected.push(ci); used += size;
        }
    }
    selected.sort_unstable();
    let mut out = header;
    for &ci in &selected {
        let (s, e) = index.chunks[ci];
        out += &format!("\n--- lines {}-{} ---\n", s + 1, e);
        for i in s..e { out += &format!("{}: {}\n", i + 1, truncate_middle(lines[i], 500)); }
    }
    if selected.len() < index.chunks.len() {
        out += &format!("\n[{} of {} sections omitted to fit the AI token cap]\n",
            index.chunks.len() - selected.len(), index.chunks.len());
    }
    if estimate_tokens(&out) > cap_tokens {
        out = truncate_middle(&out, budget_chars);
    }
    out
}

/// Blocking chat call via curl. The key goes in a 0600 temp curl config,
/// never in argv. Returns assistant text or an error message.
fn ai_chat(cfg: &Config, complete: bool, system: &str,
           messages: &[(String, String)], max_tokens: u32) -> Result<String, String> {
    let (url, key, model) = ai_endpoint(cfg, complete);
    let label = ai_provider_label(cfg);
    if model.trim().is_empty() {
        return Err(format!("No {label} model set - Settings -> AI."));
    }
    if cfg.ai_provider != "ollama" && cfg.ai_provider != "custom" && key.is_none() {
        return Err(format!("No {label} key found. Add one in Settings -> AI."));
    }
    let trimmed = trim_messages_to_cap(system, messages,
        ai_input_token_cap(cfg, complete));
    let mut msgs = format!("{{\"role\":\"system\",\"content\":\"{}\"}}", json_escape(system));
    for (role, content) in &trimmed {
        msgs += &format!(",{{\"role\":\"{}\",\"content\":\"{}\"}}", role, json_escape(content));
    }
    let body = format!("{{\"model\":\"{}\",\"messages\":[{}],\"max_tokens\":{},\"temperature\":0.3}}",
        json_escape(&model), msgs, max_tokens);
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos()).unwrap_or(0);
    let dir = std::env::temp_dir().join(format!("legend-ai-{stamp}"));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let cfg_file = dir.join("curl.conf");
    let body_file = dir.join("body.json");
    let auth = match &key {
        Some(k) if !k.is_empty() => format!("header = \"Authorization: Bearer {k}\"\n"),
        _ => String::new(),
    };
    let _ = std::fs::write(&cfg_file, format!(
        "url = \"{url}\"\nrequest = \"POST\"\n{auth}header = \"Content-Type: application/json\"\ndata-binary = \"@{}\"\nsilent\nshow-error\nmax-time = 60\n",
        body_file.display()));
    #[cfg(unix)]
    { use std::os::unix::fs::PermissionsExt;
      let _ = std::fs::set_permissions(&cfg_file, std::fs::Permissions::from_mode(0o600)); }
    let _ = std::fs::write(&body_file, &body);
    let result = Command::new("curl").args(["-K", &cfg_file.display().to_string()]).output();
    let _ = std::fs::remove_dir_all(&dir);
    let out = result.map_err(|e| format!("curl failed: {e}"))?;
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    if let Some(content) = json_extract(&text, "content") {
        if !content.is_empty() { return Ok(content); }
    }
    if let Some(msg) = json_extract(&text, "message") {
        return Err(format!("{label}: {msg}"));
    }
    let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
    Err(if err.is_empty() {
        format!("{label} returned no content (check model/key in Settings -> AI).")
    } else { format!("{label}: {err}") })
}

// ---------- plugins ----------
// Folder-based: ~/.config/legend-code/plugins/<folder>/plugin.txt
//   name=Word Count
//   description=Counts words in the current file
//   version=1.0.0
//   command=python3 {plugin_dir}/word_count.py {file}
//   on_save=false
// Placeholders: {file} {dir} {name} {workspace} {plugin_dir}
// Env also set: LEGEND_FILE LEGEND_DIR LEGEND_WORKSPACE LEGEND_PLUGIN_DIR
#[derive(Clone)]
struct Plugin {
    id: String, name: String, description: String, version: String,
    command: String, on_save: bool, dir: PathBuf,
}
fn plugins_dir() -> PathBuf {
    let base = std::env::var("XDG_CONFIG_HOME").map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".config"));
    base.join("legend-code").join("plugins")
}
fn parse_manifest(id: &str, dir: &Path, text: &str) -> Option<Plugin> {
    let mut p = Plugin { id: id.into(), name: id.into(), description: String::new(),
        version: String::new(), command: String::new(), on_save: false, dir: dir.to_path_buf() };
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') { continue; }
        if let Some((k, v)) = line.split_once('=') {
            match k.trim() {
                "name" => p.name = v.trim().into(),
                "description" => p.description = v.trim().into(),
                "version" => p.version = v.trim().into(),
                "command" => p.command = v.trim().into(),
                "on_save" => p.on_save = v.trim() == "true",
                _ => {}
            }
        }
    }
    if p.command.is_empty() { None } else { Some(p) }
}
const EXAMPLE_PLUGINS: [(&str, &str, &str, &str); 3] = [
    ("word-count", "plugin.txt",
     "name=Word Count\ndescription=Counts lines, words and characters in the current file\nversion=1.0.0\ncommand=python3 {plugin_dir}/word_count.py {file}\non_save=false\n",
     "word_count.py"),
    ("todo-finder", "plugin.txt",
     "name=TODO Finder\ndescription=Lists TODO/FIXME lines across the workspace\nversion=1.0.0\ncommand=python3 {plugin_dir}/todo_finder.py {workspace}\non_save=false\n",
     "todo_finder.py"),
    ("git-status", "plugin.txt",
     "name=Git Status\ndescription=Shows git status of the workspace\nversion=1.0.0\ncommand=git -C {workspace} status --short --branch\non_save=false\n",
     ""),
];
const WORD_COUNT_PY: &str = "import sys\np = sys.argv[1] if len(sys.argv) > 1 else ''\ntry:\n    t = open(p, encoding='utf-8', errors='replace').read()\nexcept Exception as e:\n    print('word-count:', e); raise SystemExit\nprint(f'{p}')\nprint(f'lines: {t.count(chr(10)) + (1 if t else 0)}  words: {len(t.split())}  chars: {len(t)}')\n";
const TODO_FINDER_PY: &str = "import os, sys\nroot = sys.argv[1] if len(sys.argv) > 1 else '.'\nhits = 0\nfor dp, dns, fns in os.walk(root):\n    dns[:] = [d for d in dns if d not in ('.git', 'target', 'node_modules', '__pycache__')]\n    for fn in fns:\n        p = os.path.join(dp, fn)\n        try:\n            for i, line in enumerate(open(p, encoding='utf-8', errors='ignore'), 1):\n                if 'TODO' in line or 'FIXME' in line:\n                    print(f'{p}:{i}: {line.strip()[:120]}'); hits += 1\n        except Exception:\n            pass\nprint(f'{hits} TODO/FIXME line(s)')\n";
fn install_example_plugins() {
    let base = plugins_dir();
    for (id, manifest_name, manifest, script) in EXAMPLE_PLUGINS {
        let dir = base.join(id);
        if dir.exists() { continue; }
        if std::fs::create_dir_all(&dir).is_ok() {
            let _ = std::fs::write(dir.join(manifest_name), manifest);
            match script {
                "word_count.py" => { let _ = std::fs::write(dir.join(script), WORD_COUNT_PY); }
                "todo_finder.py" => { let _ = std::fs::write(dir.join(script), TODO_FINDER_PY); }
                _ => {}
            }
        }
    }
}
fn load_plugins() -> Vec<Plugin> {
    install_example_plugins();
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir(plugins_dir()) {
        let mut dirs: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
        dirs.sort();
        for dir in dirs {
            let id = dir.file_name().and_then(|n| n.to_str()).unwrap_or("").to_string();
            if let Ok(text) = std::fs::read_to_string(dir.join("plugin.txt")) {
                if let Some(p) = parse_manifest(&id, &dir, &text) { out.push(p); }
            }
        }
    }
    out
}
fn plugin_command(p: &Plugin, file: &Path, workspace: &Path) -> String {
    p.command
        .replace("{plugin_dir}", &p.dir.display().to_string())
        .replace("{file}", &file.display().to_string())
        .replace("{dir}", &file.parent().map(|d| d.display().to_string()).unwrap_or_default())
        .replace("{name}", file.file_stem().and_then(|s| s.to_str()).unwrap_or(""))
        .replace("{workspace}", &workspace.display().to_string())
}


// ---------- app ----------
struct Doc { path: Option<PathBuf>, text: String, saved_text: String }
impl Doc {
    fn dirty(&self) -> bool { self.text != self.saved_text }
    fn title(&self) -> String {
        let name = self.path.as_ref().and_then(|p| p.file_name()).and_then(|n| n.to_str()).unwrap_or("Untitled");
        format!("{}{}", if self.dirty() { "*  " } else { "" }, name)
    }
    fn lang(&self) -> &'static str { language_for(self.path.as_deref()) }
}

enum Dialog { None, Open, SaveAs, OpenFolder, Settings, Find, Replace, Goto, ConfirmClose(usize), ConfirmQuit }
struct App {
    cfg: Config, docs: Vec<Doc>, active: usize, dialog: Dialog,
    editor_focus_pending: bool,
    output: String, child: Option<Child>, out_rx: Option<Receiver<String>>,
    chooser_dir: PathBuf, chooser_name: String,
    find_text: String, replace_text: String, find_msg: String, goto_text: String,
    settings_tab: usize, capturing: Option<String>, status_msg: String,
    cursor_line: usize, cursor_col: usize, cursor_index: usize,
    expanded: std::collections::HashSet<PathBuf>,
    ai_messages: Vec<(String, String)>, ai_input: String,
    ai_rx: Option<Receiver<Result<String, String>>>, ai_busy: bool,
    suggestion: Option<String>,
    suggest_rx: Option<Receiver<Result<String, String>>>,
    last_text_hash: u64, last_change_time: f64, suggest_for_hash: u64,
    term_output: String, term_input: String, term_history: Vec<String>,
    term_hist_idx: Option<usize>, term_rx: Option<Receiver<String>>,
    plugins: Vec<Plugin>, explorer_new_name: String, git_status: String,
    ai_index_cache: AiIndexCache,
    layout_dirty: bool,
}
impl App {
    fn new(cc: &eframe::CreationContext<'_>, files: Vec<String>) -> Self {
        let cfg = Config::load();
        // try to load a nicer monospace font (JetBrainsMono Nerd Font on the Chromebook)
        let candidates = [
            cfg.font_file.clone(),
            format!("{}/.local/share/fonts/JetBrainsMonoNerdFont-Regular.ttf", std::env::var("HOME").unwrap_or_default()),
            format!("{}/.fonts/JetBrainsMonoNerdFont-Regular.ttf", std::env::var("HOME").unwrap_or_default()),
            "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf".into(),
        ];
        for cand in candidates.iter().filter(|c| !c.is_empty()) {
            if let Ok(bytes) = std::fs::read(cand) {
                let mut fonts = egui::FontDefinitions::default();
                fonts.font_data.insert("legend-mono".into(),
                    egui::FontData::from_owned(bytes).into());
                fonts.families.entry(egui::FontFamily::Monospace).or_default()
                    .insert(0, "legend-mono".into());
                // Also as a fallback for proportional UI text, so glyphs the
                // default UI font lacks do not render as tofu boxes.
                fonts.families.entry(egui::FontFamily::Proportional).or_default()
                    .push("legend-mono".into());
                cc.egui_ctx.set_fonts(fonts);
                break;
            }
        }
        let mut cfg = cfg;
        if cfg.workspace_root.is_empty() || !Path::new(&cfg.workspace_root).is_dir() {
            cfg.workspace_root = std::env::var("HOME").unwrap_or_else(|_| "/".into());
        }
        let ws = PathBuf::from(&cfg.workspace_root);
        let mut app = App { cfg, docs: Vec::new(), active: 0, dialog: Dialog::None,
            editor_focus_pending: true,
            output: String::new(), child: None, out_rx: None,
            chooser_dir: ws,
            chooser_name: String::new(), find_text: String::new(), replace_text: String::new(),
            find_msg: String::new(), goto_text: String::new(), settings_tab: 0,
            capturing: None, status_msg: String::new(), cursor_line: 1, cursor_col: 1,
            cursor_index: 0, expanded: std::collections::HashSet::new(),
            ai_messages: Vec::new(), ai_input: String::new(), ai_rx: None, ai_busy: false,
            suggestion: None, suggest_rx: None, last_text_hash: 0, last_change_time: 0.0,
            suggest_for_hash: 0, term_output: String::new(), term_input: String::new(),
            term_history: Vec::new(), term_hist_idx: None, term_rx: None,
            plugins: load_plugins(), explorer_new_name: String::new(),
            git_status: String::new(), layout_dirty: false,
            ai_index_cache: AiIndexCache::default() };
        if files.is_empty() {
            app.docs.push(Doc { path: None,
                text: "# Legend Code - your IDE. Panels dock anywhere: use the arrows in a panel header,\n# or Settings (Ctrl+,) -> Layout. AI panel on the right (Groq), terminal below,\n# plugins via View -> Plugins. F5 / Ctrl+R runs, Ctrl+U updates.\n\nprint('legends never die...')\n".into(),
                saved_text: String::new() });
            app.docs[0].saved_text = app.docs[0].text.clone();
        } else {
            for f in files { app.open_path(PathBuf::from(f)); }
            if app.docs.is_empty() { app.new_doc(); }
        }
        app
    }
    fn new_doc(&mut self) {
        self.docs.push(Doc { path: None, text: String::new(), saved_text: String::new() });
        self.active = self.docs.len() - 1;
        self.editor_focus_pending = true;
    }
    fn open_path(&mut self, path: PathBuf) {
        if let Some(i) = self.docs.iter().position(|d| d.path.as_deref() == Some(path.as_path())) {
            self.active = i; self.editor_focus_pending = true; return;
        }
        match std::fs::read_to_string(&path) {
            Ok(text) => {
                // replace a pristine untitled tab
                if self.docs.len() == 1 && self.docs[0].path.is_none() && !self.docs[0].dirty() {
                    self.docs.clear();
                }
                self.docs.push(Doc { path: Some(path.clone()), saved_text: text.clone(), text });
                self.active = self.docs.len() - 1;
                self.editor_focus_pending = true;
                let p = path.display().to_string();
                self.cfg.recent.retain(|r| r != &p);
                self.cfg.recent.insert(0, p);
                self.cfg.recent.truncate(12);
                self.cfg.save();
            }
            Err(e) => self.status_msg = format!("Could not open {}: {e}", path.display()),
        }
    }
    fn save_active(&mut self) -> bool {
        let Some(path) = self.docs[self.active].path.clone() else {
            self.dialog = Dialog::SaveAs;
            self.chooser_name = "untitled.py".into();
            return false;
        };
        self.write_doc(self.active, path)
    }
    fn write_doc(&mut self, idx: usize, path: PathBuf) -> bool {
        match std::fs::write(&path, &self.docs[idx].text) {
            Ok(()) => {
                self.docs[idx].saved_text = self.docs[idx].text.clone();
                self.docs[idx].path = Some(path.clone());
                self.status_msg = format!("Saved {}", path.display());
                let p = path.display().to_string();
                self.cfg.recent.retain(|r| r != &p);
                self.cfg.recent.insert(0, p); self.cfg.recent.truncate(12); self.cfg.save();
                self.run_on_save_plugins();
                true
            }
            Err(e) => { self.status_msg = format!("Save failed: {e}"); false }
        }
    }
    fn run_active(&mut self) {
        if self.docs[self.active].dirty() || self.docs[self.active].path.is_none() {
            if !self.save_active() { return; }
        }
        let path = self.docs[self.active].path.clone().unwrap();
        self.show_panel("output", Dock::Bottom);
        self.output.clear();
        match run_argv(&path, &self.cfg.run_commands) {
            Err(msg) => self.output = msg + "\n",
            Ok(argv) => {
                self.output = format!("$ {}\n", argv.join(" "));
                self.stop_child();
                match Command::new(&argv[0]).args(&argv[1..])
                    .current_dir(path.parent().unwrap_or(Path::new("/")))
                    .stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()
                {
                    Ok(mut child) => {
                        let (tx, rx) = channel();
                        for pipe in [child.stdout.take().map(|p| Box::new(p) as Box<dyn std::io::Read + Send>),
                                     child.stderr.take().map(|p| Box::new(p) as Box<dyn std::io::Read + Send>)]
                            .into_iter().flatten() {
                            let tx = tx.clone();
                            std::thread::spawn(move || {
                                for line in BufReader::new(pipe).lines() {
                                    if let Ok(l) = line { let _ = tx.send(l + "\n"); }
                                }
                            });
                        }
                        self.child = Some(child); self.out_rx = Some(rx);
                    }
                    Err(e) => self.output += &format!("Failed to start '{}': {e}\nIs it installed? Set a run command in Settings -> Run commands.\n", argv[0]),
                }
            }
        }
    }
    fn stop_child(&mut self) {
        if let Some(mut c) = self.child.take() { let _ = c.kill(); let _ = c.wait(); }
    }
    fn update_from_github(&mut self) {
        self.show_panel("output", Dock::Bottom);
        self.output = format!("Checking {UPDATE_REPO} for updates (you have v{VERSION})...\n");
        let (tx, rx) = channel();
        self.out_rx = Some(rx);
        std::thread::spawn(move || {
            let send = |s: String| { let _ = tx.send(s); };
            let fetch = |url: &str| -> Option<String> {
                Command::new("curl").args(["-fsSL", "--max-time", "20", url]).output().ok()
                    .filter(|o| o.status.success())
                    .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
            };
            let version_url = format!("https://raw.githubusercontent.com/{UPDATE_REPO}/main/VERSION");
            let Some(remote) = fetch(&version_url) else {
                send(format!("Could not reach {UPDATE_REPO} (repo not created yet, or no network).\nCreate the repo, push this source with a VERSION file, then Ctrl+U works.\n"));
                return;
            };
            let remote = remote.trim().to_string();
            if remote == VERSION {
                send(format!("Already up to date (v{VERSION}).\n")); return;
            }
            send(format!("Update available: v{VERSION} -> v{remote}. Downloading source...\n"));
            let tmp = std::env::temp_dir().join("legend-code-update");
            let _ = std::fs::remove_dir_all(&tmp);
            let _ = std::fs::create_dir_all(&tmp);
            let tarball = format!("https://codeload.github.com/{UPDATE_REPO}/tar.gz/refs/heads/main");
            let steps: Vec<(String, Vec<String>)> = vec![
                ("download".into(), vec!["sh".into(), "-c".into(),
                    format!("curl -fsSL '{tarball}' | tar -xz -C '{}' --strip-components=1", tmp.display())]),
                ("build (this takes a minute)".into(), vec!["sh".into(), "-c".into(),
                    format!("cd '{}' && export PATH=\"$HOME/.cargo/bin:$PATH\" && cargo build --release", tmp.display())]),
            ];
            for (label, argv) in steps {
                send(format!("{label}...\n"));
                match Command::new(&argv[0]).args(&argv[1..]).output() {
                    Ok(o) if o.status.success() => {}
                    Ok(o) => { send(format!("{label} failed:\n{}\n", String::from_utf8_lossy(&o.stderr))); return; }
                    Err(e) => { send(format!("{label} failed: {e}\n")); return; }
                }
            }
            let built = tmp.join("target/release/legend-code");
            let dest = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("legend-code"));
            let backup = dest.with_extension("old");
            let _ = std::fs::copy(&dest, &backup);
            match std::fs::copy(&built, &dest) {
                Ok(_) => {
                    #[cfg(unix)]
                    { use std::os::unix::fs::PermissionsExt;
                      let _ = std::fs::set_permissions(&dest, std::fs::Permissions::from_mode(0o755)); }
                    send(format!("Updated to v{remote}. Quit (Ctrl+Q) and reopen Legend Code to use it.\n"));
                }
                Err(e) => send(format!("Could not replace {}: {e}\nNew binary is at {}\n", dest.display(), built.display())),
            }
        });
    }
    fn toggle_comment(&mut self) {
        let doc = &mut self.docs[self.active];
        let prefix = comment_prefix(doc.lang());
        let line_idx = self.cursor_line.saturating_sub(1);
        let mut lines: Vec<String> = doc.text.split('\n').map(|s| s.to_string()).collect();
        if line_idx < lines.len() {
            let l = &lines[line_idx];
            lines[line_idx] = if l.trim_start().starts_with(prefix) {
                l.replacen(&format!("{prefix} "), "", 1).replacen(prefix, "", 1)
            } else { format!("{prefix} {l}") };
            doc.text = lines.join("\n");
        }
    }
    fn duplicate_line(&mut self) {
        let doc = &mut self.docs[self.active];
        let line_idx = self.cursor_line.saturating_sub(1);
        let mut lines: Vec<String> = doc.text.split('\n').map(|s| s.to_string()).collect();
        if line_idx < lines.len() {
            let l = lines[line_idx].clone();
            lines.insert(line_idx + 1, l);
            doc.text = lines.join("\n");
        }
    }
    fn workspace(&self) -> PathBuf { PathBuf::from(&self.cfg.workspace_root) }
    fn toggle_panel(&mut self, id: &str) {
        let cur = self.cfg.dock_of(id);
        let default = PANELS.iter().find(|p| p.0 == id).map(|p| p.2).unwrap_or(Dock::Left);
        let next = if cur == Dock::Hidden {
            if default == Dock::Hidden { Dock::Left } else { default }
        } else { Dock::Hidden };
        self.cfg.set_dock(id, next);
        self.cfg.save();
    }
    fn show_panel(&mut self, id: &str, fallback: Dock) {
        if self.cfg.dock_of(id) == Dock::Hidden {
            self.cfg.set_dock(id, fallback);
            self.cfg.save();
        }
    }
    fn ai_send(&mut self, prompt: String) {
        // Chat gets outline + relevant sections of the current file
        // (big files are chunked, never sent whole); the panel shows
        // only what the user typed.
        let doc = &self.docs[self.active];
        let (text, lang, key) = (doc.text.clone(), doc.lang(),
            doc.path.as_ref().map(|p| p.display().to_string())
                .unwrap_or_else(|| "untitled".into()));
        let cursor_line = self.cursor_line.saturating_sub(1);
        let cap = ai_input_token_cap(&self.cfg, false);
        let context = if text.trim().is_empty() { String::new() } else {
            ai_file_context(&mut self.ai_index_cache, &key, &text, lang,
                &prompt, Some(cursor_line), cap)
        };
        let sent = if context.is_empty() { prompt.clone() }
            else { format!("{prompt}\n\nCurrent {lang} file context:\n{context}") };
        self.ai_send_inner(prompt, sent);
    }
    fn ai_send_inner(&mut self, display: String, prompt: String) {
        if !ai_ready(&self.cfg) {
            self.ai_messages.push(("assistant".into(), format!(
                "No {} key/model set. Add one in Settings -> AI (keys can also come from environment variables or ~/.config/la-discoteca.env).",
                ai_provider_label(&self.cfg))));
            return;
        }
        self.ai_messages.push(("display".into(), display));
        self.ai_messages.push(("context".into(), prompt));
        // "context" entries carry the file context for the latest ask;
        // they are sent as user turns, and ai_chat trims oldest first
        // to the provider cap, so old contexts fall away on their own.
        let mut history: Vec<(String, String)> = self.ai_messages.iter()
            .filter(|(r, _)| r == "user" || r == "assistant" || r == "context")
            .map(|(r, c)| (if r == "assistant" { r.clone() } else { "user".into() }, c.clone()))
            .rev().take(12).collect();
        history.reverse();
        let cfg = self.cfg.clone();
        let (tx, rx) = channel();
        self.ai_rx = Some(rx); self.ai_busy = true;
        std::thread::spawn(move || {
            let r = ai_chat(&cfg, false,
                "You are the AI inside Legend Code, a code editor. Be concise and practical. Use code blocks for code.",
                &history, 2048);
            let _ = tx.send(r);
        });
    }
    fn ai_complete_request(&mut self) {
        if self.suggest_rx.is_some() { return; }
        if !ai_ready(&self.cfg) {
            self.status_msg = format!("No {} key/model - Settings -> AI", ai_provider_label(&self.cfg));
            return;
        }
        let doc = &self.docs[self.active];
        let context = cursor_context(&doc.text, self.cursor_index,
            ai_input_token_cap(&self.cfg, true));
        let prefix = context.split("<CURSOR>").next().unwrap_or("");
        if prefix.trim().is_empty() { return; }
        let lang = doc.lang().to_string();
        let cfg = self.cfg.clone();
        let (tx, rx) = channel();
        self.suggest_rx = Some(rx);
        std::thread::spawn(move || {
            let prompt = format!(
                "Complete the {lang} code at <CURSOR>. Output ONLY the code that goes at the cursor, no explanation, no markdown fences. Keep it short (a few lines max).\n\n{context}");
            let r = ai_chat(&cfg, true,
                "You are a code autocomplete engine. Output only code.",
                &[("user".into(), prompt)], 256)
                .map(|t| t.trim_start_matches("```").trim_end_matches("```").trim_end().to_string());
            let _ = tx.send(r);
        });
    }
    fn accept_suggestion(&mut self) {
        if let Some(sug) = self.suggestion.take() {
            let doc = &mut self.docs[self.active];
            let mut chars: Vec<char> = doc.text.chars().collect();
            let idx = self.cursor_index.min(chars.len());
            for (i, c) in sug.chars().enumerate() { chars.insert(idx + i, c); }
            doc.text = chars.into_iter().collect();
            self.cursor_index = idx + sug.chars().count();
            self.status_msg = "AI completion inserted".into();
        }
    }
    fn run_terminal_cmd(&mut self, cmd: String) {
        let ws = self.workspace();
        self.term_output += &format!("$ {cmd}\n");
        let (tx, rx) = channel();
        self.term_rx = Some(rx);
        std::thread::spawn(move || {
            match Command::new("sh").args(["-c", &cmd]).current_dir(&ws)
                .stdout(Stdio::piped()).stderr(Stdio::piped()).spawn() {
                Ok(mut child) => {
                    let mut pipes: Vec<Box<dyn std::io::Read + Send>> = Vec::new();
                    if let Some(p) = child.stdout.take() { pipes.push(Box::new(p)); }
                    if let Some(p) = child.stderr.take() { pipes.push(Box::new(p)); }
                    let mut handles = Vec::new();
                    for pipe in pipes {
                        let tx = tx.clone();
                        handles.push(std::thread::spawn(move || {
                            for line in BufReader::new(pipe).lines() {
                                if let Ok(l) = line { let _ = tx.send(l + "\n"); }
                            }
                        }));
                    }
                    let status = child.wait();
                    for h in handles { let _ = h.join(); }
                    let code = status.map(|s| s.code().unwrap_or(-1)).unwrap_or(-1);
                    let _ = tx.send(format!("[exit {code}]\n"));
                }
                Err(e) => { let _ = tx.send(format!("failed: {e}\n")); }
            }
        });
    }
    fn run_plugin(&mut self, plugin: &Plugin) {
        let file = self.docs[self.active].path.clone()
            .unwrap_or_else(|| self.workspace().join("untitled"));
        let cmd = plugin_command(plugin, &file, &self.workspace());
        self.show_panel("output", Dock::Bottom);
        self.output += &format!("\n[plugin: {}] $ {cmd}\n", plugin.name);
        let (tx, rx) = channel();
        self.out_rx = Some(rx);
        let ws = self.workspace();
        let (f, d, w, pd) = (file.display().to_string(),
            file.parent().map(|x| x.display().to_string()).unwrap_or_default(),
            ws.display().to_string(), plugin.dir.display().to_string());
        std::thread::spawn(move || {
            match Command::new("sh").args(["-c", &cmd]).current_dir(&ws)
                .env("LEGEND_FILE", f).env("LEGEND_DIR", d)
                .env("LEGEND_WORKSPACE", w).env("LEGEND_PLUGIN_DIR", pd)
                .stdout(Stdio::piped()).stderr(Stdio::piped()).spawn() {
                Ok(mut child) => {
                    let mut pipes: Vec<Box<dyn std::io::Read + Send>> = Vec::new();
                    if let Some(p) = child.stdout.take() { pipes.push(Box::new(p)); }
                    if let Some(p) = child.stderr.take() { pipes.push(Box::new(p)); }
                    let mut handles = Vec::new();
                    for pipe in pipes {
                        let tx = tx.clone();
                        handles.push(std::thread::spawn(move || {
                            for line in BufReader::new(pipe).lines() {
                                if let Ok(l) = line { let _ = tx.send(l + "\n"); }
                            }
                        }));
                    }
                    let _ = child.wait();
                    for h in handles { let _ = h.join(); }
                }
                Err(e) => { let _ = tx.send(format!("plugin failed: {e}\n")); }
            }
        });
    }
    fn run_on_save_plugins(&mut self) {
        let to_run: Vec<Plugin> = self.plugins.iter()
            .filter(|p| p.on_save && *self.cfg.plugin_enabled.get(&p.id).unwrap_or(&true))
            .cloned().collect();
        for p in to_run { self.run_plugin(&p); }
    }
    fn do_action(&mut self, action: &str, ctx: &egui::Context) {
        match action {
            "new" => self.new_doc(),
            "open" => { self.dialog = Dialog::Open; }
            "save" => { self.save_active(); }
            "save_as" => {
                self.chooser_name = self.docs[self.active].path.as_ref()
                    .and_then(|p| p.file_name()).and_then(|n| n.to_str()).unwrap_or("untitled.py").into();
                self.dialog = Dialog::SaveAs;
            }
            "close_tab" => {
                if self.docs[self.active].dirty() { self.dialog = Dialog::ConfirmClose(self.active); }
                else { self.close_doc(self.active); }
            }
            "quit" => {
                if self.docs.iter().any(|d| d.dirty()) { self.dialog = Dialog::ConfirmQuit; }
                else { ctx.send_viewport_cmd(egui::ViewportCommand::Close); }
            }
            "find" => self.dialog = Dialog::Find,
            "replace" => self.dialog = Dialog::Replace,
            "goto_line" => self.dialog = Dialog::Goto,
            "run" | "run_alt" => self.run_active(),
            "stop_run" => { self.stop_child(); self.output += "[stopped]\n"; }
            "comment" => self.toggle_comment(),
            "duplicate_line" => self.duplicate_line(),
            "zoom_in" => { self.cfg.font_size = (self.cfg.font_size + 1.0).min(40.0); self.cfg.save(); }
            "zoom_out" => { self.cfg.font_size = (self.cfg.font_size - 1.0).max(7.0); self.cfg.save(); }
            "zoom_reset" => { self.cfg.font_size = 14.0; self.cfg.save(); }
            "settings" => self.dialog = Dialog::Settings,
            "next_tab" => { if !self.docs.is_empty() { self.active = (self.active + 1) % self.docs.len(); self.editor_focus_pending = true; } }
            "output_toggle" => self.toggle_panel("output"),
            "update" => self.update_from_github(),
            "toggle_explorer" => self.toggle_panel("explorer"),
            "toggle_ai" => self.toggle_panel("ai"),
            "toggle_terminal" => self.toggle_panel("terminal"),
            "toggle_workspace" => self.toggle_panel("workspace"),
            "toggle_plugins" => self.toggle_panel("plugins"),
            "ai_complete" => self.ai_complete_request(),
            "open_folder" => { self.chooser_dir = self.workspace(); self.dialog = Dialog::OpenFolder; }
            "save_all" => {
                let cur = self.active;
                for i in 0..self.docs.len() {
                    if self.docs[i].dirty() && self.docs[i].path.is_some() {
                        let path = self.docs[i].path.clone().unwrap();
                        self.write_doc(i, path);
                    }
                }
                self.active = cur;
                self.status_msg = "Saved all".into();
            }
            // cut/copy/paste/select_all: egui TextEdit handles natively with its own
            // bindings; if rebound away from defaults we still let egui do the work
            // when the default combo is pressed (handled by not consuming them here).
            _ => {}
        }
    }
    fn close_doc(&mut self, idx: usize) {
        if idx < self.docs.len() { self.docs.remove(idx); }
        if self.docs.is_empty() { self.new_doc(); }
        self.active = self.active.min(self.docs.len() - 1);
        self.editor_focus_pending = true;
    }
}

impl App {
    fn panel_header(&mut self, ui: &mut egui::Ui, id: &str, pal: &Palette) {
        ui.horizontal(|ui| {
            ui.label(RichText::new(panel_title(id).to_uppercase()).color(pal.accent).strong().size(14.0));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                for (dock, glyph) in [(Dock::Hidden, "x"), (Dock::Float, "[]"),
                                      (Dock::Bottom, "v"), (Dock::Top, "^"),
                                      (Dock::Right, ">"), (Dock::Left, "<")] {
                    let cur = self.cfg.dock_of(id) == dock;
                    let btn = ui.small_button(RichText::new(glyph)
                        .color(if cur { pal.accent } else { pal.panel_fg }));
                    if btn.on_hover_text(format!("Dock: {}", dock.label())).clicked() {
                        self.cfg.set_dock(id, dock);
                        self.cfg.save();
                    }
                }
            });
        });
        ui.separator();
    }
    fn panel_content(&mut self, ui: &mut egui::Ui, id: &str, pal: &Palette) {
        self.panel_header(ui, id, pal);
        match id {
            "explorer" => self.panel_explorer(ui, pal),
            "workspace" => self.panel_workspace(ui, pal),
            "ai" => self.panel_ai(ui, pal),
            "terminal" => self.panel_terminal(ui, pal),
            "output" => self.panel_output(ui, pal),
            "plugins" => self.panel_plugins(ui, pal),
            _ => {}
        }
    }
    fn show_panels(&mut self, ctx: &egui::Context, pal: &Palette) {
        // Docked top/bottom first, then left/right, then floating windows.
        for want in [Dock::Top, Dock::Bottom, Dock::Left, Dock::Right] {
            for (id, _, _, _) in PANELS {
                if self.cfg.dock_of(id) != want { continue; }
                let size = self.cfg.panel_size(id);
                let resp = match want {
                    Dock::Top => egui::TopBottomPanel::top(format!("panel-{id}"))
                        .resizable(true).default_height(size).height_range(60.0..=800.0)
                        .frame(gap_frame(pal, is_glass(&self.cfg.ui_style))).show(ctx, |ui| {
                        card_frame(pal, pal.panel_bg, is_glass(&self.cfg.ui_style)).show(ui, |ui| self.panel_content(ui, id, pal));
                    }).response,
                    Dock::Bottom => egui::TopBottomPanel::bottom(format!("panel-{id}"))
                        .resizable(true).default_height(size).height_range(60.0..=800.0)
                        .frame(gap_frame(pal, is_glass(&self.cfg.ui_style))).show(ctx, |ui| {
                        card_frame(pal, pal.panel_bg, is_glass(&self.cfg.ui_style)).show(ui, |ui| self.panel_content(ui, id, pal));
                    }).response,
                    Dock::Left => egui::SidePanel::left(format!("panel-{id}"))
                        .resizable(true).default_width(size).width_range(120.0..=900.0)
                        .frame(gap_frame(pal, is_glass(&self.cfg.ui_style))).show(ctx, |ui| {
                        card_frame(pal, pal.panel_bg, is_glass(&self.cfg.ui_style)).show(ui, |ui| self.panel_content(ui, id, pal));
                    }).response,
                    _ => egui::SidePanel::right(format!("panel-{id}"))
                        .resizable(true).default_width(size).width_range(120.0..=900.0)
                        .frame(gap_frame(pal, is_glass(&self.cfg.ui_style))).show(ctx, |ui| {
                        card_frame(pal, pal.panel_bg, is_glass(&self.cfg.ui_style)).show(ui, |ui| self.panel_content(ui, id, pal));
                    }).response,
                };
                let actual = if matches!(want, Dock::Left | Dock::Right) {
                    resp.rect.width()
                } else { resp.rect.height() };
                if (actual - size).abs() > 4.0 {
                    self.cfg.set_panel_size(id, actual);
                    self.layout_dirty = true;
                }
            }
        }
        for (id, title, _, _) in PANELS {
            if self.cfg.dock_of(id) != Dock::Float { continue; }
            let mut win = egui::Window::new(title).id(egui::Id::new(format!("float-{id}")))
                .resizable(true).collapsible(true).default_size([340.0, 420.0]);
            if let Some(rect) = self.cfg.float_rect(id) {
                win = win.default_pos(rect.min).default_size(rect.size());
            }
            if let Some(inner) = win.show(ctx, |ui| self.panel_content(ui, id, pal)) {
                let rect = inner.response.rect;
                let old = self.cfg.float_rect(id);
                if old.map(|r| (r.min - rect.min).length() > 4.0
                    || (r.width() - rect.width()).abs() > 4.0
                    || (r.height() - rect.height()).abs() > 4.0).unwrap_or(true) {
                    self.cfg.set_float_rect(id, rect);
                    self.layout_dirty = true;
                }
            }
        }
        if self.layout_dirty && !ctx.input(|i| i.pointer.any_down()) {
            self.cfg.save();
            self.layout_dirty = false;
        }
    }
    fn explorer_tree(&mut self, ui: &mut egui::Ui, dir: &Path, depth: usize, pal: &Palette) {
        if depth > 8 { return; }
        let mut entries: Vec<(bool, String, PathBuf)> = Vec::new();
        if let Ok(rd) = std::fs::read_dir(dir) {
            for e in rd.flatten() {
                let name = e.file_name().to_string_lossy().to_string();
                if matches!(name.as_str(), ".git" | "target" | "node_modules" | "__pycache__") { continue; }
                let is_dir = e.file_type().map(|t| t.is_dir()).unwrap_or(false);
                entries.push((is_dir, name, e.path()));
            }
        }
        entries.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.to_lowercase().cmp(&b.1.to_lowercase())));
        for (is_dir, name, path) in entries.into_iter().take(400) {
            if is_dir {
                let open = self.expanded.contains(&path);
                let label = format!("{} {name}/", if open { "v" } else { ">" });
                if ui.selectable_label(false, RichText::new(label).color(pal.panel_fg)).clicked() {
                    if open { self.expanded.remove(&path); } else { self.expanded.insert(path.clone()); }
                }
                if self.expanded.contains(&path) {
                    ui.indent(path.display().to_string(), |ui| {
                        self.explorer_tree(ui, &path, depth + 1, pal);
                    });
                }
            } else {
                let is_active = self.docs[self.active].path.as_deref() == Some(path.as_path());
                if ui.selectable_label(is_active,
                    RichText::new(format!("    {name}"))
                        .color(if is_active { pal.accent } else { pal.panel_fg })).clicked() {
                    self.open_path(path);
                }
            }
        }
    }
    fn panel_explorer(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        let ws = self.workspace();
        ui.label(RichText::new(ws.display().to_string()).color(pal.gutter_fg).size(11.0));
        ui.horizontal(|ui| {
            if ui.small_button("Open folder...").clicked() {
                self.chooser_dir = ws.clone();
                self.dialog = Dialog::OpenFolder;
            }
            if ui.small_button("Collapse all").clicked() { self.expanded.clear(); }
        });
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.explorer_new_name)
                .hint_text("new file name").desired_width(130.0));
            if ui.small_button("+ File").clicked() && !self.explorer_new_name.trim().is_empty() {
                let path = ws.join(self.explorer_new_name.trim());
                if !path.exists() {
                    if let Some(parent) = path.parent() { let _ = std::fs::create_dir_all(parent); }
                    let _ = std::fs::write(&path, "");
                }
                self.explorer_new_name.clear();
                self.open_path(path);
            }
        });
        ui.separator();
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            self.explorer_tree(ui, &ws, 0, pal);
        });
    }
    fn panel_workspace(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        ui.label(RichText::new("Folder").strong().color(pal.panel_fg));
        ui.label(RichText::new(self.cfg.workspace_root.clone()).color(pal.gutter_fg).size(11.0));
        if ui.button("Open folder...").clicked() {
            self.chooser_dir = self.workspace();
            self.dialog = Dialog::OpenFolder;
        }
        ui.separator();
        ui.label(RichText::new("Open editors").strong().color(pal.panel_fg));
        let titles: Vec<String> = self.docs.iter().map(|d| d.title()).collect();
        let mut clicked = None;
        for (i, t) in titles.iter().enumerate() {
            if ui.selectable_label(i == self.active, t).clicked() { clicked = Some(i); }
        }
        if let Some(i) = clicked { self.active = i; self.editor_focus_pending = true; }
        ui.separator();
        ui.label(RichText::new("Recent files").strong().color(pal.panel_fg));
        let recent = self.cfg.recent.clone();
        for r in recent {
            let name = Path::new(&r).file_name().and_then(|n| n.to_str()).unwrap_or(&r).to_string();
            if ui.selectable_label(false, name).on_hover_text(&r).clicked() {
                self.open_path(PathBuf::from(&r));
            }
        }
        ui.separator();
        if ui.button("Git status").clicked() {
            let ws = self.workspace();
            self.git_status = Command::new("git")
                .args(["-C", &ws.display().to_string(), "status", "--short", "--branch"])
                .output()
                .map(|o| {
                    let s = String::from_utf8_lossy(&o.stdout).to_string();
                    if s.trim().is_empty() { "(clean / not a git repo)".into() } else { s }
                })
                .unwrap_or_else(|e| format!("git failed: {e}"));
        }
        if !self.git_status.is_empty() {
            ui.label(RichText::new(&self.git_status)
                .font(FontId::monospace(11.0)).color(pal.panel_fg));
        }
    }
    fn panel_ai(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        let ready = ai_ready(&self.cfg);
        let label = ai_provider_label(&self.cfg);
        ui.horizontal(|ui| {
            ui.label(RichText::new(if ready {
                    format!("* {label} ready")
                } else { format!("o No {label} key/model") })
                .color(if ready { pal.string } else { pal.number }).size(12.0));
            if ui.small_button("Settings").clicked() {
                self.settings_tab = 2;
                self.dialog = Dialog::Settings;
            }
        });
        let mut ac = self.cfg.ai_autocomplete;
        if ui.checkbox(&mut ac, "Autocomplete as I type").changed() {
            self.cfg.ai_autocomplete = ac;
            self.cfg.save();
        }
        ui.horizontal(|ui| {
            if ui.small_button("Complete (Ctrl+Space)").clicked() { self.ai_complete_request(); }
            if ui.small_button("Explain file").clicked() {
                self.ai_send("Explain this file briefly.".into());
            }
            if ui.small_button("Fix / improve").clicked() {
                self.ai_send("Find bugs and improvements in this code. Show corrected code for the sections you were given.".into());
            }
        });
        if let Some(sug) = self.suggestion.clone() {
            ui.separator();
            ui.label(RichText::new("Suggestion (Tab inserts)").color(pal.accent).size(12.0));
            ui.label(RichText::new(&sug).font(FontId::monospace(12.0)).color(pal.string));
            ui.horizontal(|ui| {
                if ui.button("Insert").clicked() { self.accept_suggestion(); }
                if ui.button("Dismiss").clicked() { self.suggestion = None; }
            });
        }
        ui.separator();
        egui::ScrollArea::vertical().auto_shrink([false, false])
            .max_height((ui.available_height() - 110.0).max(80.0))
            .stick_to_bottom(true).show(ui, |ui| {
                if self.ai_messages.is_empty() {
                    ui.label(RichText::new("Ask the AI about your code. Autocomplete uses the fast model; chat uses the big one. Provider and models in Settings -> AI.")
                        .color(pal.gutter_fg).size(12.0));
                }
                for (role, text) in self.ai_messages.iter().filter(|(r, _)| r != "context") {
                    let (who, colour) = if role == "user" { ("You", pal.accent) } else { ("AI", pal.string) };
                    ui.label(RichText::new(who).color(colour).strong().size(12.0));
                    ui.label(RichText::new(text).color(pal.panel_fg).size(12.5));
                    ui.add_space(6.0);
                }
                if self.ai_busy {
                    ui.label(RichText::new("thinking...").color(pal.gutter_fg).italics());
                }
            });
        ui.separator();
        let edit = ui.add(egui::TextEdit::multiline(&mut self.ai_input)
            .hint_text("Ask AI... (Ctrl+Enter sends)").desired_rows(2)
            .desired_width(f32::INFINITY));
        let send_key = edit.has_focus()
            && ui.input(|i| i.modifiers.ctrl && i.key_pressed(Key::Enter));
        if (ui.button("Send").clicked() || send_key) && !self.ai_input.trim().is_empty() {
            let prompt = std::mem::take(&mut self.ai_input);
            self.ai_send(prompt);
        }
    }
    fn panel_terminal(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        ui.horizontal(|ui| {
            ui.label(RichText::new(self.cfg.workspace_root.clone()).color(pal.gutter_fg).size(11.0));
            if ui.small_button("Clear").clicked() { self.term_output.clear(); }
        });
        egui::ScrollArea::vertical().auto_shrink([false, false])
            .max_height((ui.available_height() - 60.0).max(60.0))
            .stick_to_bottom(true).show(ui, |ui| {
                ui.add(egui::Label::new(RichText::new(&self.term_output)
                    .font(FontId::monospace(12.0)).color(pal.panel_fg)).selectable(true));
            });
        ui.horizontal(|ui| {
            ui.label(RichText::new("$").color(pal.accent).strong());
            let edit = ui.add(egui::TextEdit::singleline(&mut self.term_input)
                .hint_text("shell command, Enter runs (Up/Down history)")
                .desired_width((ui.available_width() - 60.0).max(80.0)));
            if edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))
                && !self.term_input.trim().is_empty() {
                let cmd = std::mem::take(&mut self.term_input);
                self.term_history.push(cmd.clone());
                self.term_hist_idx = None;
                self.run_terminal_cmd(cmd);
                edit.request_focus();
            }
            if edit.has_focus() {
                if ui.input(|i| i.key_pressed(Key::ArrowUp)) && !self.term_history.is_empty() {
                    let idx = self.term_hist_idx
                        .map(|i| i.saturating_sub(1))
                        .unwrap_or(self.term_history.len() - 1);
                    self.term_hist_idx = Some(idx);
                    self.term_input = self.term_history[idx].clone();
                }
                if ui.input(|i| i.key_pressed(Key::ArrowDown)) {
                    if let Some(idx) = self.term_hist_idx {
                        if idx + 1 < self.term_history.len() {
                            self.term_hist_idx = Some(idx + 1);
                            self.term_input = self.term_history[idx + 1].clone();
                        } else {
                            self.term_hist_idx = None;
                            self.term_input.clear();
                        }
                    }
                }
            }
            if ui.button("Run").clicked() && !self.term_input.trim().is_empty() {
                let cmd = std::mem::take(&mut self.term_input);
                self.term_history.push(cmd.clone());
                self.run_terminal_cmd(cmd);
            }
        });
    }
    fn panel_output(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("F5 / Ctrl+R run | Shift+F5 stop").color(pal.gutter_fg).size(11.0));
            if ui.small_button("Clear").clicked() { self.output.clear(); }
        });
        egui::ScrollArea::vertical().auto_shrink([false, false]).stick_to_bottom(true)
            .show(ui, |ui| {
                ui.add(egui::Label::new(RichText::new(&self.output)
                    .font(FontId::monospace(self.cfg.font_size - 1.0)).color(pal.panel_fg))
                    .selectable(true));
            });
    }
    fn panel_plugins(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        ui.label(RichText::new(plugins_dir().display().to_string()).color(pal.gutter_fg).size(11.0));
        ui.horizontal(|ui| {
            if ui.small_button("Reload plugins").clicked() {
                self.plugins = load_plugins();
                self.status_msg = format!("{} plugin(s) loaded", self.plugins.len());
            }
        });
        ui.label(RichText::new("Add a plugin: make a folder there with plugin.txt (name, description, command, on_save) plus your script. Placeholders: {file} {dir} {name} {workspace} {plugin_dir}.")
            .color(pal.gutter_fg).size(11.0));
        ui.separator();
        let plugins = self.plugins.clone();
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            for plugin in &plugins {
                let mut enabled = *self.cfg.plugin_enabled.get(&plugin.id).unwrap_or(&true);
                ui.horizontal(|ui| {
                    if ui.checkbox(&mut enabled, "").changed() {
                        self.cfg.plugin_enabled.insert(plugin.id.clone(), enabled);
                        self.cfg.save();
                    }
                    ui.label(RichText::new(&plugin.name).color(pal.panel_fg).strong());
                    if !plugin.version.is_empty() {
                        ui.label(RichText::new(format!("v{}", plugin.version)).color(pal.gutter_fg).size(11.0));
                    }
                    if plugin.on_save {
                        ui.label(RichText::new("on save").color(pal.accent).size(11.0));
                    }
                    if ui.add_enabled(enabled, egui::Button::new("Run")).clicked() {
                        self.run_plugin(plugin);
                    }
                });
                if !plugin.description.is_empty() {
                    ui.label(RichText::new(&plugin.description).color(pal.gutter_fg).size(11.5));
                }
                ui.add_space(6.0);
            }
            if plugins.is_empty() {
                ui.label("No plugins found.");
            }
        });
    }
}


impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // drain run/update output
        if let Some(rx) = &self.out_rx {
            let mut got = false;
            while let Ok(s) = rx.try_recv() { self.output += &s; got = true; }
            if got { ctx.request_repaint(); }
        }
        if let Some(child) = &mut self.child {
            if let Ok(Some(status)) = child.try_wait() {
                self.output += &format!("\n[finished, exit code {}]\n", status.code().unwrap_or(-1));
                self.child = None;
            }
        }
        if let Some(rx) = &self.term_rx {
            while let Ok(line) = rx.try_recv() { self.term_output += &line; ctx.request_repaint(); }
        }
        if let Some(rx) = &self.ai_rx {
            if let Ok(result) = rx.try_recv() {
                self.ai_busy = false;
                match result {
                    Ok(text) => self.ai_messages.push(("assistant".into(), text)),
                    Err(e) => self.ai_messages.push(("assistant".into(), e)),
                }
                self.ai_rx = None;
                ctx.request_repaint();
            }
        }
        if let Some(rx) = &self.suggest_rx {
            if let Ok(result) = rx.try_recv() {
                self.suggest_rx = None;
                if let Ok(text) = result {
                    if !text.trim().is_empty() { self.suggestion = Some(text); }
                }
                ctx.request_repaint();
            }
        }
        // Tab accepts a pending AI suggestion instead of indenting
        if self.suggestion.is_some()
            && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Tab)) {
            self.accept_suggestion();
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) && self.suggestion.is_some()
            && matches!(self.dialog, Dialog::None) {
            self.suggestion = None;
        }
        // autocomplete as-you-type (debounced)
        {
            let text = &self.docs[self.active].text;
            let mut hash: u64 = 1469598103934665603;
            for b in text.bytes() { hash = (hash ^ b as u64).wrapping_mul(1099511628211); }
            let now = ctx.input(|i| i.time);
            if hash != self.last_text_hash {
                self.last_text_hash = hash;
                self.last_change_time = now;
                self.suggestion = None;
            } else if self.cfg.ai_autocomplete && self.suggest_rx.is_none()
                && self.suggestion.is_none() && hash != self.suggest_for_hash
                && now - self.last_change_time > 0.9 && text.len() > 3 {
                self.suggest_for_hash = hash;
                self.ai_complete_request();
            }
            if self.cfg.ai_autocomplete && self.suggest_rx.is_none() {
                ctx.request_repaint_after(std::time::Duration::from_millis(300));
            }
        }
        let pal = self.cfg.palette();
        let glass = is_glass(&self.cfg.ui_style);
        apply_ui_style(ctx, &pal, glass);
        paint_backdrop(ctx, &pal, glass);

        // keybindings (skip while capturing a new binding in Settings)
        if self.capturing.is_none() {
            let mut fired: Option<String> = None;
            for (action, _, _) in ACTIONS {
                if matches!(action, "cut"|"copy"|"paste"|"select_all") { continue; }
                if let Some(seq) = self.cfg.keys.get(action) {
                    if let Some((mods, key)) = parse_key(seq) {
                        if ctx.input_mut(|i| i.consume_key(mods, key)) {
                            fired = Some(action.to_string()); break;
                        }
                    }
                }
            }
            if let Some(a) = fired { self.do_action(&a, ctx); }
        }

        // menu bar
        egui::TopBottomPanel::top("menu").frame(gap_frame(&pal, is_glass(&self.cfg.ui_style))).show(ctx, |ui| {
            card_frame(&pal, pal.panel_bg, is_glass(&self.cfg.ui_style)).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("LEGEND CODE").color(pal.accent).strong().size(15.0));
                ui.separator();
                ui.menu_button("File", |ui| {
                    if ui.button("New tab").clicked() { self.new_doc(); ui.close_menu(); }
                    if ui.button("Open...").clicked() { self.dialog = Dialog::Open; ui.close_menu(); }
                    if ui.button("Open folder...").clicked() { self.do_action("open_folder", ctx); ui.close_menu(); }
                    let recent = self.cfg.recent.clone();
                    if !recent.is_empty() {
                        ui.menu_button("Open recent", |ui| {
                            for r in recent {
                                if ui.button(&r).clicked() { self.open_path(PathBuf::from(&r)); ui.close_menu(); }
                            }
                        });
                    }
                    ui.separator();
                    if ui.button("Save").clicked() { self.save_active(); ui.close_menu(); }
                    if ui.button("Save as...").clicked() { self.do_action("save_as", ctx); ui.close_menu(); }
                    if ui.button("Save all").clicked() { self.do_action("save_all", ctx); ui.close_menu(); }
                    if ui.button("Close tab").clicked() { self.do_action("close_tab", ctx); ui.close_menu(); }
                    ui.separator();
                    if ui.button("Settings...").clicked() { self.dialog = Dialog::Settings; ui.close_menu(); }
                    if ui.button("Update from GitHub").clicked() { self.update_from_github(); ui.close_menu(); }
                    if ui.button("Quit").clicked() { self.do_action("quit", ctx); ui.close_menu(); }
                });
                ui.menu_button("Edit", |ui| {
                    if ui.button("Find...").clicked() { self.dialog = Dialog::Find; ui.close_menu(); }
                    if ui.button("Replace...").clicked() { self.dialog = Dialog::Replace; ui.close_menu(); }
                    if ui.button("Go to line...").clicked() { self.dialog = Dialog::Goto; ui.close_menu(); }
                    if ui.button("Toggle comment").clicked() { self.toggle_comment(); ui.close_menu(); }
                    if ui.button("Duplicate line").clicked() { self.duplicate_line(); ui.close_menu(); }
                });
                ui.menu_button("Run", |ui| {
                    if ui.button("Run").clicked() { self.run_active(); ui.close_menu(); }
                    if ui.button("Stop").clicked() { self.stop_child(); ui.close_menu(); }
                    if ui.button("Toggle output pane").clicked() { self.do_action("output_toggle", ctx); ui.close_menu(); }
                });
                ui.menu_button("AI", |ui| {
                    if ui.button("Autocomplete now").clicked() { self.ai_complete_request(); ui.close_menu(); }
                    if ui.button("Toggle AI panel").clicked() { self.toggle_panel("ai"); ui.close_menu(); }
                    let mut ac = self.cfg.ai_autocomplete;
                    if ui.checkbox(&mut ac, "Autocomplete as I type").changed() {
                        self.cfg.ai_autocomplete = ac; self.cfg.save();
                    }
                });
                ui.menu_button("Plugins", |ui| {
                    let plugins = self.plugins.clone();
                    for plugin in &plugins {
                        let enabled = *self.cfg.plugin_enabled.get(&plugin.id).unwrap_or(&true);
                        if ui.add_enabled(enabled, egui::Button::new(format!("Run: {}", plugin.name))).clicked() {
                            self.run_plugin(plugin);
                            ui.close_menu();
                        }
                    }
                    ui.separator();
                    if ui.button("Manage plugins...").clicked() {
                        self.show_panel("plugins", Dock::Right);
                        ui.close_menu();
                    }
                    if ui.button("Reload plugins").clicked() {
                        self.plugins = load_plugins();
                        ui.close_menu();
                    }
                });
                ui.menu_button("View", |ui| {
                    for (id, title, _, _) in PANELS {
                        let shown = self.cfg.dock_of(id) != Dock::Hidden;
                        if ui.button(format!("{} {title}", if shown { "[x]" } else { "[ ]" })).clicked() {
                            self.toggle_panel(id);
                            ui.close_menu();
                        }
                    }
                    if ui.button("Layout settings...").clicked() {
                        self.settings_tab = 1;
                        self.dialog = Dialog::Settings;
                        ui.close_menu();
                    }
                    if ui.button("Reset layout").clicked() {
                        self.cfg.reset_layout();
                        self.cfg.save();
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button("Zoom in").clicked() { self.do_action("zoom_in", ctx); ui.close_menu(); }
                    if ui.button("Zoom out").clicked() { self.do_action("zoom_out", ctx); ui.close_menu(); }
                    ui.separator();
                    for name in THEME_NAMES {
                        if ui.button(format!("Theme: {name}")).clicked() {
                            self.cfg.theme = name.into(); self.cfg.custom.clear(); self.cfg.save(); ui.close_menu();
                        }
                    }
                });
                ui.separator();
                // tabs
                let titles: Vec<String> = self.docs.iter().map(|d| d.title()).collect();
                let mut clicked = None; let mut close = None;
                for (i, title) in titles.iter().enumerate() {
                    let label = RichText::new(title).size(14.5).color(if i == self.active { pal.accent } else { pal.panel_fg });
                    let label = if i == self.active { label.strong() } else { label };
                    if ui.selectable_label(i == self.active, label).clicked() { clicked = Some(i); }
                    if ui.small_button("x").clicked() { close = Some(i); }
                }
                if ui.small_button("+").clicked() { self.new_doc(); }
                if let Some(i) = clicked { self.active = i; self.editor_focus_pending = true; }
                if let Some(i) = close {
                    if self.docs[i].dirty() { self.dialog = Dialog::ConfirmClose(i); }
                    else { self.close_doc(i); }
                }
            });
            });
        });

        // status bar
        egui::TopBottomPanel::bottom("status").frame(gap_frame(&pal, is_glass(&self.cfg.ui_style))).show(ctx, |ui| {
            card_frame(&pal, pal.panel_bg, is_glass(&self.cfg.ui_style)).show(ui, |ui| {
            let doc = &self.docs[self.active];
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("Ln {}, Col {}   {}   {}   font {:.0}   {}   v{}",
                    self.cursor_line, self.cursor_col, doc.lang(),
                    doc.path.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| "Untitled".into()),
                    self.cfg.font_size, self.cfg.theme, VERSION)).color(pal.panel_fg).size(12.0));
                if !self.status_msg.is_empty() {
                    ui.separator();
                    ui.label(RichText::new(&self.status_msg).color(pal.accent).size(12.0));
                }
            });
            });
        });

        self.show_panels(ctx, &pal);

        // editor
        egui::CentralPanel::default().frame(gap_frame(&pal, is_glass(&self.cfg.ui_style))).show(ctx, |ui| {
            card_frame(&pal, pal.bg, is_glass(&self.cfg.ui_style)).show(ui, |ui| {
            let size = self.cfg.font_size;
            let lang = self.docs[self.active].lang();
            let wrap = self.cfg.word_wrap;
            let avail = ui.available_width();
            egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    // Reserve gutter space; the numbers themselves are painted
                    // after the TextEdit runs, from its galley rows, so they
                    // can never stop partway or drift from the text.
                    let lines = self.docs[self.active].text.matches('\n').count() + 1;
                    let gutter_w = if self.cfg.line_numbers {
                        let digits = lines.to_string().len().max(2) as f32;
                        digits * size * 0.62 + 14.0
                    } else { 0.0 };
                    let gutter_rect = if self.cfg.line_numbers {
                        let (rect, _) = ui.allocate_exact_size(
                            egui::vec2(gutter_w, lines as f32 * size * 1.35),
                            egui::Sense::hover());
                        Some(rect)
                    } else { None };
                    let pal2 = pal.clone();
                    let mut layouter = |ui: &egui::Ui, text: &str, wrap_width: f32| {
                        let w = if wrap { wrap_width } else { f32::INFINITY };
                        ui.fonts(|f| f.layout_job(highlight_job(text, lang, &pal2, size, w)))
                    };
                    let doc = &mut self.docs[self.active];
                    let edit = egui::TextEdit::multiline(&mut doc.text)
                        .frame(false)
                        .font(FontId::monospace(size))
                        .text_color(pal.fg)
                        .desired_width(if wrap { (avail - gutter_w - 16.0).max(80.0) } else { f32::INFINITY })
                        .desired_rows(40)
                        .lock_focus(true)
                        .layouter(&mut layouter);
                    let out = edit.show(ui);
                    if let Some(grect) = gutter_rect {
                        let painter = ui.painter();
                        let ends: Vec<bool> = out.galley.rows.iter()
                            .map(|r| r.ends_with_newline).collect();
                        for (row_idx, line_no) in line_number_rows(&ends) {
                            let y = out.galley_pos.y + out.galley.rows[row_idx].rect.top();
                            painter.text(
                                egui::pos2(grect.right() - 6.0, y),
                                egui::Align2::RIGHT_TOP,
                                line_no.to_string(),
                                FontId::monospace(size),
                                pal.gutter_fg);
                        }
                        painter.line_segment(
                            [egui::pos2(grect.right() + 3.0, out.galley_pos.y),
                             egui::pos2(grect.right() + 3.0,
                                 out.galley_pos.y + out.galley.rect.height())],
                            egui::Stroke::new(1.0_f32, pal.gutter_fg));
                    }
                    let resp = out.response;
                    if let Some(state) = egui::TextEdit::load_state(ctx, resp.id) {
                        if let Some(range) = state.cursor.char_range() {
                            let upto: String = doc.text.chars().take(range.primary.index).collect();
                            self.cursor_line = upto.matches('\n').count() + 1;
                            self.cursor_col = upto.rsplit('\n').next().map(|s| s.chars().count()).unwrap_or(0) + 1;
                            self.cursor_index = range.primary.index;
                        }
                    }
                    // Only grab focus on launch / tab change / open / close.
                    // Requesting it every frame steals focus back from the
                    // terminal, AI box, dialogs and every other text field.
                    if self.editor_focus_pending {
                        resp.request_focus();
                        self.editor_focus_pending = false;
                    }
                });
            });
            });
        });

        self.show_dialogs(ctx, &pal);
    }
}

impl App {
    fn show_dialogs(&mut self, ctx: &egui::Context, pal: &Palette) {
        match self.dialog {
            Dialog::None => {}
            Dialog::Open | Dialog::SaveAs | Dialog::OpenFolder => {
                let save = matches!(self.dialog, Dialog::SaveAs);
                let folder = matches!(self.dialog, Dialog::OpenFolder);
                let mut open = true; let mut chosen: Option<PathBuf> = None; let mut cancel = false;
                egui::Window::new(if save { "Save as" } else if folder { "Open folder (workspace)" } else { "Open file" })
                    .open(&mut open).resizable(true).default_size([560.0, 420.0])
                    .show(ctx, |ui| {
                        ui.horizontal(|ui| {
                            if ui.button("^ Up").clicked() {
                                if let Some(p) = self.chooser_dir.parent() { self.chooser_dir = p.to_path_buf(); }
                            }
                            if ui.button("Home").clicked() {
                                self.chooser_dir = PathBuf::from(std::env::var("HOME").unwrap_or_default());
                            }
                            ui.label(self.chooser_dir.display().to_string());
                        });
                        ui.separator();
                        let mut entries: Vec<(bool, String, PathBuf)> = Vec::new();
                        if let Ok(rd) = std::fs::read_dir(&self.chooser_dir) {
                            for e in rd.flatten() {
                                let is_dir = e.file_type().map(|t| t.is_dir()).unwrap_or(false);
                                entries.push((is_dir, e.file_name().to_string_lossy().to_string(), e.path()));
                            }
                        }
                        entries.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.to_lowercase().cmp(&b.1.to_lowercase())));
                        egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                            for (is_dir, name, path) in entries {
                                if folder && !is_dir { continue; }
                                if name.starts_with('.') && !is_dir { continue; }
                                let label = if is_dir { format!("[dir] {name}") } else { format!("   {name}") };
                                if ui.selectable_label(false, label).clicked() {
                                    if is_dir { self.chooser_dir = path; }
                                    else if save { self.chooser_name = name; }
                                    else { chosen = Some(path); }
                                }
                            }
                        });
                        if save {
                            ui.horizontal(|ui| {
                                ui.label("File name:");
                                ui.text_edit_singleline(&mut self.chooser_name);
                                if ui.button("Save").clicked() && !self.chooser_name.trim().is_empty() {
                                    chosen = Some(self.chooser_dir.join(self.chooser_name.trim()));
                                }
                            });
                        }
                        if folder && ui.button("Use this folder as workspace").clicked() {
                            chosen = Some(self.chooser_dir.clone());
                        }
                        if ui.button("Cancel").clicked() { cancel = true; }
                    });
                if !open || cancel { self.dialog = Dialog::None; }
                if let Some(path) = chosen {
                    self.dialog = Dialog::None;
                    if folder {
                        self.cfg.workspace_root = path.display().to_string();
                        self.cfg.save();
                        self.expanded.clear();
                        self.status_msg = format!("Workspace: {}", path.display());
                    }
                    else if save { let idx = self.active; self.write_doc(idx, path); }
                    else { self.open_path(path); }
                }
            }
            Dialog::Find | Dialog::Replace => {
                let replace = matches!(self.dialog, Dialog::Replace);
                let mut open = true;
                egui::Window::new(if replace { "Replace" } else { "Find" }).open(&mut open)
                    .show(ctx, |ui| {
                        ui.horizontal(|ui| { ui.label("Find:"); ui.text_edit_singleline(&mut self.find_text); });
                        if replace {
                            ui.horizontal(|ui| { ui.label("Replace:"); ui.text_edit_singleline(&mut self.replace_text); });
                        }
                        ui.horizontal(|ui| {
                            if ui.button("Count matches").clicked() {
                                let n = if self.find_text.is_empty() { 0 }
                                    else { self.docs[self.active].text.matches(&self.find_text).count() };
                                self.find_msg = format!("{n} match(es)");
                            }
                            if replace && ui.button("Replace all").clicked() && !self.find_text.is_empty() {
                                let doc = &mut self.docs[self.active];
                                let n = doc.text.matches(&self.find_text).count();
                                doc.text = doc.text.replace(&self.find_text, &self.replace_text);
                                self.find_msg = format!("Replaced {n}");
                            }
                        });
                        ui.label(RichText::new(&self.find_msg).color(pal.accent));
                    });
                if !open { self.dialog = Dialog::None; }
            }
            Dialog::Goto => {
                let mut open = true; let mut go = false;
                egui::Window::new("Go to line").open(&mut open).show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Line:");
                        let r = ui.text_edit_singleline(&mut self.goto_text);
                        if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) { go = true; }
                        if ui.button("Go").clicked() { go = true; }
                    });
                });
                if go {
                    if let Ok(n) = self.goto_text.trim().parse::<usize>() {
                        self.cursor_line = n.max(1);
                        self.status_msg = format!("Line {n} (scroll to it - cursor tracking is approximate)");
                    }
                    self.dialog = Dialog::None;
                }
                if !open { self.dialog = Dialog::None; }
            }
            Dialog::ConfirmClose(idx) => {
                let mut open = true;
                egui::Window::new("Unsaved changes").open(&mut open).show(ctx, |ui| {
                    ui.label(format!("Save changes to {}?", self.docs.get(idx).map(|d| d.title()).unwrap_or_default()));
                    ui.horizontal(|ui| {
                        if ui.button("Save").clicked() {
                            self.active = idx;
                            if self.save_active() { self.close_doc(idx); }
                            self.dialog = Dialog::None;
                        }
                        if ui.button("Don't save").clicked() { self.close_doc(idx); self.dialog = Dialog::None; }
                        if ui.button("Cancel").clicked() { self.dialog = Dialog::None; }
                    });
                });
                if !open { self.dialog = Dialog::None; }
            }
            Dialog::ConfirmQuit => {
                let mut open = true;
                egui::Window::new("Unsaved changes").open(&mut open).show(ctx, |ui| {
                    ui.label("Some tabs have unsaved changes. Quit anyway?");
                    ui.horizontal(|ui| {
                        if ui.button("Quit anyway").clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        if ui.button("Cancel").clicked() { self.dialog = Dialog::None; }
                    });
                });
                if !open { self.dialog = Dialog::None; }
            }
            Dialog::Settings => self.settings_window(ctx, pal),
        }
    }

    fn settings_window(&mut self, ctx: &egui::Context, pal: &Palette) {
        let mut open = true;
        let mut changed = false;
        egui::Window::new("Legend Code - Settings").open(&mut open)
            .resizable(true).default_size([640.0, 560.0]).show(ctx, |ui| {
            ui.horizontal(|ui| {
                for (i, name) in ["Editor", "Layout", "AI", "Colours", "Keybindings", "Run commands"].iter().enumerate() {
                    if ui.selectable_label(self.settings_tab == i, *name).clicked() { self.settings_tab = i; }
                }
            });
            ui.separator();
            egui::ScrollArea::vertical().show(ui, |ui| {
                match self.settings_tab {
                    0 => {
                        egui::Grid::new("editor_grid").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
                            ui.label("Theme");
                            egui::ComboBox::from_id_salt("theme").selected_text(&self.cfg.theme).show_ui(ui, |ui| {
                                for name in THEME_NAMES {
                                    if ui.selectable_value(&mut self.cfg.theme, name.to_string(), name).changed() {
                                        self.cfg.custom.clear(); changed = true;
                                    }
                                }
                            });
                            ui.end_row();
                            ui.label("Style");
                            egui::ComboBox::from_id_salt("ui_style")
                                .selected_text(ui_style_label(&self.cfg.ui_style)).show_ui(ui, |ui| {
                                for (value, label) in UI_STYLES {
                                    if ui.selectable_value(&mut self.cfg.ui_style, value.to_string(), label).changed() {
                                        changed = true;
                                    }
                                }
                            });
                            ui.end_row();
                            ui.label("Font size");
                            if ui.add(egui::Slider::new(&mut self.cfg.font_size, 7.0..=40.0).step_by(1.0)).changed() { changed = true; }
                            ui.end_row();
                            ui.label("Font file (.ttf, blank = auto)");
                            if ui.text_edit_singleline(&mut self.cfg.font_file).changed() { changed = true; }
                            ui.end_row();
                            ui.label("Tab width");
                            if ui.add(egui::DragValue::new(&mut self.cfg.tab_width).range(1..=16)).changed() { changed = true; }
                            ui.end_row();
                            ui.label("Output pane height");
                            if ui.add(egui::Slider::new(&mut self.cfg.output_height, 60.0..=500.0)).changed() { changed = true; }
                            ui.end_row();
                        });
                        for (label, field) in [
                            ("Indent with spaces", &mut self.cfg.indent_spaces),
                            ("Line numbers", &mut self.cfg.line_numbers),
                            ("Word wrap", &mut self.cfg.word_wrap),
                            ("Auto-indent", &mut self.cfg.auto_indent),
                            ("AI autocomplete as I type", &mut self.cfg.ai_autocomplete),
                        ] {
                            if ui.checkbox(field, label).changed() { changed = true; }
                        }
                        ui.label(RichText::new("Font file change applies next launch. Everything else is live.")
                            .color(pal.gutter_fg).size(12.0));
                    }
                    1 => {
                        ui.label("Every panel can dock left, right, top or bottom, float as its own window, or hide. You can also use the < > ^ v [] x buttons in each panel header, and drag panel edges to resize. Layout is saved automatically.");
                        ui.add_space(8.0);
                        egui::Grid::new("layout_grid").num_columns(3).spacing([12.0, 8.0]).show(ui, |ui| {
                            for (id, title, _, _) in PANELS {
                                ui.label(title);
                                let mut dock = self.cfg.dock_of(id);
                                egui::ComboBox::from_id_salt(format!("dock-{id}"))
                                    .selected_text(dock.label()).show_ui(ui, |ui| {
                                        for d in DOCKS {
                                            if ui.selectable_value(&mut dock, d, d.label()).changed() {
                                                self.cfg.set_dock(id, dock);
                                                changed = true;
                                            }
                                        }
                                    });
                                let mut size = self.cfg.panel_size(id);
                                if ui.add(egui::Slider::new(&mut size, 80.0..=700.0).text("size")).changed() {
                                    self.cfg.set_panel_size(id, size);
                                    changed = true;
                                }
                                ui.end_row();
                            }
                        });
                        if ui.button("Reset layout to defaults").clicked() {
                            self.cfg.reset_layout();
                            changed = true;
                        }
                    }
                    2 => {
                        ui.label("Pick an AI provider for autocomplete and chat. Keys left blank are read from environment variables or ~/.config/la-discoteca.env where that applies. Keys are never shown after entry.");
                        ui.add_space(8.0);
                        ui.horizontal_wrapped(|ui| {
                            for (id, label) in AI_PROVIDERS {
                                if ui.selectable_label(self.cfg.ai_provider == id, label).clicked() {
                                    self.cfg.ai_provider = id.into();
                                    changed = true;
                                }
                            }
                        });
                        ui.add_space(8.0);
                        egui::Grid::new("ai_grid").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
                            match self.cfg.ai_provider.as_str() {
                                "gemini" => {
                                    ui.label("Gemini API key (blank = auto)");
                                    if ui.add(egui::TextEdit::singleline(&mut self.cfg.gemini_key).password(true)).changed() { changed = true; }
                                    ui.end_row();
                                    ui.label("Chat model");
                                    if ui.text_edit_singleline(&mut self.cfg.gemini_model).changed() { changed = true; }
                                    ui.end_row();
                                    ui.label("Autocomplete model");
                                    if ui.text_edit_singleline(&mut self.cfg.gemini_complete_model).changed() { changed = true; }
                                    ui.end_row();
                                }
                                "ollama" => {
                                    ui.label("Ollama URL (local)");
                                    if ui.text_edit_singleline(&mut self.cfg.ollama_url).changed() { changed = true; }
                                    ui.end_row();
                                    ui.label("Chat model");
                                    if ui.text_edit_singleline(&mut self.cfg.ollama_model).changed() { changed = true; }
                                    ui.end_row();
                                    ui.label("Autocomplete model (blank = chat)");
                                    if ui.text_edit_singleline(&mut self.cfg.ollama_complete_model).changed() { changed = true; }
                                    ui.end_row();
                                }
                                "huggingface" => {
                                    ui.label("HF token (blank = auto)");
                                    if ui.add(egui::TextEdit::singleline(&mut self.cfg.hf_token).password(true)).changed() { changed = true; }
                                    ui.end_row();
                                    ui.label("Chat model");
                                    if ui.text_edit_singleline(&mut self.cfg.hf_model).changed() { changed = true; }
                                    ui.end_row();
                                    ui.label("Autocomplete model");
                                    if ui.text_edit_singleline(&mut self.cfg.hf_complete_model).changed() { changed = true; }
                                    ui.end_row();
                                }
                                "custom" => {
                                    ui.label("Base URL (OpenAI-compatible)");
                                    if ui.text_edit_singleline(&mut self.cfg.custom_base_url).changed() { changed = true; }
                                    ui.end_row();
                                    ui.label("API key");
                                    if ui.add(egui::TextEdit::singleline(&mut self.cfg.custom_key).password(true)).changed() { changed = true; }
                                    ui.end_row();
                                    ui.label("Chat model");
                                    if ui.text_edit_singleline(&mut self.cfg.custom_model).changed() { changed = true; }
                                    ui.end_row();
                                    ui.label("Autocomplete model (blank = chat)");
                                    if ui.text_edit_singleline(&mut self.cfg.custom_complete_model).changed() { changed = true; }
                                    ui.end_row();
                                    ui.label("Works with OpenAI, OpenRouter and friends.");
                                    ui.end_row();
                                }
                                _ => {
                                    ui.label("Groq API key (blank = auto)");
                                    if ui.add(egui::TextEdit::singleline(&mut self.cfg.groq_key).password(true)).changed() { changed = true; }
                                    ui.end_row();
                                    ui.label("Chat model");
                                    if ui.text_edit_singleline(&mut self.cfg.groq_model).changed() { changed = true; }
                                    ui.end_row();
                                    ui.label("Autocomplete model");
                                    if ui.text_edit_singleline(&mut self.cfg.groq_complete_model).changed() { changed = true; }
                                    ui.end_row();
                                }
                            }
                        });
                        if ui.checkbox(&mut self.cfg.ai_autocomplete, "Autocomplete as I type (Tab accepts, Esc dismisses)").changed() { changed = true; }
                        ui.label(RichText::new(if ai_ready(&self.cfg) {
                            format!("* {} is ready.", ai_provider_label(&self.cfg))
                        } else {
                            format!("o {} needs a key/model first.", ai_provider_label(&self.cfg))
                        }).color(pal.accent));
                        if ui.button(format!("Test {} (opens AI panel)", ai_provider_label(&self.cfg))).clicked() {
                            self.show_panel("ai", Dock::Right);
                            self.ai_send("Reply with exactly: Legend Code AI works.".into());
                        }
                    }
                    3 => {
                        ui.label("Click a colour to change it. Saved on top of the theme.");
                        egui::Grid::new("colours").num_columns(4).spacing([10.0, 6.0]).show(ui, |ui| {
                            for (i, k) in COLOUR_KEYS.iter().enumerate() {
                                ui.label(*k);
                                let mut rgb = [pal.get(k).r(), pal.get(k).g(), pal.get(k).b()];
                                if ui.color_edit_button_srgb(&mut rgb).changed() {
                                    self.cfg.custom.insert(k.to_string(),
                                        to_hex(Color32::from_rgb(rgb[0], rgb[1], rgb[2])));
                                    changed = true;
                                }
                                if i % 2 == 1 { ui.end_row(); }
                            }
                        });
                        if ui.button("Reset colours to theme").clicked() {
                            self.cfg.custom.clear(); changed = true;
                        }
                    }
                    4 => {
                        ui.label("Click a binding, then press the new keys. Esc cancels.");
                        // capture
                        if let Some(action) = self.capturing.clone() {
                            let events = ctx.input(|i| i.events.clone());
                            for ev in events {
                                if let egui::Event::Key { key, pressed: true, modifiers, .. } = ev {
                                    if key == Key::Escape {
                                        self.capturing = None;
                                    } else if !matches!(key, Key::Tab) || modifiers.ctrl {
                                        let mut parts = Vec::new();
                                        if modifiers.ctrl { parts.push("ctrl".to_string()); }
                                        if modifiers.alt { parts.push("alt".to_string()); }
                                        if modifiers.shift { parts.push("shift".to_string()); }
                                        parts.push(key_name(key));
                                        self.cfg.keys.insert(action.clone(), parts.join("+"));
                                        self.capturing = None; changed = true;
                                    }
                                }
                            }
                        }
                        egui::Grid::new("keys").num_columns(2).spacing([12.0, 5.0]).show(ui, |ui| {
                            for (action, label, _) in ACTIONS {
                                ui.label(label);
                                let current = self.cfg.keys.get(action).cloned().unwrap_or_default();
                                let text = if self.capturing.as_deref() == Some(action) {
                                    "press keys...".to_string()
                                } else { current };
                                if ui.button(text).clicked() { self.capturing = Some(action.to_string()); }
                                ui.end_row();
                            }
                        });
                        if ui.button("Reset all keybindings").clicked() {
                            self.cfg.keys = ACTIONS.iter().map(|(a,_,d)| (a.to_string(), d.to_string())).collect();
                            changed = true;
                        }
                    }
                    _ => {
                        ui.label("Override how a language runs. Placeholders: {file} {dir} {name}. Blank = built-in.");
                        egui::Grid::new("runs").num_columns(2).spacing([12.0, 5.0]).show(ui, |ui| {
                            for lang in ALL_LANGS {
                                ui.label(lang);
                                let entry = self.cfg.run_commands.entry(lang.to_string()).or_default();
                                if ui.text_edit_singleline(entry).changed() { changed = true; }
                                ui.end_row();
                            }
                        });
                    }
                }
            });
        });
        if changed { self.cfg.save(); }
        if !open { self.dialog = Dialog::None; self.capturing = None; }
    }
}

fn main() -> eframe::Result {
    let files: Vec<String> = std::env::args().skip(1).collect();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1150.0, 780.0])
            .with_title("Legend Code"),
        ..Default::default()
    };
    eframe::run_native("Legend Code", options,
        Box::new(move |cc| Ok(Box::new(App::new(cc, files)))))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn modern_style_no_shadows_layered() {
        let pal = theme_palette("Legend Dark");
        // layers are distinct: base below card below raised, border visible
        assert_ne!(pal.base(), pal.panel_bg);
        assert_ne!(pal.raised(), pal.panel_bg);
        assert_ne!(pal.border(), pal.panel_bg);
        let ctx = egui::Context::default();
        apply_ui_style(&ctx, &pal, false);
        let s = ctx.style();
        assert_eq!(s.visuals.window_shadow, egui::Shadow::NONE);
        assert_eq!(s.visuals.popup_shadow, egui::Shadow::NONE);
        assert!(s.visuals.window_rounding.nw >= 10.0);
        assert_eq!(s.visuals.panel_fill, Color32::TRANSPARENT);
    }
    #[test]
    fn liquid_glass_style_is_translucent_and_optional() {
        // modern layered stays the default
        assert_eq!(Config::default().ui_style, "modern");
        assert!(!is_glass("modern"));
        assert!(is_glass("glass"));
        assert_eq!(ui_style_label("glass"), "Liquid glass");
        let pal = theme_palette("Legend Dark");
        // glass cards are translucent with bigger rounding; modern opaque
        let glass_card = card_frame(&pal, pal.panel_bg, true);
        assert!(glass_card.fill.a() < 255, "glass card must be translucent");
        assert!(glass_card.rounding.nw > card_frame(&pal, pal.panel_bg, false).rounding.nw);
        assert_eq!(card_frame(&pal, pal.panel_bg, false).fill.a(), 255);
        assert_eq!(gap_frame(&pal, true).fill, Color32::TRANSPARENT);
        assert_eq!(gap_frame(&pal, false).fill, Color32::TRANSPARENT);
        let ctx = egui::Context::default();
        apply_ui_style(&ctx, &pal, true);
        let s = ctx.style();
        assert!(s.visuals.window_fill.a() < 255, "glass windows translucent");
        assert!(s.visuals.window_rounding.nw >= 18.0);
        assert_ne!(s.visuals.window_shadow, egui::Shadow::NONE);
    }
    #[test]
    fn ui_source_is_ascii_no_tofu_glyphs() {
        // UI icons/labels must stay ASCII: the default egui/terminal fonts
        // lack many symbol glyphs, which showed up as tofu boxes.
        assert!(include_str!("main.rs").is_ascii(),
            "non-ASCII glyph in source may render as a tofu box");
    }
    #[test]
    fn groq_defaults_are_current() {
        let mut c = Config::default();
        assert_eq!(c.groq_model, "openai/gpt-oss-120b");
        assert_eq!(c.groq_complete_model, "openai/gpt-oss-20b");
        // old saved configs migrate off the retired Llama models
        c.groq_model = "llama-3.3-70b-versatile".into();
        c.groq_complete_model = "llama-3.1-8b-instant".into();
        migrate_groq_models(&mut c);
        assert_eq!(c.groq_model, "openai/gpt-oss-120b");
        assert_eq!(c.groq_complete_model, "openai/gpt-oss-20b");
        // a user's own choice is left alone
        c.groq_model = "qwen/qwen3.8-27b".into();
        migrate_groq_models(&mut c);
        assert_eq!(c.groq_model, "qwen/qwen3.8-27b");
    }
    #[test]
    fn ai_provider_endpoints() {
        let mut c = Config::default();
        assert_eq!(ai_provider_label(&c), "Groq");
        let (url, _, model) = ai_endpoint(&c, false);
        assert_eq!(url, "https://api.groq.com/openai/v1/chat/completions");
        assert_eq!(model, "openai/gpt-oss-120b");
        c.ai_provider = "gemini".into();
        let (url, _, model) = ai_endpoint(&c, true);
        assert!(url.contains("generativelanguage.googleapis.com"));
        assert_eq!(model, "gemini-3.1-flash-lite");
        c.ai_provider = "ollama".into();
        let (url, key, _) = ai_endpoint(&c, false);
        assert_eq!(url, "http://localhost:11434/v1/chat/completions");
        assert!(key.is_none());
        assert!(ai_ready(&c));
        c.ai_provider = "huggingface".into();
        assert_eq!(ai_endpoint(&c, false).0, "https://router.huggingface.co/v1/chat/completions");
        c.ai_provider = "custom".into();
        c.custom_base_url = "https://openrouter.ai/api/v1/".into();
        c.custom_model = "some/model".into();
        assert_eq!(ai_endpoint(&c, false).0, "https://openrouter.ai/api/v1/chat/completions");
        assert!(ai_ready(&c));
    }
    #[test]
    fn keys_parse() {
        assert!(parse_key("ctrl+s").is_some());
        assert!(parse_key("ctrl+x").is_some());
        assert!(parse_key("ctrl+q").is_some());
        assert!(parse_key("ctrl+r").is_some());
        assert!(parse_key("ctrl+o").is_some());
        assert!(parse_key("ctrl+u").is_some());
        assert!(parse_key("f5").is_some());
        assert!(parse_key("ctrl+shift+s").is_some());
    }
    #[test]
    fn langs_and_run() {
        assert_eq!(language_for(Some(Path::new("a.py"))), "Python");
        assert_eq!(language_for(Some(Path::new("a.rs"))), "Rust");
        assert_eq!(language_for(Some(Path::new("a.html"))), "HTML");
        let argv = run_argv(Path::new("/tmp/a.py"), &HashMap::new()).unwrap();
        assert_eq!(argv[0], "python3");
        assert!(run_argv(Path::new("/tmp/a.md"), &HashMap::new()).is_err());
    }

    #[test]
    fn gutter_rows_cover_all_lines() {
        // 40 plain lines: every row numbered 1..=40 (the old Label gutter
        // stopped at 32 in the user's screenshot).
        let ends: Vec<bool> = (0..40).map(|i| i < 39).collect();
        let rows = line_number_rows(&ends);
        assert_eq!(rows.len(), 40);
        assert_eq!(rows[32], (32, 33));
        assert_eq!(rows[39], (39, 40));
        // Wrapped line: rows 0-1 are line 1, row 2 is line 2, row 3 blank line 3.
        let ends = vec![false, true, true, false];
        assert_eq!(line_number_rows(&ends), vec![(0, 1), (2, 2), (3, 3)]);
        // Trailing newline gives a final empty numbered line.
        let ends = vec![true, false];
        assert_eq!(line_number_rows(&ends), vec![(0, 1), (1, 2)]);
    }
    #[test]
    fn dock_and_layout_roundtrip() {
        for d in DOCKS { assert_eq!(Dock::from_str(d.as_str()), d); }
        let mut cfg = Config::default();
        assert_eq!(cfg.dock_of("explorer"), Dock::Left);
        assert_eq!(cfg.dock_of("ai"), Dock::Right);
        assert_eq!(cfg.dock_of("terminal"), Dock::Bottom);
        cfg.set_dock("ai", Dock::Float);
        assert_eq!(cfg.dock_of("ai"), Dock::Float);
        cfg.set_float_rect("ai", egui::Rect::from_min_size(egui::pos2(10.0, 20.0), egui::vec2(300.0, 400.0)));
        let r = cfg.float_rect("ai").unwrap();
        assert_eq!((r.min.x, r.min.y, r.width(), r.height()), (10.0, 20.0, 300.0, 400.0));
        cfg.reset_layout();
        assert_eq!(cfg.dock_of("ai"), Dock::Right);
    }
    #[test]
    fn plugin_manifest_and_command() {
        let dir = Path::new("/tmp/plug");
        let p = parse_manifest("wc", dir,
            "name=Word Count\ndescription=Counts\nversion=1.0.0\ncommand=python3 {plugin_dir}/wc.py {file} {workspace}\non_save=true\n").unwrap();
        assert_eq!(p.name, "Word Count");
        assert!(p.on_save);
        let cmd = plugin_command(&p, Path::new("/home/u/proj/main.py"), Path::new("/home/u/proj"));
        assert_eq!(cmd, "python3 /tmp/plug/wc.py /home/u/proj/main.py /home/u/proj");
        assert!(parse_manifest("x", dir, "name=No command\n").is_none());
    }
    #[test]
    fn json_helpers() {
        assert_eq!(json_escape("a\"b\nc"), "a\\\"b\\nc");
        let resp = r#"{"choices":[{"message":{"role":"assistant","content":"hi\nthere \u0041"}}]}"#;
        assert_eq!(json_extract(resp, "content").unwrap(), "hi\nthere A");
        let err = r#"{"error":{"message":"bad key","type":"x"}}"#;
        assert_eq!(json_extract(err, "message").unwrap(), "bad key");
    }
    #[test]
    fn highlight_sections() {
        let pal = theme_palette("Legend Dark");
        let job = highlight_job("def f(): return 'hi' # c", "Python", &pal, 14.0, f32::INFINITY);
        assert!(job.sections.len() > 3);
        assert_eq!(job.text, "def f(): return 'hi' # c");
    }

    #[test]
    fn big_file_ai_context() {
        // Autocomplete window: 100 lines before, 20 after the cursor line.
        let text: String = (1..=500).map(|i| format!("line{i} = {i}\n")).collect();
        let cursor: usize = (1..250).map(|i| format!("line{i} = {i}\n").chars().count()).sum::<usize>() + 4;
        let ctx = cursor_context(&text, cursor, 2500);
        assert!(ctx.contains("line150"), "100 lines before cursor included");
        assert!(!ctx.contains("line149 ="), "older lines left out");
        assert!(ctx.contains("line270"), "20 lines after cursor included");
        assert!(!ctx.contains("line271 ="), "farther suffix left out");
        assert!(ctx.contains("<CURSOR>"));
        assert!(estimate_tokens(&ctx) <= 2500);
        // Huge single line still fits the cap and keeps the cursor.
        let huge = "x".repeat(200_000);
        let ctx = cursor_context(&huge, 100_000, 2500);
        assert!(ctx.contains("<CURSOR>"));
        assert!(estimate_tokens(&ctx) <= 2500);
        // Chat context: outline + relevant chunk, not the whole file.
        let mut big = String::from("def alpha():\n    pass\n");
        for i in 0..400 { big += &format!("# filler {i}\n"); }
        big += "def zebra_handler():\n    return 'zebra'\n";
        for i in 0..400 { big += &format!("# more filler {i}\n"); }
        let mut cache = AiIndexCache::default();
        let ctx = ai_file_context(&mut cache, "big.py", &big, "Python",
            "what does zebra_handler do?", Some(0), 5000);
        assert!(ctx.contains("Outline:"), "outline sent for big file");
        assert!(ctx.contains("zebra_handler"), "relevant section sent");
        assert!(ctx.contains("omitted"), "omission is stated");
        assert!(estimate_tokens(&ctx) <= 5000);
        assert_eq!(cache.builds, 1);
        // Second ask reuses the cached index; an edit rebuilds it.
        let _ = ai_file_context(&mut cache, "big.py", &big, "Python",
            "zebra again?", None, 5000);
        assert_eq!(cache.builds, 1, "index cached between asks");
        let changed = format!("{big}def omega():\n    pass\n");
        let _ = ai_file_context(&mut cache, "big.py", &changed, "Python",
            "omega?", None, 5000);
        assert_eq!(cache.builds, 2, "edit invalidates the cached index");
        // Small files still go whole.
        let small = ai_file_context(&mut cache, "s.py", "print(1)\n", "Python", "hi", None, 5000);
        assert!(small.contains("print(1)"));
        // Per-provider caps: Groq is the tightest cloud cap.
        let mut cfg = Config::default();
        assert_eq!(ai_input_token_cap(&cfg, false), 5000);
        assert_eq!(ai_input_token_cap(&cfg, true), 2500);
        cfg.ai_provider = "gemini".into();
        assert!(ai_input_token_cap(&cfg, false) > ai_input_token_cap(&Config::default(), false));
        // History trimming drops oldest first, keeps the newest.
        let msgs: Vec<(String, String)> = (0..10)
            .map(|i| ("user".into(), format!("msg{i} {}", "y".repeat(4000)))).collect();
        let trimmed = trim_messages_to_cap("sys", &msgs, 5000);
        assert!(trimmed.len() < msgs.len());
        assert!(trimmed.last().unwrap().1.contains("msg9"), "newest kept");
        assert!(!trimmed.iter().any(|(_, c)| c.contains("msg0 ")), "oldest dropped first");
        let total: usize = trimmed.iter().map(|(_, c)| estimate_tokens(c)).sum();
        assert!(total <= 5000);
    }
}
