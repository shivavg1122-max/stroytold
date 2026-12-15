//! Small shared widgets drawn from theme tokens: cards, buttons, pills, badges, empty states.

use crate::i18n::tr;
use crate::icons;
use crate::theme::{self, ControlSize, Tokens, confidence_color, confidence_label};
use craft_anything_engine::evidence::Confidence;
use egui::{Color32, Frame, Response, RichText, Sense, Stroke, Ui, Vec2};

/// Lay out `text` in the label style ([`theme::label_text`]) for painting.
pub fn label_galley(ui: &Ui, text: &str, size: f32, color: Color32) -> std::sync::Arc<egui::Galley> {
    egui::WidgetText::from(theme::label_text(text, size).color(color)).into_galley(
        ui,
        Some(egui::TextWrapMode::Extend),
        f32::INFINITY,
        egui::FontSelection::Default,
    )
}

/// 0..1 as the pointer rests on `resp` (a short ease, so hover states don't snap).
pub fn hover_t(ui: &Ui, resp: &Response) -> f32 {
    ui.ctx().animate_bool_with_time(resp.id.with("hover-t"), resp.hovered() || resp.has_focus(), 0.12)
}

/// The frame every text field uses: a field-coloured box with the edge every control has at
/// rest, and roomy padding.
pub fn text_field_frame(t: &Tokens) -> Frame {
    Frame::new().fill(t.field).stroke(Stroke::new(1.0, t.card_border)).corner_radius(t.r()).inner_margin(theme::pad::FIELD)
}

/// The text-field frame for dense panels (filters, offsets, forms).
pub fn text_field_frame_compact(t: &Tokens) -> Frame {
    text_field_frame(t).inner_margin(theme::pad::FIELD_COMPACT)
}

/// The label size of the standard control (buttons, switches, drop-downs, chips), in the
/// [`label_galley`] style, so a row of mixed controls reads as one size.
pub const CONTROL_TEXT: f32 = theme::ControlSize::Medium.text();

/// How tall the standard control is drawn: buttons, switches, drop-downs and the chips beside them.
pub fn control_height() -> f32 {
    theme::ControlSize::Medium.height()
}

/// A wrapping row of labels and controls that is a control tall from its first item, so a label
/// placed before a drop-down or button is centred on it rather than on egui's shorter default row.
pub fn control_row<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
    let h = control_height();
    row_from(ui, h, true, add)
}

/// [`control_row`] on one line, for a row that never wraps.
pub fn control_line<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
    let h = control_height();
    row_from(ui, h, false, add)
}

/// A row that is `height` tall from its first item: everything in it centres on its tallest
/// control (a big Start button), not on egui's shorter default row.
pub fn tall_row<R>(ui: &mut Ui, height: f32, add: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
    row_from(ui, height, false, add)
}

fn row_from<R>(ui: &mut Ui, height: f32, wrap: bool, add: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
    let saved = ui.spacing().interact_size.y;
    ui.spacing_mut().interact_size.y = height;
    let inner = |ui: &mut Ui| {
        ui.spacing_mut().interact_size.y = saved;
        add(ui)
    };
    let r = if wrap { ui.horizontal_wrapped(inner) } else { ui.horizontal(inner) };
    ui.spacing_mut().interact_size.y = saved;
    r
}

/// A one-line text field drawn like the controls beside it: [`control_height`] tall, its text and
/// its hint in the control size, centred. Chain `.desired_width`, `.password` and the rest on as usual.
pub fn field<'t>(ui: &Ui, text: &'t mut dyn egui::TextBuffer, hint: &str) -> egui::TextEdit<'t> {
    let font = egui::FontId::proportional(CONTROL_TEXT);
    egui::TextEdit::singleline(text)
        .font(font.clone())
        .hint_text(RichText::new(tr(hint)).font(font))
        .align(egui::Align2::LEFT_CENTER)
        .min_size(Vec2::new(0.0, control_height() - 2.0))
        .frame(text_field_frame_compact(&Tokens::get(ui.ctx())))
}

/// A switch with a label, in place of a checkbox. Flips `on` when clicked.
pub fn toggle(ui: &mut Ui, on: &mut bool, label: &str) -> Response {
    let t = Tokens::get(ui.ctx());
    // The label wraps to the room left, so a long one can't push a narrow panel wider.
    let wrap = (ui.available_width() - 42.0).max(80.0);
    let g = (!label.is_empty()).then(|| ui.painter().layout(tr(label), egui::FontId::proportional(theme::SMALL), t.text, wrap));
    let w = 32.0 + g.as_ref().map_or(0.0, |g| g.size().x + 10.0);
    let h = g.as_ref().map_or(ControlSize::Small.height(), |g| g.size().y.max(ControlSize::Small.height()));
    let (rect, mut resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let how = ui.ctx().animate_bool_with_time(resp.id, *on, 0.12);
    let sw = egui::Rect::from_min_size(egui::pos2(rect.left(), rect.top() + 3.0), Vec2::new(32.0, 18.0));
    ui.painter().rect(sw, 9.0, theme::mix(t.field, t.accent, how), Stroke::new(1.0, theme::mix(t.field_border, t.accent, how)), egui::StrokeKind::Inside);
    let knob = egui::pos2(egui::lerp(sw.left() + 9.0..=sw.right() - 9.0, how), sw.center().y);
    ui.painter().circle_filled(knob, 6.0, theme::mix(t.text_dim, t.on_accent, how));
    if let Some(g) = g {
        ui.painter().galley(egui::pos2(sw.right() + 10.0, rect.center().y - g.size().y / 2.0), g, t.text);
    }
    focus_ring(ui, &resp, sw);
    let state = *on;
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, state, tr(label)));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Every dropdown field: egui's combo box with our arrow, and a list whose rows are
/// [`menu_item`]s sitting close together.
pub fn dropdown(id_salt: impl egui::AsIdSalt) -> egui::ComboBox<'static> {
    egui::ComboBox::from_id_salt(id_salt).icon(combo_icon).popup_style(egui::style::StyleModifier::from(|s: &mut egui::Style| {
        s.spacing.item_spacing.y = theme::space::XXS;
    }))
}

/// A drop-down with the shared control size, bounded by its caller's slot.
pub fn combo<R>(
    ui: &mut Ui,
    combo: egui::ComboBox<'_>,
    width: f32,
    selected: impl Into<egui::WidgetText>,
    add: impl FnOnce(&mut Ui) -> R,
) -> egui::InnerResponse<Option<R>> {
    let h = control_height();
    let line = label_galley(ui, "Ag", CONTROL_TEXT, Color32::PLACEHOLDER).size().y;
    // egui's combo box measures from the top of its slot, and in a centred layout it then lands a
    // padding lower. So it gets a slot of exactly its height, centred in a row that is taller.
    let slot = ui.available_rect_before_wrap();
    let width = width.min((slot.right().min(ui.clip_rect().right()) - slot.left()).max(0.0)).max(0.0);
    let layout = ui.layout();
    let top = if layout.is_horizontal() && layout.vertical_align() == egui::Align::Center && slot.height() > h {
        slot.top() + ((slot.height() - h) / 2.0).round()
    } else {
        slot.top()
    };
    let rect = egui::Rect::from_min_size(egui::pos2(slot.left(), top), Vec2::new(width, h));
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::left_to_right(egui::Align::Min)), |ui| {
        ui.style_mut().text_styles.insert(egui::TextStyle::Button, theme::medium(CONTROL_TEXT));
        // egui grows a short combo box downward only, so the padding does the centring.
        ui.spacing_mut().button_padding.y = ((h - line) / 2.0).max(0.0);
        // A caption-sized override around it (a card's fine print) would shrink its text.
        ui.style_mut().override_text_style = None;
        ui.style_mut().override_font_id = None;
        // ComboBox::width is a minimum. Bound the painted label separately, retaining the whole
        // text in the galley for accessibility and the native keyboard and menu interaction.
        let spacing = ui.spacing();
        let label_width = (width - 2.0 * spacing.button_padding.x - spacing.icon_width - spacing.icon_spacing).max(0.0);
        let selected = selected.into().into_galley(ui, Some(egui::TextWrapMode::Truncate), label_width, egui::TextStyle::Button);
        combo.width(width).selected_text(selected).icon(combo_icon).show_ui(ui, add)
    })
    .inner
}

/// How long a dropdown's list takes to fade in.
const POPUP_FADE: f64 = 0.12;

/// How visible the list `ui` belongs to is as it fades in. The fade starts again when the list
/// wasn't drawn on the frame before (by frame, not by the clock: frames can be far apart).
fn popup_fade(ui: &Ui) -> f32 {
    let (now, frame) = (ui.input(|i| i.time), ui.ctx().cumulative_frame_nr());
    let id = ui.scope_id().with("popup-fade");
    let (since, seen) = ui.data(|d| d.get_temp::<(f64, u64)>(id)).unwrap_or((now, frame));
    let since = if frame.saturating_sub(seen) > 1 { now } else { since };
    ui.data_mut(|d| d.insert_temp(id, (since, frame)));
    let how = ((now - since) / POPUP_FADE).clamp(0.0, 1.0) as f32;
    if how < 1.0 {
        ui.ctx().request_repaint();
    }
    // Never invisible: the first frame already shows where the list is.
    0.35 + 0.65 * how
}

/// One row of a dropdown's list or of a menu: a soft fill eases in under the pointer, and the chosen row has a
/// tick at its end (so it doesn't rely on colour alone). `text` is shown as given.
pub fn menu_item(ui: &mut Ui, selected: bool, text: impl Into<String>) -> Response {
    menu_item_layout(ui, selected, text.into(), false)
}

/// A dropdown row bounded to the list's width. Keep the full accessible name when its
/// painted label needs an ellipsis (for example, a server's long model identifier).
pub fn menu_item_truncated(ui: &mut Ui, selected: bool, text: impl Into<String>) -> Response {
    menu_item_layout(ui, selected, text.into(), true)
}

fn menu_item_layout(ui: &mut Ui, selected: bool, text: String, truncate: bool) -> Response {
    let t = Tokens::get(ui.ctx());
    ui.set_opacity(popup_fade(ui));
    // Rows sit close together, whatever list they are in.
    ui.spacing_mut().item_spacing.y = theme::space::XXS;
    let size = ControlSize::Medium;
    let tick = size.icon() + theme::space::SM;
    let galley = if truncate {
        egui::WidgetText::from(RichText::new(&text).font(egui::FontId::proportional(size.text())).color(t.text)).into_galley(
            ui,
            Some(egui::TextWrapMode::Truncate),
            (ui.available_width() - theme::space::SM * 2.0 - tick).max(0.0),
            egui::FontSelection::Default,
        )
    } else {
        ui.painter().layout_no_wrap(text.clone(), egui::FontId::proportional(size.text()), t.text)
    };
    let wanted = galley.size().x + theme::space::SM * 2.0 + tick;
    // As wide as the list, which is as wide as its widest row: while the list is being measured
    // a row asks only for what it needs, or a menu would open at its widest.
    let width = if truncate {
        ui.available_width()
    } else if ui.is_sizing_pass() {
        wanted
    } else {
        wanted.max(ui.available_width())
    };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, size.height()), Sense::click());
    let h = hover_t(ui, &resp);
    let fill = if resp.is_pointer_button_down_on() { t.pressed } else { theme::mix(Color32::TRANSPARENT, t.hover, h) };
    ui.painter().rect_filled(rect, t.radius_sm, fill);
    let ink = if selected { t.text } else { theme::mix(t.text_dim, t.text, h) };
    ui.painter().galley_with_override_text_color(egui::pos2(rect.left() + theme::space::SM, rect.center().y - galley.size().y / 2.0), galley, ink);
    if selected {
        let at = egui::Rect::from_center_size(egui::pos2(rect.right() - theme::space::SM - size.icon() / 2.0, rect.center().y), Vec2::splat(size.icon()));
        icons::paint(ui, at, "check", size.icon(), t.accent_ink);
    }
    focus_ring(ui, &resp, rect);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, &text));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// One of a list of things to do with what is shown (a panel's actions): an icon and a label on
/// a row as wide as the list, with a soft fill under the pointer. `danger` letters it in the
/// danger colour, for the one that deletes.
pub fn action_row(ui: &mut Ui, icon: &str, label: &str, danger: bool) -> Response {
    let t = Tokens::get(ui.ctx());
    let size = ControlSize::Medium;
    // A label longer than the row (another language's) goes on to a second line: a wider row would
    // widen the panel, which then slides under what is beside it (#2943).
    let width = ui.available_width();
    let room = (width - size.icon() - theme::space::SM * 3.0).max(0.0);
    let galley = ui.painter().layout(tr(label), egui::FontId::proportional(size.text()), t.text, room);
    let height = size.height().max(galley.size().y + theme::space::SM);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    let h = hover_t(ui, &resp);
    let fill = if resp.is_pointer_button_down_on() { t.pressed } else { theme::mix(Color32::TRANSPARENT, t.hover, h) };
    ui.painter().rect_filled(rect, t.radius_sm, fill);
    let ink = if danger { t.danger } else { theme::mix(t.text_dim, t.text, h) };
    let at = egui::Rect::from_min_size(egui::pos2(rect.left() + theme::space::SM, rect.center().y - size.icon() / 2.0), Vec2::splat(size.icon()));
    icons::paint(ui, at, icon, size.icon(), if danger { t.danger } else { theme::mix(t.icon, t.text, h) });
    ui.painter().galley_with_override_text_color(egui::pos2(at.right() + theme::space::SM, rect.center().y - galley.size().y / 2.0), galley, ink);
    focus_ring(ui, &resp, rect);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tr(label)));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A [`menu_item`] that sets `current` to `value` when picked. True when that changed it.
pub fn menu_choice<V: PartialEq>(ui: &mut Ui, current: &mut V, value: V, text: impl Into<String>) -> bool {
    let on = *current == value;
    let picked = menu_item(ui, on, text).clicked() && !on;
    if picked {
        *current = value;
    }
    picked
}

/// The dropdown arrow for every combo box: a Lucide chevron instead of egui's filled triangle.
pub fn combo_icon(ui: &Ui, rect: egui::Rect, _visuals: &egui::style::WidgetVisuals, _open: bool) {
    icons::paint(ui, rect.expand(2.0), "chevron-down", theme::icon::SM, Tokens::get(ui.ctx()).icon);
}

/// The disclosure arrow for every collapsing section: a Lucide chevron.
pub fn disclosure_icon(ui: &mut Ui, openness: f32, resp: &Response) {
    let t = Tokens::get(ui.ctx());
    let r = egui::Rect::from_center_size(resp.rect.center(), Vec2::splat(12.0));
    icons::paint(ui, r, if openness > 0.5 { "chevron-down" } else { "chevron-right" }, theme::icon::XS, t.text_faint);
}

/// Give a field without a visible label a name for screen readers (WCAG 4.1.2); egui doesn't
/// use the hint text for that.
pub fn named(resp: Response, name: &str) -> Response {
    resp.ctx.accesskit_node_builder(resp.id, |b| b.set_label(tr(name)));
    resp
}

/// Give the resize handle of the panel `panel` (the salt it was shown with, inside `parent`) the
/// translated `name`; egui gives it none, so it was a nameless stop when tabbing (#2813). egui
/// keeps the handle under the panel's id (the parent's scope id salted with the panel's) with
/// `"__resize"`; only a handle that egui drew is named, never one made up here.
pub fn name_resize_handle(parent: &Ui, panel: &str, name: &str) {
    let ctx = parent.ctx();
    let id = parent.scope_id().with_salt(egui::IdSalt::new(panel)).with("__resize");
    if ctx.read_response(id).is_some() {
        ctx.accesskit_node_builder(id, |b| {
            b.set_role(egui::accesskit::Role::Splitter);
            b.set_label(name);
        });
    }
}

/// A suggestion: a sentence in a hairline box that fills in a field when clicked. Wraps when
/// it's wider than the space it has; fills the width in a justified layout (a tidy list).
pub fn suggestion(ui: &mut Ui, text: &str) -> Response {
    let t = Tokens::get(ui.ctx());
    let max_w = ui.available_width().max(60.0);
    let g = ui.painter().layout(tr(text), egui::FontId::proportional(theme::SMALL), t.text, max_w - 26.0);
    let w = if ui.layout().horizontal_justify() { max_w } else { (g.size().x + 26.0).min(max_w) };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, (g.size().y + 14.0).max(control_height())), Sense::click());
    let h = hover_t(ui, &resp);
    ui.painter().rect(
        rect,
        t.radius,
        theme::mix(t.field, t.hover, h),
        Stroke::new(1.0, theme::mix(t.card_border, t.field_border, h)),
        egui::StrokeKind::Inside,
    );
    let pos = egui::pos2(rect.left() + 13.0, rect.center().y - g.size().y / 2.0);
    ui.painter().galley_with_override_text_color(pos, g, theme::mix(t.text_dim, t.text, h));
    focus_ring(ui, &resp, rect);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tr(text)));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A big, radio-like choice with an icon and plain words (and an optional line under them,
/// empty for none); the chosen one is in the app colour with a tick (so it doesn't rely on
/// colour alone). It grows taller when the words need it. Tiles that sit beside each other go
/// through [`choice_tiles`], which keeps them the same height.
pub fn choice_tile(ui: &mut Ui, size: Vec2, icon: &str, label: &str, blurb: &str, on: bool) -> Response {
    let tile = Tile { icon, label, blurb, on };
    let (title_h, text_h) = tile_text_size(ui, &tile, size.x - TILE_TEXT_INSET);
    paint_tile(ui, Vec2::new(size.x, size.y.max(text_h + 24.0)), &tile, title_h, text_h)
}

/// One choice in a row of [`choice_tiles`].
pub struct Tile<'a> {
    pub icon: &'a str,
    pub label: &'a str,
    /// The line under the title; empty for none.
    pub blurb: &'a str,
    pub on: bool,
}

/// What a tile's words leave of its width: the icon on the left and the tick on the right.
const TILE_TEXT_INSET: f32 = 84.0;
/// The space between tiles, across and down.
const TILE_GAP: f32 = 10.0;

/// Sibling choice tiles as one grid: as many columns as fit (at most `max_cols`, and only counts
/// that fill every row) with every title on one line in the current language, and every tile as
/// tall as the tallest, so their titles and the lines under them start at the same height.
/// `min_h` is the shortest a tile may be. Returns the index of the tile clicked.
pub fn choice_tiles(ui: &mut Ui, tiles: &[Tile], max_cols: usize, min_h: f32) -> Option<usize> {
    let cols = tile_columns(ui, tiles, max_cols, ui.available_width());
    let tile_w = tile_width(ui.available_width(), cols);
    let wrap = tile_w - TILE_TEXT_INSET;
    let (mut title_h, mut blurb_h) = (0.0_f32, None::<f32>);
    for tile in tiles {
        let (title, text) = tile_text_size(ui, tile, wrap);
        title_h = title_h.max(title);
        if !tile.blurb.is_empty() {
            blurb_h = Some(blurb_h.unwrap_or(0.0).max(text - title - 3.0));
        }
    }
    let text_h = title_h + blurb_h.map_or(0.0, |b| b + 3.0);
    let size = Vec2::new(tile_w, min_h.max(text_h + 24.0));
    let mut clicked = None;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(TILE_GAP);
        for (row, chunk) in tiles.chunks(cols.max(1)).enumerate() {
            ui.horizontal(|ui| {
                for (i, tile) in chunk.iter().enumerate() {
                    if paint_tile(ui, size, tile, title_h, text_h).clicked() {
                        clicked = Some(row * cols + i);
                    }
                }
            });
        }
    });
    clicked
}

/// How many columns [`choice_tiles`] uses in `width`: the most (up to `max_cols`) that fill every
/// row and keep every title on one line; one column when none does.
pub fn tile_columns(ui: &Ui, tiles: &[Tile], max_cols: usize, width: f32) -> usize {
    let t = Tokens::get(ui.ctx());
    let widest = tiles.iter().map(|x| ui.painter().layout_no_wrap(tr(x.label), theme::medium(theme::BODY), t.text).size().x).fold(0.0_f32, f32::max);
    (2..=max_cols.min(tiles.len())).rev().find(|&c| tiles.len().is_multiple_of(c) && widest <= tile_width(width, c) - TILE_TEXT_INSET).unwrap_or(1)
}

fn tile_width(width: f32, cols: usize) -> f32 {
    ((width - TILE_GAP * (cols as f32 - 1.0)) / cols.max(1) as f32).floor()
}

/// The title's height and the whole text's (title, then the blurb 3 points under it) at `wrap`.
fn tile_text_size(ui: &Ui, tile: &Tile, wrap: f32) -> (f32, f32) {
    let t = Tokens::get(ui.ctx());
    let title = ui.painter().layout(tr(tile.label), theme::medium(theme::BODY), t.text, wrap).size().y;
    let blurb =
        (!tile.blurb.is_empty()).then(|| ui.painter().layout(tr(tile.blurb), egui::FontId::proportional(theme::SMALL), t.text_dim, wrap).size().y + 3.0);
    (title, title + blurb.unwrap_or(0.0))
}

/// One tile at `size`, its text block `text_h` tall and centred, the blurb starting `title_h`
/// under the title's top (the tallest title in its row, so blurbs line up across the row).
fn paint_tile(ui: &mut Ui, size: Vec2, tile: &Tile, title_h: f32, text_h: f32) -> Response {
    let t = Tokens::get(ui.ctx());
    let wrap = size.x - TILE_TEXT_INSET;
    let g = ui.painter().layout(tr(tile.label), theme::medium(theme::BODY), t.text, wrap);
    let sub = (!tile.blurb.is_empty()).then(|| ui.painter().layout(tr(tile.blurb), egui::FontId::proportional(theme::SMALL), t.text_dim, wrap));
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let h = hover_t(ui, &resp);
    let (fill, stroke) = if tile.on {
        (t.accent_soft, Stroke::new(2.0, t.accent))
    } else {
        (theme::mix(t.field, t.hover, h), Stroke::new(1.0, theme::mix(t.card_border, t.field_border, h)))
    };
    ui.painter().rect(rect, t.radius, fill, stroke, egui::StrokeKind::Inside);
    let icon_rect = egui::Rect::from_center_size(egui::pos2(rect.left() + 28.0, rect.center().y), Vec2::splat(24.0));
    icons::paint(ui, icon_rect, tile.icon, theme::icon::XL, if tile.on { t.accent_ink } else { t.icon });
    let top = egui::pos2(icon_rect.right() + 12.0, rect.center().y - text_h / 2.0);
    ui.painter().galley(top, g, t.text);
    if let Some(s) = sub {
        ui.painter().galley(top + Vec2::new(0.0, title_h + 3.0), s, t.text_dim);
    }
    if tile.on {
        icons::paint(
            ui,
            egui::Rect::from_center_size(egui::pos2(rect.right() - 20.0, rect.center().y), Vec2::splat(18.0)),
            "check",
            theme::icon::LG,
            t.accent_ink,
        );
    }
    focus_ring(ui, &resp, rect);
    let (on, label) = (tile.on, tr(tile.label));
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, resp.enabled(), on, label.clone()));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A visible keyboard-focus ring around `rect` when `resp` has focus: a hairline in the app
/// colour on the control's edge and a soft 3 px halo outside it.
pub fn focus_ring(ui: &Ui, resp: &Response, rect: egui::Rect) {
    if resp.has_focus() {
        let t = Tokens::get(ui.ctx());
        ui.painter().rect_stroke(rect, t.radius, Stroke::new(3.0, t.accent_ink.gamma_multiply(0.45)), egui::StrokeKind::Outside);
        ui.painter().rect_stroke(rect, t.radius, Stroke::new(1.0, t.accent_ink), egui::StrokeKind::Inside);
    }
}

/// How long a focus edge takes to fade in or out.
pub const FOCUS_FADE: f32 = 0.12;

/// A text field with no box of its own (it sits in a bigger one that shows focus itself): the
/// ring [`text_focus_ring`] draws would hug its bare text, so it gets none.
pub fn frameless_field(resp: &Response) {
    resp.ctx.data_mut(|d| d.insert_temp(resp.id.with("frameless-field"), true));
}

/// Cut, Copy and Paste on a right-click in any text box (#2488): egui's text boxes have no menu of
/// their own, so with the mouse alone nothing could be pasted, an API key included. Run once a
/// frame, after the screens. A choice gives the box its focus back and asks the window for the
/// clipboard action, which egui then applies to it. Not in a browser: its eframe drops these
/// requests, and there the browser's own shortcuts work.
pub fn text_box_menu(ctx: &egui::Context) {
    use egui::text_edit::TextEditState;
    if cfg!(target_arch = "wasm32") {
        return;
    }
    let (key, kept) = (egui::Id::unique("text-box-menu"), egui::Id::unique("text-box-selection"));
    // egui moves a box's cursor on any press, the right button's too, so the selection the menu
    // acts on is the one the focused box had before: kept from each frame the right button is left alone.
    let right = egui::PointerButton::Secondary;
    if !ctx.input(|i| i.pointer.button_pressed(right) || i.pointer.button_down(right) || i.pointer.button_released(right))
        && let Some(id) = ctx.memory(|m| m.focused())
        && let Some(range) = TextEditState::load(ctx, id).and_then(|s| s.cursor.char_range())
    {
        let password = ctx.output(|o| o.ime.as_ref().is_some_and(|ime| ime.purpose == egui::IMEPurpose::Password));
        ctx.data_mut(|d| d.insert_temp(kept, (id, range, password)));
    }
    if ctx.input(|i| i.pointer.secondary_clicked())
        && let Some(target) = text_box_under_pointer(ctx)
    {
        // Its selection comes back, and only a selection outside a password field can be cut or copied.
        let selection =
            ctx.data(|d| d.get_temp::<(egui::Id, egui::text::CCursorRange, bool)>(kept)).filter(|(id, range, _)| *id == target && !range.is_empty());
        if let (Some((_, range, _)), Some(mut state)) = (selection, TextEditState::load(ctx, target)) {
            state.cursor.set_char_range(Some(range));
            state.store(ctx, target);
        }
        ctx.data_mut(|d| d.insert_temp(key, (target, selection.is_some_and(|(_, _, password)| !password))));
    }
    let Some((target, copies)) = ctx.data(|d| d.get_temp::<(egui::Id, bool)>(key)) else { return };
    let Some(response) = ctx.read_response(target) else {
        ctx.data_mut(|d| d.remove::<(egui::Id, bool)>(key));
        return;
    };
    let shown = response.context_menu(|ui| {
        let choices =
            [("Cut", egui::ViewportCommand::RequestCut), ("Copy", egui::ViewportCommand::RequestCopy), ("Paste", egui::ViewportCommand::RequestPaste)];
        for (label, command) in choices.into_iter().skip(if copies { 0 } else { 2 }) {
            if menu_item(ui, false, tr(label)).clicked() {
                ui.ctx().memory_mut(|m| m.request_focus(target));
                ui.ctx().send_viewport_cmd(command);
                ui.close();
            }
        }
    });
    if shown.is_none() && !response.secondary_clicked() {
        ctx.data_mut(|d| d.remove::<(egui::Id, bool)>(key));
    }
}

/// The text box under the pointer, on the layer the pointer is over.
fn text_box_under_pointer(ctx: &egui::Context) -> Option<egui::Id> {
    let pos = ctx.pointer_interact_pos()?;
    let layer = ctx.layer_id_at(pos)?;
    let under: Vec<egui::Id> =
        ctx.viewport(|v| v.this_pass.widgets.get_layer(layer).filter(|w| w.enabled && w.interact_rect.contains(pos)).map(|w| w.id).collect());
    // Every text box keeps its state under its own id; nothing else does.
    under.into_iter().rev().find(|id| egui::text_edit::TextEditState::load(ctx, *id).is_some())
}

/// The focus edge of whichever text field is being typed in: the same hairline and halo as
/// [`focus_ring`], faded in and out. Drawn once a frame, after the screens, because a field's
/// own frame can't know it has focus.
pub fn text_focus_ring(ctx: &egui::Context) {
    let key = egui::Id::unique("text-focus-ring");
    let focused =
        ctx.memory(|m| m.focused()).filter(|id| ctx.text_edit_focused() && !ctx.data(|d| d.get_temp::<bool>(id.with("frameless-field")).unwrap_or(false)));
    // The field that had it last fades out.
    let Some(id) = focused.or_else(|| ctx.data(|d| d.get_temp::<egui::Id>(key))) else { return };
    let how = ctx.animate_bool_with_time(id.with("focus-ring"), focused == Some(id), FOCUS_FADE);
    match focused {
        Some(now) => {
            ctx.data_mut(|d| d.insert_temp(key, now));
        }
        None if how <= 0.0 => ctx.data_mut(|d| d.remove::<egui::Id>(key)),
        None => {}
    }
    let Some(resp) = ctx.read_response(id).filter(|_| how > 0.0) else { return };
    let t = Tokens::get(ctx);
    // Clipped to what the field's own layer shows of it (a field half scrolled out of a list).
    let painter = ctx.layer_painter(resp.layer_id).with_clip_rect(resp.interact_rect.expand(4.0));
    painter.rect_stroke(resp.rect, t.radius, Stroke::new(3.0, t.accent_ink.gamma_multiply(0.45 * how)), egui::StrokeKind::Outside);
    painter.rect_stroke(resp.rect, t.radius, Stroke::new(1.0, t.accent_ink.gamma_multiply(how)), egui::StrokeKind::Inside);
}

/// A card frame: a soft rounded box with a hairline edge.
pub fn card(t: &Tokens) -> Frame {
    Frame::new().fill(t.card).stroke(Stroke::new(1.0, t.card_border)).corner_radius(t.r_lg()).inner_margin(theme::pad::CARD)
}

/// A quieter, denser panel frame for the workbench.
pub fn panel(t: &Tokens) -> Frame {
    Frame::new().fill(t.card).stroke(Stroke::new(1.0, t.card_border)).corner_radius(t.r()).inner_margin(theme::pad::PANEL)
}

/// What a button is for, which decides its fill and ink.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonKind {
    /// The main action of a screen or card: ink-filled (light on dark in the dark theme).
    Primary,
    /// Any other action: a card-coloured box with a soft edge.
    Secondary,
    /// An action that stays quiet until it's wanted: no box until the pointer is on it.
    Ghost,
    /// An action that deletes or can't be undone: filled in the danger colour.
    Danger,
}

/// Every button in the app: one of four kinds, at one of the control sizes, with an optional icon.
#[must_use = "put it in a ui with `ui.add(widget);`"]
pub struct Button<'a> {
    kind: ButtonKind,
    size: ControlSize,
    icon: Option<&'a str>,
    label: &'a str,
    enabled: bool,
    wide: bool,
}

impl<'a> Button<'a> {
    /// `label` is translated here.
    pub fn new(kind: ButtonKind, label: &'a str) -> Self {
        Self { kind, size: ControlSize::Medium, icon: None, label, enabled: true, wide: false }
    }

    /// As wide as the room it has (the one action of a narrow panel).
    pub fn wide(mut self) -> Self {
        self.wide = true;
        self
    }

    pub fn icon(mut self, icon: Option<&'a str>) -> Self {
        self.icon = icon;
        self
    }

    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
}

impl egui::Widget for Button<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let Button { kind, size, icon, label, enabled, wide } = self;
        let t = Tokens::get(ui.ctx());
        let galley = label_galley(ui, &tr(label), size.text(), t.text);
        let icon_w = if icon.is_some() { size.icon() + ICON_GAP } else { 0.0 };
        // Taller than its size only when the label is (a zoomed or fallback font).
        let wanted = Vec2::new(galley.size().x + icon_w + size.pad_x() * 2.0, (galley.size().y + theme::space::SM).max(size.height()));
        let wanted = if wide { Vec2::new(wanted.x.max(ui.available_width()), wanted.y) } else { wanted };
        let (rect, resp) = ui.allocate_exact_size(wanted, if enabled { Sense::click() } else { Sense::hover() });
        let h = if enabled { hover_t(ui, &resp) } else { 0.0 };
        let down = enabled && resp.is_pointer_button_down_on();
        let clear = Color32::TRANSPARENT;
        // Fill, edge, label, icon.
        let (fill, edge, fg, tint) = match kind {
            ButtonKind::Primary if !enabled => (t.pressed, clear, t.text_faint, t.text_faint),
            _ if !enabled => (clear, if kind == ButtonKind::Ghost { clear } else { t.card_border }, t.text_faint, t.text_faint),
            ButtonKind::Primary => (theme::mix(t.text, t.canvas, if down { 0.25 } else { 0.14 * h }), clear, t.canvas, t.canvas),
            ButtonKind::Secondary => {
                (if down { t.pressed } else { theme::mix(t.field, t.hover, h) }, theme::mix(t.card_border, t.field_border, h), t.text, t.icon)
            }
            ButtonKind::Ghost => {
                let ink = theme::mix(t.text_dim, t.text, h);
                (if down { t.pressed } else { theme::mix(clear, t.hover, h) }, clear, ink, ink)
            }
            ButtonKind::Danger => (theme::mix(t.danger, t.canvas, if down { 0.2 } else { 0.1 * h }), clear, t.canvas, t.canvas),
        };
        ui.painter().rect(rect, t.radius, fill, Stroke::new(1.0, edge), egui::StrokeKind::Inside);
        let mut x = (rect.center().x - (icon_w + galley.size().x) / 2.0).round();
        if let Some(i) = icon {
            icons::paint(ui, egui::Rect::from_min_size(egui::pos2(x, rect.center().y - size.icon() / 2.0), Vec2::splat(size.icon())), i, size.icon(), tint);
            x += icon_w;
        }
        ui.painter().galley_with_override_text_color(egui::pos2(x, rect.center().y - galley.size().y / 2.0), galley, fg);
        focus_ring(ui, &resp, rect);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, tr(label)));
        if enabled { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp }
    }
}

/// The gap between a button's icon and its label.
const ICON_GAP: f32 = 6.0;

/// The main action: an ink-filled button (light on dark in the dark theme).
pub fn primary(ui: &mut Ui, label: &str) -> Response {
    primary_icon(ui, None, label, true)
}

pub fn primary_icon(ui: &mut Ui, icon: Option<&str>, label: &str, enabled: bool) -> Response {
    ui.add(Button::new(ButtonKind::Primary, label).icon(icon).enabled(enabled))
}

/// Secondary button: a card-coloured box with a soft edge and an optional icon.
pub fn secondary(ui: &mut Ui, icon: Option<&str>, label: &str) -> Response {
    ui.add(Button::new(ButtonKind::Secondary, label).icon(icon))
}

/// A quiet button: no box until the pointer is on it.
pub fn ghost(ui: &mut Ui, icon: Option<&str>, label: &str) -> Response {
    ui.add(Button::new(ButtonKind::Ghost, label).icon(icon))
}

/// A button for something that deletes or can't be undone.
pub fn danger(ui: &mut Ui, icon: Option<&str>, label: &str) -> Response {
    ui.add(Button::new(ButtonKind::Danger, label).icon(icon))
}

/// A borderless text button in the accent colour.
pub fn link(ui: &mut Ui, label: &str) -> Response {
    link_text(ui, RichText::new(tr(label)))
}

/// [`link`] at the size of the text beside it, so a link closing a line reads as part of it.
pub fn link_sized(ui: &mut Ui, label: &str, size: f32) -> Response {
    link_text(ui, RichText::new(tr(label)).size(size))
}

/// [`link`] with its text styled by the caller (an id in the mono font), and not translated.
pub fn link_text(ui: &mut Ui, text: RichText) -> Response {
    let t = Tokens::get(ui.ctx());
    // egui's link, so screen readers hear a link with its text as the name, not plain text
    // (#2813); it underlines itself on hover and on keyboard focus. Not selectable: egui's text
    // selection gives a selectable link the role of plain text again. Set on this `ui`, not in a
    // scope, so the link still wraps with the line it closes.
    let selectable = std::mem::replace(&mut ui.style_mut().interaction.selectable_labels, false);
    let r = ui.add(egui::Link::new(text.color(t.accent_ink)));
    ui.style_mut().interaction.selectable_labels = selectable;
    r.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A [`link`] at the size of the caption it sits in.
pub fn caption_link(ui: &mut Ui, label: &str) -> Response {
    ui.scope(|ui| {
        ui.style_mut().override_font_id = Some(egui::FontId::proportional(theme::CAPTION));
        link(ui, label)
    })
    .inner
}

/// A segmented switch; the selected segment is a raised card on a sunken track. Returns the newly
/// picked index when it changes.
pub fn segmented(ui: &mut Ui, options: &[&str], selected: usize, size: ControlSize) -> Option<usize> {
    segmented_scaled(ui, options, selected, size.height(), size.text(), 1.0)
}

/// [`segmented`] at a given height and label size, with every size in it, padding too, multiplied
/// by `scale` (the macOS title bar's, which keeps its size when the app zooms).
pub fn segmented_scaled(ui: &mut Ui, options: &[&str], selected: usize, height: f32, text: f32, scale: f32) -> Option<usize> {
    let t = Tokens::get(ui.ctx());
    let (height, pad) = (height * scale, SEGMENT_INSET * scale);
    let galleys: Vec<_> = options.iter().map(|o| label_galley(ui, &tr(o), text * scale, t.text)).collect();
    let widths: Vec<f32> = galleys.iter().map(|g| g.size().x + segment_pad(text) * scale).collect();
    let total: f32 = widths.iter().sum::<f32>() + 2.0 * pad;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(total, height), Sense::hover());
    // A sunken track; the chosen segment is a lighter card on it.
    ui.painter().rect(rect, t.radius, t.canvas, Stroke::new(scale, t.card_border), egui::StrokeKind::Inside);
    // The segments. One under the pointer only brightens its words: the card is what moves.
    let mut x = rect.left() + pad;
    let mut segments = Vec::with_capacity(options.len());
    for (i, w) in widths.iter().enumerate() {
        let seg = egui::Rect::from_min_size(egui::pos2(x, rect.top() + pad), Vec2::new(*w, height - 2.0 * pad));
        let name = options.get(i).copied().unwrap_or_default();
        let resp = ui.interact(seg, ui.scope_id().with(("seg", name)), Sense::click());
        let on = i == selected;
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, tr(name)));
        segments.push((seg, resp));
        x += w;
    }
    // The row scopes its controls with push_id. Keep the same animation as the layout moves,
    // while letting rows with identical options slide independently.
    let before: f32 = widths.iter().take(selected).sum();
    let slide = |part: &str, to: f32| ui.ctx().animate_value_with_time(ui.scope_id().with(("seg-slide", part, options)), to, SLIDE);
    let (card_x, card_w) = (slide("x", before), slide("w", widths.get(selected).copied().unwrap_or_default()));
    let card = egui::Rect::from_min_size(egui::pos2(rect.left() + pad + card_x, rect.top() + pad), Vec2::new(card_w, height - 2.0 * pad));
    ui.painter().rect(card, t.radius_sm, t.field, Stroke::new(scale, t.card_border), egui::StrokeKind::Inside);
    let mut picked = None;
    for (i, ((seg, resp), g)) in segments.into_iter().zip(galleys).enumerate() {
        let on = i == selected;
        let ink = if on { t.text } else { theme::mix(t.text_dim, t.text, hover_t(ui, &resp)) };
        ui.painter().galley_with_override_text_color(seg.center() - g.size() / 2.0, g, ink);
        focus_ring(ui, &resp, seg);
        let resp = if on { resp } else { resp.on_hover_cursor(egui::CursorIcon::PointingHand) };
        if resp.clicked() && !on {
            picked = Some(i);
        }
    }
    picked
}

/// The room between the track's edge and the chosen segment's card.
const SEGMENT_INSET: f32 = 4.0;

/// How long the chosen segment's card takes to slide to another segment.
const SLIDE: f32 = 0.2;

/// The room around a segment's label, both sides together.
fn segment_pad(text: f32) -> f32 {
    text * 2.0
}

/// How wide [`segmented`] draws `options` at `size`, for a row that needs to know before drawing them.
pub fn segmented_width(ui: &Ui, options: &[&str], size: ControlSize) -> f32 {
    let t = Tokens::get(ui.ctx());
    options.iter().map(|o| label_galley(ui, &tr(o), size.text(), t.text).size().x + segment_pad(size.text())).sum::<f32>() + 2.0 * SEGMENT_INSET
}

/// A small status label on a tint.
pub fn pill(ui: &mut Ui, text: &str, fg: Color32, bg: Color32) -> Response {
    pill_sized(ui, text, fg, bg, theme::CAPTION)
}

/// The size of a pill around a label of this size, set at `text_size`.
pub fn pill_size(label: Vec2, text_size: f32) -> Vec2 {
    Vec2::new(label.x + text_size * 18.0 / 11.0, label.y + text_size * 6.0 / 11.0)
}

/// [`pill`] with a given label size, its padding scaled to match.
pub fn pill_sized(ui: &mut Ui, text: &str, fg: Color32, bg: Color32, text_size: f32) -> Response {
    let label = tr(text);
    let g = label_galley(ui, &label, text_size, fg);
    let (rect, resp) = ui.allocate_exact_size(pill_size(g.size(), text_size), Sense::hover());
    // A full pill, whatever its size.
    ui.painter().rect_filled(rect, rect.height() / 2.0, bg);
    ui.painter().galley_with_override_text_color(rect.center() - g.size() / 2.0, g, fg);
    // Painted text: say it to screen readers too.
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &label));
    resp
}

/// A status label as tall as a [`secondary`] button, with the same padding and corners, so it sits
/// level with the buttons beside it in a row. [`pill`] stays the small one for running text.
/// Takes a translated label, keeping the catalog lookup visible at the call site.
pub fn status_chip(ui: &mut Ui, label: &str, fg: Color32, bg: Color32) -> Response {
    let t = Tokens::get(ui.ctx());
    let g = label_galley(ui, label, CONTROL_TEXT, fg);
    let pad = ui.spacing().button_padding;
    let size = Vec2::new(g.size().x + pad.x * 2.0 + 6.0, control_height());
    let (rect, resp) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect_filled(rect, t.radius, bg);
    ui.painter().galley_with_override_text_color(rect.center() - g.size() / 2.0, g, fg);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, label));
    resp
}

/// The "how sure are we" badge: a coloured dot and the plain label.
pub fn confidence_badge(ui: &mut Ui, c: Option<Confidence>) -> Response {
    let col = confidence_color(c);
    let font = theme::medium(theme::CAPTION);
    let g = ui.painter().layout_no_wrap(tr(confidence_label(c)), font, col);
    let size = Vec2::new(g.size().x + 26.0, g.size().y + 7.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::hover());
    let bg = col.gamma_multiply(0.13);
    ui.painter().rect(rect, rect.height() / 2.0, bg, Stroke::new(1.0, col.gamma_multiply(0.45)), egui::StrokeKind::Inside);
    ui.painter().circle_filled(egui::pos2(rect.left() + 10.0, rect.center().y), 3.5, col);
    ui.painter().galley_with_override_text_color(egui::pos2(rect.left() + 18.0, rect.center().y - g.size().y / 2.0), g, col);
    let tip = match c {
        Some(Confidence::Observed) => "Seen it: read directly from the file, page or capture.",
        Some(Confidence::Derived) => "Worked it out: computed step by step from things we saw.",
        Some(Confidence::Inferred) => "Best guess: a reasonable reading, but not proven.",
        None => "Unknown: we couldn't establish this yet.",
    };
    resp.on_hover_text(tr(tip))
}

/// A section caption in the label style, faint.
pub fn caption(ui: &mut Ui, text: &str) {
    let t = Tokens::get(ui.ctx());
    ui.label(theme::label_text(&tr(text), theme::LABEL).color(t.text_faint));
}

/// A caption on the left and its value on the right, or the value on a line of its own when the
/// two would overlap: a right-to-left layout doesn't make room for what's already on the row.
pub fn stat_row(ui: &mut Ui, label: &str, value: &str) -> Response {
    let t = Tokens::get(ui.ctx());
    let text = RichText::new(value).font(theme::mono(theme::CODE)).color(t.text);
    let value_width =
        egui::WidgetText::from(text.clone()).into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::FontSelection::Default).size().x;
    let caption_width = label_galley(ui, &tr(label), theme::LABEL, t.text_faint).size().x;
    if caption_width + ui.spacing().item_spacing.x + value_width <= ui.available_width() {
        ui.horizontal(|ui| {
            caption(ui, label);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(text));
        })
        .response
    } else {
        ui.vertical(|ui| {
            caption(ui, label);
            ui.with_layout(egui::Layout::top_down(egui::Align::Max), |ui| ui.label(text));
        })
        .response
    }
}

/// A centred, calm empty state.
pub fn empty_state(ui: &mut Ui, icon: &str, title: &str, body: &str) {
    let t = Tokens::get(ui.ctx());
    ui.vertical_centered(|ui| {
        ui.add_space(theme::space::LG);
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::hover());
        ui.painter().circle_filled(rect.center(), 22.0, t.raised);
        icons::paint(ui, rect, icon, theme::icon::XL, t.text_faint);
        ui.add_space(theme::space::SM);
        ui.label(RichText::new(tr(title)).font(theme::medium(theme::SMALL)).color(t.text_dim));
        if !body.is_empty() {
            ui.label(RichText::new(tr(body)).color(t.text_faint).size(theme::CAPTION));
        }
        ui.add_space(theme::space::MD);
    });
}

/// A big clickable card with an icon, title and blurb (Beginner Home).
pub fn big_card(ui: &mut Ui, size: Vec2, icon: &str, title: &str, blurb: &str, badge: Option<&str>) -> Response {
    let t = Tokens::get(ui.ctx());
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let hovered = resp.hovered();
    let fill = t.card;
    let stroke = Stroke::new(1.0, if hovered { t.field_border } else { t.card_border });
    if hovered {
        ui.painter().add(egui::Shadow { offset: [0, 8], blur: 24, spread: 0, color: t.shadow }.as_shape(rect, t.r_lg()));
    }
    ui.painter().rect(rect, t.radius_lg, fill, stroke, egui::StrokeKind::Inside);
    let icon_rect = egui::Rect::from_min_size(rect.min + Vec2::new(22.0, 22.0), Vec2::splat(52.0));
    ui.painter().rect_filled(icon_rect, t.radius, t.accent_soft);
    icons::paint(ui, icon_rect, icon, theme::icon::XL, t.accent_ink);
    if let Some(b) = badge {
        let g = ui.painter().layout_no_wrap(tr(b), theme::medium(theme::TINY), t.text_dim);
        let br = egui::Rect::from_min_size(egui::pos2(rect.right() - g.size().x - 34.0, rect.top() + 22.0), g.size() + Vec2::new(16.0, 8.0));
        ui.painter().rect_filled(br, t.r_sm(), t.hover);
        ui.painter().galley_with_override_text_color(br.center() - g.size() / 2.0, g, t.text_dim);
    }
    let title_pos = egui::pos2(rect.left() + 22.0, icon_rect.bottom() + 18.0);
    // Titles wrap: the display face is wide, and translations are longer.
    let title_g = theme::heading_galley(ui.painter(), tr(title), theme::CARD, t.text, rect.width() - 44.0);
    let title_h = title_g.size().y;
    ui.painter().galley(title_pos, title_g, t.text);
    let wrap = ui.painter().layout(tr(blurb), egui::FontId::proportional(theme::SMALL), t.text_dim, rect.width() - 44.0);
    ui.painter().galley(title_pos + Vec2::new(0.0, title_h + 8.0), wrap, t.text_dim);
    focus_ring(ui, &resp, rect);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tr(title)));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A dotted underline under a hoverable glossary word.
pub fn glossary_word(ui: &mut Ui, word: &str, meaning: &str, font: egui::FontId) -> Response {
    let t = Tokens::get(ui.ctx());
    let resp = ui.add(egui::Label::new(RichText::new(word).font(font).color(t.text)).sense(Sense::hover()));
    let y = resp.rect.bottom() - 1.0;
    let mut x = resp.rect.left();
    let trimmed_right = resp.rect.right() - if word.ends_with(' ') { 4.0 } else { 0.0 };
    while x < trimmed_right {
        ui.painter().hline(x..=(x + 2.0).min(trimmed_right), y, Stroke::new(1.0, t.accent));
        x += 4.0;
    }
    resp.on_hover_ui(|ui| {
        ui.label(RichText::new(word.trim()).font(theme::semibold(theme::SMALL)));
        ui.label(tr(meaning));
    })
}

/// Draw an animation's next frame in `every` (about 15 a second is smooth enough for a spinner),
/// or once a second while the window is in the background: a build can run for an hour, and
/// redrawing the whole window 30 times a second for it costs the battery.
pub fn animate(ui: &Ui, every: std::time::Duration) {
    let focused = ui.input(|i| i.viewport().focused.unwrap_or(true));
    ui.ctx().request_repaint_after(if focused { every } else { std::time::Duration::from_secs(1) });
}

/// One frame of an animation at the usual pace.
pub const FRAME: std::time::Duration = std::time::Duration::from_millis(66);

/// A bar's indeterminate sweep at `now` (seconds): a lit quarter that runs along `bar` over its
/// track, for work that is moving but can't say how far it has got.
fn sweep(painter: &egui::Painter, bar: egui::Rect, now: f64, track: Color32, lit: Color32) {
    let radius = bar.height() / 2.0;
    painter.rect_filled(bar, radius, track);
    let seg = bar.width() * 0.25;
    let x = bar.left() - seg + (bar.width() + seg) * ((now * 0.6).fract() as f32);
    let part = egui::Rect::from_x_y_ranges(x.max(bar.left())..=(x + seg).min(bar.right()), bar.y_range());
    if part.width() > 0.0 {
        painter.rect_filled(part, radius, lit);
    }
}

/// A progress bar: filled to `fraction`, or, when that isn't known, a sweep that asks for its next
/// frame at [`animate`]'s pace. egui's animated `ProgressBar` asks to be drawn again at once, every
/// frame, like its spinner (#579), so a job of unknown length redrew the window at the display's
/// rate for as long as it ran, even in the background.
#[must_use = "put it in a ui with `ui.add(widget);`"]
pub struct ProgressBar {
    fraction: Option<f32>,
    size: Vec2,
    color: Option<Color32>,
}

impl ProgressBar {
    /// `fraction` from 0 to 1, or `None` when how far the work has got isn't known.
    pub fn new(fraction: Option<f32>) -> Self {
        Self { fraction, size: Vec2::new(160.0, 8.0), color: None }
    }

    pub fn size(mut self, size: Vec2) -> Self {
        self.size = size;
        self
    }

    pub fn color(mut self, color: Color32) -> Self {
        self.color = Some(color);
        self
    }
}

impl egui::Widget for ProgressBar {
    fn ui(self, ui: &mut Ui) -> Response {
        let (rect, response) = ui.allocate_exact_size(self.size, Sense::hover());
        let fraction = self.fraction.filter(|f| f.is_finite()).map(|f| f.clamp(0.0, 1.0));
        response.widget_info(|| {
            let mut info = egui::WidgetInfo::new(egui::Role::ProgressIndicator);
            info.value = fraction.map(|f| f64::from(f) * 100.0);
            info
        });
        if ui.is_rect_visible(rect) {
            let track = ui.visuals().extreme_bg_color;
            let color = self.color.unwrap_or_else(|| ui.visuals().selection.bg_fill);
            match fraction {
                Some(f) => {
                    let radius = rect.height() / 2.0;
                    ui.painter().rect_filled(rect, radius, track);
                    let fill = egui::Rect::from_min_size(rect.min, Vec2::new(rect.width() * f, rect.height()));
                    if fill.width() > 0.0 {
                        ui.painter().rect_filled(fill, radius, color);
                    }
                }
                None => {
                    sweep(ui.painter(), rect, ui.input(|i| i.time), track, color);
                    animate(ui, FRAME);
                }
            }
        }
        response
    }
}

/// A spinning arc for "working", drawn like egui's own `Spinner` but asking for its next frame at
/// [`animate`]'s pace. egui's asks to be drawn again at once, every frame, for as long as it's on
/// screen: a build or a page capture can run for an hour, and redrawing the whole window at the
/// display's rate for it kept a CPU core (or, drawing in software, all of them) busy (#579).
#[must_use = "put it in a ui with `ui.add(widget);`"]
#[derive(Default)]
pub struct Spinner {
    size: Option<f32>,
    color: Option<Color32>,
    fraction: Option<f32>,
}

impl Spinner {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn size(mut self, size: f32) -> Self {
        self.size = Some(size);
        self
    }

    pub fn color(mut self, color: Color32) -> Self {
        self.color = Some(color);
        self
    }

    /// How far it has got, 0 to 1: a still ring filled that far, clockwise from the top, as
    /// [`ProgressBar`] does along a line.
    pub fn fraction(mut self, fraction: f32) -> Self {
        self.fraction = Some(fraction);
        self
    }
}

impl egui::Widget for Spinner {
    fn ui(self, ui: &mut Ui) -> Response {
        let size = self.size.unwrap_or_else(|| ui.style().spacing.interact_size.y);
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
        let fraction = self.fraction.filter(|f| f.is_finite()).map(|f| f.clamp(0.0, 1.0));
        response.widget_info(|| {
            let mut info = egui::WidgetInfo::new(egui::Role::ProgressIndicator);
            info.value = fraction.map(|f| f64::from(f) * 100.0);
            info
        });
        if let Some(f) = fraction {
            if ui.is_rect_visible(rect) {
                let color = self.color.unwrap_or_else(|| ui.visuals().selection.bg_fill);
                let radius = (rect.height().min(rect.width()) / 2.0) - 2.0;
                ui.painter().circle_stroke(rect.center(), radius, Stroke::new(3.0, ui.visuals().extreme_bg_color));
                if f > 0.0 {
                    let turn = std::f32::consts::TAU * f;
                    let points = (0..=64).map(|i| rect.center() + radius * Vec2::angled(turn * i as f32 / 64.0 - std::f32::consts::FRAC_PI_2)).collect();
                    ui.painter().add(egui::Shape::line(points, Stroke::new(3.0, color)));
                }
            }
        } else if ui.is_rect_visible(rect) {
            let color = self.color.unwrap_or_else(|| ui.visuals().strong_text_color());
            let radius = (rect.height().min(rect.width()) / 2.0) - 2.0;
            let n_points = (radius.round() as u32).clamp(8, 128);
            let time = ui.input(|i| i.time);
            let start = time * std::f64::consts::TAU;
            let end = start + 240f64.to_radians() * time.sin();
            let points: Vec<egui::Pos2> = (0..n_points)
                .map(|i| {
                    let angle = start + (end - start) * (i as f64 / n_points as f64);
                    let (sin, cos) = angle.sin_cos();
                    rect.center() + radius * egui::vec2(cos as f32, sin as f32)
                })
                .collect();
            ui.painter().add(egui::Shape::line(points, Stroke::new(3.0, color)));
            animate(ui, FRAME);
        }
        response
    }
}

/// A spinner-ish dot row for "thinking".
pub fn thinking(ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    let time = ui.input(|i| i.time);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(36.0, 14.0), Sense::hover());
    for i in 0..3 {
        let phase = ((time * 3.0 - i as f64 * 0.5).sin() * 0.5 + 0.5) as f32;
        let c = t.accent.gamma_multiply(0.35 + 0.65 * phase);
        ui.painter().circle_filled(egui::pos2(rect.left() + 6.0 + i as f32 * 12.0, rect.center().y), 3.5, c);
    }
    animate(ui, FRAME);
}

/// How long a run may say nothing before the note points it out.
const QUIET_NOTE_AFTER: std::time::Duration = std::time::Duration::from_secs(60);

fn wait_note(secs: u64, quiet: Option<std::time::Duration>) -> Option<String> {
    match quiet {
        Some(q) if q >= QUIET_NOTE_AFTER => Some(crate::i18n::trf(
            "Nothing new for {time}. Long steps can be quiet; if it stays like this, press Pause.",
            &[("time", &crate::usage::duration_words(q))],
        )),
        Some(_) => None,
        None => match secs {
            0..20 => None,
            20..90 => Some(tr("Still working. Bigger jobs can take a few minutes.")),
            _ => Some(tr("This is a big one. You can leave this open and come back later.")),
        },
    }
}

/// "Still working" for waits longer than a moment: a spinning arc, what's happening, how long
/// it has taken, and a calm note once it runs long (so a quiet wait never looks stuck).
/// `title` is translated here; `detail` arrives already in the user's words.
pub fn working(ui: &mut Ui, title: &str, detail: Option<&str>) {
    working_since(ui, title, detail, None, None);
}

/// [`working`] with its clock from `began` (a build's start), so it doesn't restart each time the
/// row comes back; without it, from when the row was last shown.
///
/// `quiet` is how long since the work last had anything to say, when that's known: then the note
/// says so plainly, because a calm note can't tell a long step from one that has stopped.
pub fn working_since(ui: &mut Ui, title: &str, detail: Option<&str>, began: Option<std::time::Instant>, quiet: Option<std::time::Duration>) {
    let t = Tokens::get(ui.ctx());
    let now = ui.input(|i| i.time);
    // The clock restarts when the row wasn't on screen a moment ago.
    let id = ui.scope_id().with("working-since");
    let (since, seen) = ui.data(|d| d.get_temp::<(f64, f64)>(id)).unwrap_or((now, now));
    let since = if now - seen > 1.0 { now } else { since };
    ui.data_mut(|d| d.insert_temp(id, (since, now)));
    let secs = began.map_or((now - since) as u64, |b| b.elapsed().as_secs());
    let note = wait_note(secs, quiet);
    let sub = [detail.map(str::to_string), note].into_iter().flatten().collect::<Vec<_>>().join("  ·  ");
    let clock = RichText::new(crate::usage::duration_words(std::time::Duration::from_secs(secs))).font(theme::mono(theme::CODE)).color(t.text_faint);
    // The words wrap before the clock, never under it: a right-to-left layout doesn't make room
    // for what's already on the row.
    let clock_width =
        egui::WidgetText::from(clock.clone()).into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::FontSelection::Default).size().x;
    card(&t).inner_margin(theme::pad::ROW).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::hover());
            let (c, radius) = (r.center(), 9.0);
            ui.painter().circle_stroke(c, radius, Stroke::new(2.5, t.separator));
            let start = (now * 4.0) as f32;
            let sweep = std::f32::consts::PI * (0.9 + 0.5 * (now * 1.7).sin() as f32);
            let arc = (0..=20).map(|i| c + radius * Vec2::angled(start + sweep * i as f32 / 20.0)).collect();
            ui.painter().add(egui::Shape::line(arc, Stroke::new(2.5, t.accent)));
            ui.add_space(theme::space::XS);
            ui.vertical(|ui| {
                ui.set_max_width((ui.available_width() - clock_width - ui.spacing().item_spacing.x).max(0.0));
                ui.label(RichText::new(tr(title)).font(theme::semibold(theme::BODY)).color(t.text));
                if !sub.is_empty() {
                    ui.add(egui::Label::new(RichText::new(sub).color(t.text_dim).size(theme::SMALL).line_height(Some(theme::leading(theme::SMALL)))).wrap());
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(clock);
            });
        });
        // An indeterminate sweep along the bottom: movement even when nothing new has arrived.
        ui.add_space(theme::space::MD);
        let (bar, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 2.0), Sense::hover());
        sweep(ui.painter(), bar, now, t.separator, t.accent);
    });
    animate(ui, FRAME);
}

/// The button that opens a failure's log; hovering shows where the log is. True when clicked.
pub fn open_log_button(ui: &mut Ui, path: &std::path::Path) -> bool {
    ui.add_space(theme::space::SM);
    secondary(ui, None, "Open log").on_hover_text(path.display().to_string()).clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #2488: a right-click on a text box offers Paste, which gives the box its focus and asks the
    /// window for the clipboard's text; a right-click elsewhere offers nothing.
    #[test]
    fn a_right_click_on_a_text_box_offers_paste() {
        use egui_kittest::kittest::Queryable;
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(400.0, 300.0)).build_ui_state(
            |ui, text: &mut String| {
                ui.label("Not a box");
                ui.add(egui::TextEdit::singleline(text).id(egui::Id::unique("key")).hint_text("Key"));
                text_box_menu(ui.ctx());
            },
            String::new(),
        );
        h.run();
        h.get_by_label("Not a box").click_secondary();
        h.run();
        assert!(h.query_by_label("Paste").is_none(), "only a text box has the menu");
        h.get_by_role(egui::accesskit::Role::TextInput).click_secondary();
        h.run();
        h.get_by_label("Paste").click();
        let mut asked = false;
        for _ in 0..3 {
            h.step();
            asked |= h.output().viewport_output.values().any(|v| v.commands.contains(&egui::ViewportCommand::RequestPaste));
        }
        assert!(asked, "the window is asked for the clipboard's text");
        assert!(h.ctx.memory(|m| m.has_focus(egui::Id::unique("key"))), "the box has the focus the paste goes to");
        assert!(h.query_by_label("Paste").is_none(), "the menu closes");
    }

    /// #2488: the right press moves the cursor, so the menu keeps the selection made before it;
    /// a password field's text is never cut or copied.
    #[test]
    fn the_text_box_menu_copies_the_selection_and_never_a_password() {
        use egui_kittest::kittest::Queryable;
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(400.0, 300.0)).build_ui_state(
            |ui, (text, secret): &mut (String, String)| {
                ui.add(egui::TextEdit::singleline(text).id(egui::Id::unique("text")).hint_text("Text"));
                ui.add(egui::TextEdit::singleline(secret).id(egui::Id::unique("secret")).hint_text("Secret").password(true));
                text_box_menu(ui.ctx());
            },
            ("hello world".to_string(), "sk-secret".to_string()),
        );
        h.run();
        let select_all = |h: &mut egui_kittest::Harness<'_, (String, String)>, id: &str| {
            let id = egui::Id::unique(id);
            h.ctx.memory_mut(|m| m.request_focus(id));
            h.run();
            let mut state = egui::text_edit::TextEditState::load(&h.ctx, id).unwrap();
            state.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(5))));
            state.store(&h.ctx, id);
            h.run();
        };
        select_all(&mut h, "text");
        h.get_all_by_role(egui::accesskit::Role::TextInput).next().unwrap().click_secondary();
        h.run();
        h.get_by_label("Copy").click();
        let mut asked = false;
        for _ in 0..3 {
            h.step();
            asked |= h.output().viewport_output.values().any(|v| v.commands.contains(&egui::ViewportCommand::RequestCopy));
        }
        assert!(asked, "Copy asks the window to copy");
        let range = egui::text_edit::TextEditState::load(&h.ctx, egui::Id::unique("text")).and_then(|s| s.cursor.char_range()).unwrap();
        assert!(!range.is_empty(), "the selection made before the right-click is what's copied");

        select_all(&mut h, "secret");
        h.get_by_role(egui::accesskit::Role::PasswordInput).click_secondary();
        h.run();
        assert!(h.query_by_label("Paste").is_some());
        assert!(h.query_by_label("Cut").is_none() && h.query_by_label("Copy").is_none(), "a password is never cut or copied");
    }
    use std::time::Duration;

    /// The wait before the next frame a settled screen drawn by `add` asks for.
    fn wait_after(focused: bool, add: &dyn Fn(&mut Ui)) -> Duration {
        let ctx = egui::Context::default();
        let mut raw = egui::RawInput::default();
        raw.viewports.entry(egui::ViewportId::ROOT).or_default().focused = Some(focused);
        // The first frames always ask for another (layout settles); look at a settled one.
        let mut out = egui::FullOutput::default();
        for _ in 0..4 {
            out = ctx.run_ui(raw.clone(), |ui| add(ui));
            out.textures_delta.clear();
        }
        out.viewport_output.get(&egui::ViewportId::ROOT).map(|v| v.repaint_delay).unwrap_or_default()
    }

    /// A wait asked for with `request_repaint_after(every)`: egui takes the frame it expects to
    /// spend drawing (`predicted_dt`, a 60th of a second here) off it.
    fn paced(wait: Duration, every: Duration) -> bool {
        wait <= every && wait + Duration::from_millis(17) >= every
    }

    #[test]
    fn identical_switches_draw_their_own_selected_cards() {
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            for (row, selected) in [0, 2].into_iter().enumerate() {
                ui.push_id(row, |ui| {
                    segmented(ui, &["Allow", "Ask", "Refuse"], selected, ControlSize::Small);
                });
            }
        });
        output.textures_delta.clear();
        let field = Tokens::get(&ctx).field;
        let cards: Vec<_> = output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::Rect(r) if r.fill == field => Some(r.rect),
                _ => None,
            })
            .collect();
        let [first, second] = cards.as_slice() else { panic!("expected two selection cards, got {cards:?}") };
        assert!(first.right() < second.left(), "each card should sit on its own choice: {cards:?}");
    }

    /// #579: egui's `Spinner` asks to be redrawn at once, every frame, for as long as it shows;
    /// ours waits for the animation's own pace, so an hour-long build isn't drawn at the display's
    /// rate. Both are drawn here for comparison.
    #[test]
    fn a_spinner_on_screen_does_not_ask_for_a_frame_at_once() {
        let egui_spinner = wait_after(true, &|ui| {
            ui.add(egui::Spinner::new());
        });
        assert!(egui_spinner < Duration::from_millis(10), "egui's own asks for the next frame at once: {egui_spinner:?}");
        let ours = wait_after(true, &|ui| {
            ui.add(Spinner::new().size(theme::icon::MD));
        });
        assert!(paced(ours, FRAME), "ours waits for the animation's pace: {ours:?}");
        let background = wait_after(false, &|ui| drop(ui.add(Spinner::new())));
        assert!(paced(background, Duration::from_secs(1)), "once a second in the background: {background:?}");
    }

    /// egui's animated `ProgressBar` asks for a frame at once, every frame, like its spinner; ours
    /// sweeps at the animation's pace, and a bar that knows its fraction asks for nothing.
    #[test]
    fn a_progress_bar_on_screen_does_not_ask_for_a_frame_at_once() {
        let egui_bar = wait_after(true, &|ui| drop(ui.add(egui::ProgressBar::new(0.0).animate(true))));
        assert!(egui_bar < Duration::from_millis(10), "egui's own asks for the next frame at once: {egui_bar:?}");
        let sweeping = wait_after(true, &|ui| drop(ui.add(ProgressBar::new(None))));
        assert!(paced(sweeping, FRAME), "an unknown fraction sweeps at the animation's pace: {sweeping:?}");
        let background = wait_after(false, &|ui| drop(ui.add(ProgressBar::new(None))));
        assert!(paced(background, Duration::from_secs(1)), "once a second in the background: {background:?}");
        let nan = wait_after(true, &|ui| drop(ui.add(ProgressBar::new(Some(f32::NAN)))));
        assert!(paced(nan, FRAME), "a fraction that is no number is unknown, so it sweeps: {nan:?}");
        for f in [Some(0.4), Some(7.0), Some(-1.0)] {
            assert_eq!(wait_after(true, &|ui| drop(ui.add(ProgressBar::new(f)))), Duration::MAX, "a known fraction ({f:?}) doesn't animate");
        }
    }

    /// #579: every screen uses our spinner and progress bar; egui's own would bring the
    /// redraw-every-frame back.
    #[test]
    fn no_screen_uses_eguis_own_spinner_or_progress_bar() {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut used = Vec::new();
        for entry in std::fs::read_dir(&src).unwrap().flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|e| e == "rs") && path.file_name().is_some_and(|n| n != "widgets.rs") {
                let text = std::fs::read_to_string(&path).unwrap();
                // `ui.spinner()` is egui's own spinner too, by another name.
                let egui_own = |l: &str| l.contains("egui::Spinner") || l.contains(".spinner()") || l.contains("egui::ProgressBar");
                if text.lines().any(|l| !l.trim_start().starts_with("//") && egui_own(l)) {
                    used.push(path.file_name().unwrap().to_string_lossy().into_owned());
                }
            }
        }
        assert!(used.is_empty(), "use `widgets::Spinner` and `widgets::ProgressBar`, which don't ask for a frame every frame: {used:?}");
    }

    #[test]
    fn the_wait_note_says_when_nothing_is_happening() {
        let quiet = wait_note(4000, Some(Duration::from_secs(150))).unwrap();
        assert!(quiet.contains("Nothing new for") && !quiet.contains("big one"), "{quiet}");
        assert_eq!(wait_note(4000, Some(Duration::from_secs(5))), None, "it's visibly moving: nothing to add");
        assert!(wait_note(4000, None).unwrap().contains("big one"), "without news to go on, the old note");
    }

    /// The working card's clock keeps its own space: the words wrap before it instead of running
    /// under it, the way `stat_row`'s value does.
    #[test]
    fn the_works_clock_never_paints_over_the_words() {
        use egui_kittest::{Harness, kittest::Queryable};
        let began = std::time::Instant::now() - Duration::from_secs(42);
        let mut h = Harness::new_ui_state(
            move |ui, first: &mut bool| {
                crate::theme::install_fonts(ui.ctx());
                // Installed fonts become active at the next pass, and the card's title is set in
                // the "semibold" family: draw it once they are.
                if std::mem::replace(first, false) {
                    ui.ctx().request_repaint();
                    return;
                }
                ui.set_width(300.0);
                working_since(ui, "Working on it", Some("Now: Running a long command (42s)  ·  12 actions done so far"), Some(began), None);
            },
            true,
        );
        h.run_steps(3);
        let clock = h.get_by_label("42s").rect();
        let words = h.get_by_label_contains("Now: Running a long command").rect();
        assert!(!clock.intersects(words), "the clock paints over the words: {clock:?} vs {words:?}");
        assert!(clock.left() > words.right(), "the clock sits beside the words: {clock:?} vs {words:?}");
    }
}
