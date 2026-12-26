use crate::ui::text_input;
use iced::advanced::text::Paragraph as _;
use iced::widget::{
    Space, button, column, container, image, mouse_area, row, scrollable, stack, svg, text,
};
use iced::{Center, Color, ContentFit, Element, Fill, FillPortion, Font, Size, border, mouse};

use crate::grid_motion::{CardText, GridLayout};
use crate::language::tr;
use crate::library::Card;
use crate::library_actions::{Event, Flag};
use crate::slot::SlotId;
use crate::theme::Palette;
use crate::ui::{self, ScrollStyle, secondary_button};
use crate::wheel;
use crate::{App, Message, SCROLL_ID, SEARCH_ID, WHEEL_STEP_SCALE};
use wineo_core::capabilities::Feature;

/// The close prompt once a quit has waited out its deadline on a notes save.
pub(crate) fn notes_still_saving() -> String {
    tr!("close-notes-still-saving")
}

/// The bottom notes' and action bar's distance from the window's edges.
pub(crate) const NOTES_MARGIN: f32 = 16.0;
pub(crate) const ACTION_MENU_WIDTH: f32 = 248.0;
const ACTION_MENU_MAX_HEIGHT: f32 = 600.0;
pub(crate) const ACTION_MENU_MARGIN: f32 = 8.0;
pub(crate) const ACTION_MENU_PADDING: f32 = 12.0;
pub(crate) const ACTION_MENU_SPACING: f32 = 4.0;
pub(crate) const ACTION_MENU_HEADER_HEIGHT: f32 = 20.0;
/// A menu's separator: its 1 px line, which is all `ui::separator` takes up.
pub(crate) const ACTION_MENU_DIVIDER: f32 = 1.0;
const INSTALL_BAR_HEIGHT: f32 = 4.0;
const CARD_TITLE_SIZE: f32 = 14.0;
const CARD_SPACING: f32 = 4.0;
/// The identifier line and the state and playtime row.
const CARD_CONTEXT_SIZE: f32 = 12.0;
const CARD_DOT: f32 = 8.0;
const CARD_META_SPACING: f32 = 8.0;
pub(crate) const GOG_PILL_SIZE: f32 = 11.0;
/// The poster's corner layers sit this far from the art's edges.
const CORNER_PADDING: f32 = 8.0;
/// Room the top-left corner leaves for the marks' column on the right:
/// its margin, a mark, and the gap the chip and pill keep.
const MARKS_ROOM: f32 = CORNER_PADDING + crate::library_actions::MARK_SIZE + 4.0;
const GOG_PILL_PADDING: f32 = 2.0;
pub(crate) const GOG_PILL_RADIUS: f32 = 8.0;
pub(crate) const GOG_PILL_SIDE: f32 = 8.0;
const GOG_BADGE_ICON: f32 = 14.0;
/// The poster-only title's margin from the art's edges.
const OVERLAY_PADDING: f32 = 8.0;
/// How far the overlay's gradient fades in above the title.
const OVERLAY_FADE: f32 = 24.0;
/// The gradient's darkness where the title starts and at the bottom edge.
const OVERLAY_SHADE: f32 = 0.75;
const OVERLAY_SHADE_BOTTOM: f32 = 0.85;
/// A hidden or uninstalled card's overlay title: white at this opacity.
const OVERLAY_MUTED: f32 = 0.6;
/// Room the title leaves on the right for the Steam mark: the mark and its
/// margin, and a small gap.
const STEAM_MARK_ROOM: f32 = 8.0 + 20.0 + 4.0;
/// Room the title leaves on the left for a hidden card's eye: its margin,
/// the mark, and the same small gap.
const EYE_MARK_ROOM: f32 = CORNER_PADDING + crate::library_actions::MARK_SIZE + 4.0;
pub(crate) const ADD_ID: &str = "library-add";
/// The search box's width, which a narrow window shrinks down to the minimum.
pub(crate) const SEARCH_WIDTH: f32 = 320.0;
pub(crate) const SEARCH_MIN_WIDTH: f32 = 160.0;

/// The identifier shows as muted context only when a title replaces it.
pub(crate) fn shows_identifier(card: &Card) -> bool {
    card.name != card.display_title
}

/// A card's laid out height, from the same sizes `App::card` builds it with,
/// so lazy art loading can follow the grid's real row geometry.
pub(crate) fn card_height(card: &Card, layout: GridLayout) -> f32 {
    let line = context_line();
    let text = layout.text();
    if text == CardText::PosterOnly {
        return layout.poster_height();
    }
    // Summed in the column's order, so the float rounding matches too.
    let mut height =
        layout.poster_height() + CARD_SPACING + crate::tile_title::two_line_height(CARD_TITLE_SIZE);
    if text == CardText::Title {
        return height;
    }
    if shows_identifier(card) {
        height += CARD_SPACING;
        height += line;
    }
    height += CARD_SPACING;
    height + meta_height(card, layout)
}

/// The identifier line's height.
pub(crate) fn context_line() -> f32 {
    iced::widget::text::LineHeight::default()
        .to_absolute(CARD_CONTEXT_SIZE.into())
        .0
}

/// The state and playtime row's height. Its labels wrap when they outgrow
/// the card, and a row hands each child whatever width the ones before it
/// left, so this measures them in that order.
fn meta_height(card: &Card, layout: GridLayout) -> f32 {
    let mut available = layout.card_width() - 2.0 * CARD_META_SPACING - CARD_DOT;
    let mut height = CARD_DOT;
    for label in [card.state_word(), card.playtime()] {
        let size =
            crate::tile_title::wrapped_size(&label, available, CARD_CONTEXT_SIZE, Font::DEFAULT);
        available -= size.width;
        height = height.max(size.height);
    }
    height
}

/// Where a card's identifier and state row are built.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Details {
    /// In the card's own column, for tests that look at a card whole. The
    /// grid draws every card's details apart.
    #[cfg(test)]
    Inline,
    /// Apart, for the grid to draw in a band under the card's title. The
    /// card keeps their room.
    Apart,
}

/// The identifier, when shown, and the state and playtime row, at the
/// card's width. The row wraps unless `wrap` is off.
fn card_details<'a>(
    card: &'a Card,
    layout: GridLayout,
    palette: Palette,
    caption: f32,
    wrap: bool,
) -> Vec<Element<'a, Message>> {
    let wrapping = if wrap {
        iced::widget::text::Wrapping::default()
    } else {
        iced::widget::text::Wrapping::None
    };
    let dot_color = card.dot(palette).scale_alpha(caption);
    let meta = row![
        container(Space::new())
            .width(CARD_DOT)
            .height(CARD_DOT)
            .style(move |_| container::Style::default()
                .background(dot_color)
                .border(border::rounded(4))),
        text(card.state_word())
            .size(CARD_CONTEXT_SIZE)
            .color(palette.muted.scale_alpha(caption))
            .wrapping(wrapping),
        text(card.playtime())
            .size(CARD_CONTEXT_SIZE)
            .color(palette.muted.scale_alpha(caption))
            .wrapping(wrapping),
    ]
    .spacing(CARD_META_SPACING)
    .align_y(Center);
    let mut details = Vec::with_capacity(2);
    if shows_identifier(card) {
        details.push(
            text(truncate_name(&card.name, layout.card_width()))
                .size(CARD_CONTEXT_SIZE)
                .color(palette.muted.scale_alpha(caption))
                .wrapping(iced::widget::text::Wrapping::None)
                .into(),
        );
    }
    details.push(meta.into());
    details
}

impl App {
    pub(crate) fn grid(&self) -> Element<'_, Message> {
        let layout = self.grid_layout();
        let progress = self.details_progress();
        let places = self.grid_places();
        let filtered = self.slot_cards(&places);
        let scene = (!self.collapse.idle()).then(|| crate::grid_motion::Scene {
            collapse: &self.collapse,
            posters: filtered
                .iter()
                .enumerate()
                .map(|(index, card)| {
                    self.collapse
                        .fell(index)
                        .then(|| self.loose_poster(card))
                        .flatten()
                })
                .collect(),
            on_press: self.collapse.restorable().then_some(Message::Rebuild),
        });
        let list = self.layout == crate::grid_motion::ViewLayout::List;
        let row_width = self.slot_width();
        let row_columns = self.list_columns();
        let cards = filtered
            .into_iter()
            .zip(&places.ids)
            .map(|(card, id)| {
                let opacity = self.grid_motion.opacity(id);
                if list {
                    return crate::grid_motion::GridCard {
                        id: id.clone(),
                        card: self.row_drawn(id, card, opacity, row_width, row_columns),
                        details: None,
                    };
                }
                crate::grid_motion::GridCard {
                    id: id.clone(),
                    card: self.card_drawn(id, card, opacity, layout, Details::Apart),
                    details: self.details_apart(card, opacity, layout, progress),
                }
            })
            .collect();
        // Only the leaving cards near the view are worth building every
        // frame; the held height already covers the rest.
        let (top, bottom) = (
            self.scroll_offset - self.viewport_height,
            self.scroll_offset + 2.0 * self.viewport_height,
        );
        let by_name: std::collections::HashMap<&str, &Card> =
            if self.grid_motion.leaving().is_empty() {
                Default::default()
            } else {
                self.cards
                    .iter()
                    .map(|card| (card.name.as_str(), card))
                    .collect()
            };
        let leaving = self
            .grid_motion
            .leaving()
            .iter()
            .filter(|leaving| {
                leaving.bounds.y <= bottom && leaving.bounds.y + leaving.bounds.height >= top
            })
            .filter_map(|leaving| {
                let card = by_name.get(leaving.id.name())?;
                // A layout switch snaps, ending every fade, so what leaves
                // left from the layout shown. A leaving row fits its own
                // width rather than holding a drag's columns.
                if list {
                    return Some(crate::grid_motion::Outgoing {
                        id: leaving.id.clone(),
                        bounds: leaving.bounds,
                        card: self.row_leaving(
                            &leaving.id,
                            card,
                            leaving.opacity,
                            leaving.bounds.width,
                            crate::list_view::columns(leaving.bounds.width, &self.list_widths),
                        ),
                        details: None,
                    });
                }
                Some(crate::grid_motion::Outgoing {
                    id: leaving.id.clone(),
                    bounds: leaving.bounds,
                    card: self.card_drawn(
                        &leaving.id,
                        card,
                        leaving.opacity,
                        leaving.layout,
                        Details::Apart,
                    ),
                    details: self.details_apart(card, leaving.opacity, leaving.layout, progress),
                })
            })
            .collect();
        let headers = crate::grid_motion::Headers {
            shown: places
                .headers
                .iter()
                .map(|place| crate::grid_motion::GridHeader {
                    key: place.header.key.clone(),
                    element: self.section_header(
                        &place.header,
                        self.grid_motion.header_opacity(&place.header.key),
                        true,
                    ),
                })
                .collect(),
            breaks: places.headers.iter().map(|place| place.header.at).collect(),
            leaving: self
                .grid_motion
                .leaving_headers()
                .iter()
                .filter(|leaving| {
                    leaving.bounds.y <= bottom && leaving.bounds.y + leaving.bounds.height >= top
                })
                .map(|leaving| crate::grid_motion::OutgoingHeader {
                    key: leaving.header.key.clone(),
                    bounds: leaving.bounds,
                    element: self.section_header(&leaving.header, leaving.opacity, false),
                })
                .collect(),
        };
        crate::grid_motion::sectioned(
            cards,
            leaving,
            headers,
            &self.grid_motion,
            self.panel_open,
            scene,
            self.grid_layout(),
            self.layout,
            self.details_drift(progress),
        )
    }
    /// The details the grid draws under `card`'s title at the details
    /// `progress`: with full text, and on the way out until they've faded.
    fn details_apart<'a>(
        &'a self,
        card: &'a Card,
        opacity: f32,
        layout: GridLayout,
        progress: f32,
    ) -> Option<crate::grid_motion::CardDetails<'a, Message>> {
        match layout.text() {
            CardText::Full => {}
            CardText::Title if progress > 0.0 => {}
            _ => return None,
        }
        let alpha = self.collapse.alpha() * opacity;
        // Apart from the title, which keeps the card's own strength.
        let caption = self.collapse.caption_alpha() * opacity * progress;
        // One line while fading, since the row is built at each frame's
        // zoom and would rewrap mid-crossing; the band clips it at the
        // card's edge. The card's spacer keeps the wrapped height.
        let wrap = !self.details_fade.active();
        let details = card_details(card, layout, self.palette.faded(alpha), caption, wrap);
        Some(crate::grid_motion::CardDetails {
            element: iced::widget::Column::with_children(details)
                .spacing(CARD_SPACING)
                .width(layout.card_width())
                .into(),
            top: layout.poster_height()
                + CARD_SPACING
                + crate::tile_title::two_line_height(CARD_TITLE_SIZE)
                + CARD_SPACING,
        })
    }
    /// The poster a collapsed card shows on its own, or a plain surface
    /// when it has no art.
    fn loose_poster(&self, card: &Card) -> Option<(iced::widget::image::Handle, f32)> {
        let placeholder = self.collapse.placeholder()?;
        let dimmed = card.not_installed();
        let art = card.art.as_ref().and_then(|art| {
            self.images
                .shown(&(art.clone(), crate::artwork::Kind::Grid), dimmed)
        });
        let opacity = if dimmed {
            crate::panel::DIMMED_OPACITY
        } else {
            1.0
        };
        Some((art.unwrap_or(placeholder).clone(), opacity))
    }
    /// `card` in the flat library's slot.
    #[cfg(test)]
    pub(crate) fn card<'a>(&'a self, card: &'a Card) -> Element<'a, Message> {
        let slot = crate::slot::SlotId::from(card.name.as_str());
        self.card_drawn(&slot, card, 1.0, self.grid_layout(), Details::Inline)
    }

    /// A card drawn in `slot` at `opacity` and `layout`, as it fades in or
    /// out of the grid.
    pub(crate) fn card_drawn<'a>(
        &'a self,
        slot: &SlotId,
        card: &'a Card,
        opacity: f32,
        layout: GridLayout,
        details: Details,
    ) -> Element<'a, Message> {
        let alpha = self.collapse.alpha() * opacity;
        let caption = self.collapse.caption_alpha() * opacity;
        let palette = self.palette.faded(alpha);
        let hovered = self.hovered.as_ref() == Some(slot);
        // Every copy of the selected game shows the selection.
        let selected = self.selected.as_ref() == Some(&card.name);
        let (star, shade) = self.hover_fades.progress(slot, hovered, selected);
        let glow = self
            .hover_fades
            .glow(slot, self.glowing_star() == Some(slot));
        let dimmed = card.not_installed();
        let art = card.art.as_ref().and_then(|art| {
            self.images
                .shown(&(art.clone(), crate::artwork::Kind::Grid), dimmed)
        });
        // A hidden card fades without the grayscale, which stays the sign of
        // a game that isn't installed.
        let faded = dimmed || card.hidden;
        let text_mode = layout.text();
        // In poster-only, art that's still loading or failed to decode
        // leaves its tile blank and shows the title over it like the art
        // will, so the title doesn't vanish when the art arrives.
        let tile_title = text_mode != CardText::PosterOnly || card.art.is_none();
        let overlay = text_mode == CardText::PosterOnly && card.art.is_some() && shade > 0.0;
        let poster: Element<'_, Message> = match art {
            Some(handle) => image(handle.clone())
                .width(Fill)
                .height(Fill)
                .content_fit(ContentFit::Cover)
                .border_radius(4)
                .opacity(
                    alpha
                        * if faded {
                            crate::panel::DIMMED_OPACITY
                        } else if hovered {
                            0.85_f32
                        } else {
                            1.0_f32
                        },
                )
                .into(),
            None => container(if tile_title {
                Element::from(
                    text(&card.display_title)
                        .size(layout.tile_title_size())
                        .color(palette.muted)
                        .center(),
                )
            } else {
                Space::new().into()
            })
            .width(Fill)
            .height(Fill)
            .padding(12)
            .center(Fill)
            .style(move |_| {
                container::Style::default().background(palette.surface.scale_alpha(if faded {
                    crate::panel::DIMMED_OPACITY
                } else if hovered {
                    0.85
                } else {
                    1.0
                }))
            })
            .into(),
        };
        let title_font = crate::fonts::semibold();
        let steam_mark = card.kind == Some(crate::library::CardKind::Proxied);
        // Marks belong to the game, so every copy shows them.
        let marked = self.marked.contains(slot.name());
        let mut layers = stack![poster];
        // Under the title and corner layers, so their meaning shows through.
        if marked {
            layers = layers.push(crate::multi_select::wash(self.palette, alpha));
        }
        if overlay {
            layers = layers.push(title_overlay(
                &card.display_title,
                layout,
                steam_mark,
                card.hidden,
                // Muted when faded, like the title under the poster, but in
                // white so it reads on the dark gradient in both themes.
                Color::WHITE.scale_alpha(alpha * shade * if faded { OVERLAY_MUTED } else { 1.0 }),
                alpha * shade,
            ));
        }
        if steam_mark {
            let mark = svg(svg::Handle::from_memory(include_bytes!(
                "../assets/steam.svg"
            )))
            .width(20)
            .height(20)
            .opacity(
                alpha
                    * if faded {
                        crate::panel::DIMMED_OPACITY
                    } else {
                        1.0_f32
                    },
            );
            layers = layers.push(
                container(mark)
                    .width(Fill)
                    .height(Fill)
                    .align_right(Fill)
                    .align_bottom(Fill)
                    .padding(8),
            );
        }
        let chip = (text_mode.chip() && !card.idle())
            .then(|| crate::library_actions::status_chip(card.dot(palette), alpha));
        // The marks draw above the corner, so it keeps clear of their
        // column on every card, even with no mark showing, and nothing
        // shifts when the hover star appears. A pill squeezed by them wraps
        // between words and clips rather than spill under a mark.
        //
        // A marked card's check takes the corner first, then the chip and
        // the pill follow it, so each one that shows pushes the next right.
        let step = crate::library_actions::MARK_SIZE + 4.0;
        let ahead = [marked, chip.is_some()]
            .into_iter()
            .filter(|shown| *shown)
            .count() as f32
            * step;
        let room = layout.art_frame().width - CORNER_PADDING - MARKS_ROOM - ahead;
        let gog = self.store_badge(card).map(|badge| {
            let color = badge.color(palette);
            let ink = ui::accent_ink(color);
            let press = self.badge_press(card, badge, hovered);
            if !pill_fits(&badge.label(), room) {
                return Gog::Badge(badge_face(
                    gog_badge(ink, alpha),
                    color,
                    crate::library_actions::MARK_SIZE / 2.0,
                    press,
                ));
            }
            let pill = gog_pill(badge, palette, alpha, true).clip(true);
            Gog::Pill(badge_face(pill, color, GOG_PILL_RADIUS, press))
        });
        // Below about 63% three 24 px circles and their margins outgrow the
        // art, so a badge may give up its gap to the marks, never more. A
        // marked card's check adds a fourth margin, so a badge that still
        // can't clear the marks is left out until the mark goes.
        let flush = CORNER_PADDING + crate::library_actions::MARK_SIZE;
        let gog = gog.filter(|gog| {
            !matches!(gog, Gog::Badge(_))
                || CORNER_PADDING + ahead + crate::library_actions::MARK_SIZE + flush
                    <= layout.art_frame().width
        });
        let right = match &gog {
            Some(Gog::Pill(_)) => MARKS_ROOM,
            _ => flush,
        };
        // The check, chip, and pill or badge share one row, 4 px apart, so
        // marking a card moves the chip and pill at once with no animation.
        let mut corner: Vec<Element<'_, Message>> = Vec::new();
        if marked {
            corner.push(crate::multi_select::check(
                self.palette,
                alpha,
                crate::multi_select::CHECK_CHIP,
            ));
        }
        corner.extend(chip);
        let leads = !corner.is_empty();
        match gog {
            Some(Gog::Pill(pill)) if leads => {
                // The marks in front keep the corner, mirroring the star, and
                // a one-line pill centers on them. On a small poster the pill
                // wraps, growing down instead of pushing them.
                let line = iced::widget::text::LineHeight::default()
                    .to_absolute(GOG_PILL_SIZE.into())
                    .0
                    + 2.0 * GOG_PILL_PADDING;
                corner.push(
                    container(pill)
                        .padding(iced::Padding {
                            top: ((crate::library_actions::MARK_SIZE - line) / 2.0).max(0.0),
                            ..iced::Padding::ZERO
                        })
                        .into(),
                );
            }
            Some(Gog::Pill(gog) | Gog::Badge(gog)) => corner.push(gog),
            None => {}
        }
        // One thing alone sits in the corner itself, as it always has.
        let corner: Option<Element<'_, Message>> = if corner.len() > 1 {
            Some(row(corner).spacing(4).into())
        } else {
            corner.pop()
        };
        if let Some(corner) = corner {
            layers = layers.push(
                container(corner)
                    .width(Fill)
                    .height(Fill)
                    .align_left(Fill)
                    .align_top(Fill)
                    .padding(iced::Padding {
                        right,
                        ..iced::Padding::new(CORNER_PADDING)
                    }),
            );
        }
        if let Some(eye) = crate::library_actions::poster_eye(card, alpha) {
            layers = layers.push(eye);
        }
        let pop = self.star_pops.progress(slot);
        if let Some(t) = pop {
            layers = layers.push(crate::library_actions::star_ring(
                t,
                self.palette.primary,
                alpha,
            ));
        }
        let look = crate::library_actions::StarLook {
            fade: star,
            glow,
            primary: self.palette.primary,
            lift: pop.map_or(0.0, crate::star_pop::lift),
        };
        if let Some(marks) =
            crate::library_actions::poster_marks_faded(slot, card, alpha, hovered, look)
        {
            layers = layers.push(marks);
        }
        if let Some(percent) = card.install_progress() {
            layers = layers.push(
                container(install_bar(percent, palette, alpha))
                    .width(Fill)
                    .height(Fill)
                    .align_bottom(Fill),
            );
        }
        let framed = container(container(layers).clip(true))
            .width(layout.card_width())
            .height(layout.poster_height())
            .padding(2)
            .style(move |_| {
                container::Style::default().border(border::rounded(6).width(2).color(if selected {
                    palette.primary
                } else {
                    Color::TRANSPARENT
                }))
            });
        if text_mode == CardText::PosterOnly {
            return card_area(column![framed].width(layout.card_width()), slot);
        }
        let label = crate::tile_title::lines(
            &card.display_title,
            layout.card_width(),
            CARD_TITLE_SIZE,
            title_font,
        )
        .join("\n");
        let mut content = column![
            framed,
            text(label)
                .size(CARD_TITLE_SIZE)
                .height(crate::tile_title::two_line_height(CARD_TITLE_SIZE))
                .font(title_font)
                .color(
                    if faded {
                        palette.muted
                    } else {
                        palette.foreground
                    }
                    .scale_alpha(caption)
                )
                .wrapping(iced::widget::text::Wrapping::None),
        ]
        .spacing(CARD_SPACING)
        .width(layout.card_width());
        if text_mode == CardText::Title {
            return card_area(content, slot);
        }
        match details {
            #[cfg(test)]
            Details::Inline => {
                for child in card_details(card, layout, palette, caption, true) {
                    content = content.push(child);
                }
            }
            // A spacer for each row, summed in `card_height`'s order.
            Details::Apart => {
                if shows_identifier(card) {
                    content = content.push(Space::new().height(context_line()));
                }
                content = content.push(Space::new().height(meta_height(card, layout)));
            }
        }
        card_area(content, slot)
    }
    /// How wide the Add, import, and clone dialog is in the current window.
    pub(crate) fn flow_width(&self) -> f32 {
        let widest = if matches!(self.flow, Some(crate::flow::Page::Choose(_))) {
            680.0
        } else {
            900.0
        };
        (self.window_size.width - 40.0).clamp(280.0, widest)
    }
    /// What the controller hint bar keeps clear on its left and right
    /// beyond `NOTES_MARGIN`. With the panel's room reserved, the bar fits
    /// and centers between the sidebar and the panel, so it never lies over
    /// the panel; otherwise it centers in the window as the toasts do.
    fn hint_sides(&self) -> (f32, f32) {
        if self.panel_reserved() {
            (crate::sidebar::WIDTH, crate::grid_motion::DOCK_WIDTH)
        } else {
            (0.0, 0.0)
        }
    }
    /// The width the hint bar has, computed from the window since the bar
    /// can't learn it from the layer it sits in.
    pub(crate) fn hint_room(&self) -> f32 {
        let (left, right) = self.hint_sides();
        self.window_size.width - left - right - 2.0 * NOTES_MARGIN
    }
    /// The hint bar's layer, always present so the layers above keep their
    /// places. A room of zero or less fits no hint, so the bar draws
    /// nothing.
    fn hint_layer(&self) -> Element<'_, Message> {
        let (left, right) = self.hint_sides();
        match self.pad_hint_view() {
            Some(bar) => container(bar)
                .padding(iced::Padding {
                    top: 0.0,
                    right: right + NOTES_MARGIN,
                    bottom: NOTES_MARGIN,
                    left: left + NOTES_MARGIN,
                })
                .align_bottom(Fill)
                .center_x(Fill)
                .into(),
            None => Space::new().into(),
        }
    }
    pub(crate) fn view(&self) -> Element<'_, Message> {
        let content = crate::shortcuts::capture_with_undo(
            self.sidebar_view(),
            Message::Section,
            (self.toast.is_some()
                && self.removal.is_none()
                && self.notes.is_none()
                && !self.trash_confirm_open()
                && !self.downloads_confirm_open()
                && self.hook_stop_confirm.is_none()
                && self.flow.is_none()
                && self.settings.is_none()
                && self.art_page.is_none()
                && !self.close_prompt)
                .then_some(Message::Undo),
            self.zoom_allowed()
                .then_some(|key| Message::Zoom(crate::zoom::Event::Key(key))),
        );
        // Outermost, so the menu anchor sees a Ctrl-click as a right press too.
        crate::shortcuts::for_platform(
            crate::menu_anchor::track(content, Message::MenuAnchor),
            crate::modifiers::Keys::here(),
        )
    }

    fn sidebar_view(&self) -> Element<'_, Message> {
        // Keep the page at a stable tree path so overlays preserve scroll and focus state.
        let mut page = stack![
            row![self.sidebar(), self.page_view()]
                .width(Fill)
                .height(Fill),
            // Always a layer, so the ones above keep their places.
            self.filter_tab_view(),
        ];
        // One column with a fixed slot for each toast, empty when it's absent.
        // Undo keeps its place in the tree as the others come and go, so it
        // keeps its focus. (iced's keyed column can't do this: it guesses an
        // insertion before the last child is an append.) The gap sits under a
        // toast, only when another one is below it.
        const GAP: f32 = 8.0;
        let below =
            |present: bool| iced::Padding::default().bottom(if present { GAP } else { 0.0 });
        let undo = self.toast.is_some();
        let notice = self.feature_notice.is_some();
        let import = self.import_toast_view();
        let imported = import.is_some();
        let import_slot: Element<'_, Message> = match import {
            Some(toast) => container(toast).padding(below(notice || undo)).into(),
            None => Space::new().into(),
        };
        let notice_slot: Element<'_, Message> = match &self.feature_notice {
            Some((message, _)) => {
                let palette = self.palette;
                container(
                    container(text(message).color(palette.foreground))
                        .padding(12)
                        .style(move |_| {
                            container::Style::default()
                                .background(palette.surface)
                                .border(border::rounded(8).width(1).color(palette.border))
                        }),
                )
                .padding(below(undo))
                .into()
            }
            None => Space::new().into(),
        };
        let undo_slot: Element<'_, Message> = if undo {
            self.toast_view()
        } else {
            Space::new().into()
        };
        // The action bar stays while the notes above it come and go.
        let bar_slot: Element<'_, Message> = if self.action_bar_shown() {
            let above = imported || notice || undo;
            container(self.action_bar_view())
                .padding(iced::Padding::default().top(if above { GAP } else { 0.0 }))
                .into()
        } else {
            Space::new().into()
        };
        // The controller hints sit under everything, the marks bar too. The
        // bar draws in a layer of its own, and its slot here keeps the
        // toasts above it.
        let hint_slot: Element<'_, Message> = if self.pad_hint_shown() {
            let above = imported || notice || undo || self.action_bar_shown();
            Space::new()
                .height(crate::pad::glyph::HINT_HEIGHT + if above { GAP } else { 0.0 })
                .into()
        } else {
            Space::new().into()
        };
        let toasts =
            column![import_slot, notice_slot, undo_slot, bar_slot, hint_slot].align_x(Center);
        // Always a layer, so the dialogs above keep their places, and their
        // focus, when a toast comes or goes. Empty slots take no input.
        page = page.push(
            container(toasts)
                .padding(NOTES_MARGIN)
                .align_bottom(Fill)
                .center_x(Fill),
        );
        page = page.push(self.hint_layer());
        if self.removal.is_some() {
            page = page.push(iced::widget::opaque(
                mouse_area(container(self.remove_view()).center(Fill).style(|_| {
                    container::Style::default().background(Color::BLACK.scale_alpha(0.55))
                }))
                .on_scroll(|_| Message::OverlayInput),
            ));
        }
        if self.hook_stop_confirm.is_some() {
            page = page.push(iced::widget::opaque(
                mouse_area(container(self.hook_stop_view()).center(Fill).style(|_| {
                    container::Style::default().background(Color::BLACK.scale_alpha(0.55))
                }))
                .on_scroll(|_| Message::OverlayInput),
            ));
        }
        // Docked where the panel is, over everything up to the window's top,
        // with the rest dimmed as under a dialog.
        if let Some(notes) = self.notes_view() {
            page = page.push(iced::widget::opaque(
                mouse_area(container(notes).align_right(Fill).height(Fill).style(|_| {
                    container::Style::default().background(Color::BLACK.scale_alpha(0.55))
                }))
                .on_scroll(|_| Message::OverlayInput),
            ));
        }
        if self.trash_confirm_open() {
            page = page.push(iced::widget::opaque(
                mouse_area(
                    container(self.trash_confirm_view())
                        .center(Fill)
                        .style(|_| {
                            container::Style::default().background(Color::BLACK.scale_alpha(0.55))
                        }),
                )
                .on_scroll(|_| Message::OverlayInput),
            ));
        }
        if self.downloads_confirm_open() {
            page = page.push(iced::widget::opaque(
                mouse_area(
                    container(self.downloads_confirm_view())
                        .center(Fill)
                        .style(|_| {
                            container::Style::default().background(Color::BLACK.scale_alpha(0.55))
                        }),
                )
                .on_scroll(|_| Message::OverlayInput),
            ));
        }
        if let Some(flow) = &self.flow {
            let palette = self.palette;
            let generation = self.flow_generation;
            // Fits all six Add choices (about 500 px at the widest, 560 when
            // their details wrap); smaller windows scroll them.
            let height = if matches!(flow, crate::flow::Page::Choose(_)) {
                560.0
            } else {
                720.0
            };
            let width = self.flow_width();
            let dialog = container(
                flow.view(palette, width, self.steamgriddb_available)
                    .map(move |event| Message::Flow(generation, event)),
            )
            .width(width)
            .height((self.window_size.height - 40.0).clamp(240.0, height))
            .clip(true)
            .style(move |_| {
                container::Style::default()
                    .background(palette.background)
                    .border(border::rounded(12).width(1).color(palette.border))
            });
            page = page.push(iced::widget::opaque(
                mouse_area(container(dialog).center(Fill).style(|_| {
                    container::Style::default().background(Color::BLACK.scale_alpha(0.55))
                }))
                .on_scroll(|_| Message::OverlayInput),
            ));
        }
        if self.close_prompt && self.close_quietly {
            return page
                .push(iced::widget::opaque(
                    mouse_area(Space::new().width(Fill).height(Fill))
                        .on_scroll(|_| Message::OverlayInput),
                ))
                .into();
        }
        if self.close_prompt && self.close_notes {
            let palette = self.palette;
            let prompt = container(self.quit_notes_view())
                .padding(24)
                .style(move |_| {
                    container::Style::default()
                        .background(palette.surface)
                        .border(border::rounded(8).width(1).color(palette.border))
                });
            return page
                .push(iced::widget::opaque(
                    container(prompt)
                        .center(Fill)
                        .width(Fill)
                        .height(Fill)
                        .style(|_| {
                            container::Style::default().background(Color::BLACK.scale_alpha(0.6))
                        }),
                ))
                .into();
        }
        if self.close_prompt {
            let message = if self.quit_after_notes {
                notes_still_saving()
            } else if self.closing {
                if self.feature_finishing() {
                    tr!("close-finishing")
                } else {
                    tr!("close-canceling")
                }
            } else {
                tr!("close-question")
            };
            let controls = if self.quit_after_notes {
                row![
                    secondary_button(tr!("close-force-stop"), self.palette)
                        .on_press(Message::ForceCloseWork)
                ]
            } else if self.closing
                && (self.change.is_some() || self.art_busy() || self.filesystem_busy())
                && !self.checkup_force_available()
            {
                row![text(tr!("close-waiting-for-change"))]
            } else if self.closing
                && (self
                    .tool_pages
                    .values()
                    .any(crate::tools_page::Page::force_available)
                    || self.operation.is_some()
                    || self.flow.as_ref().is_some_and(crate::flow::Page::busy))
            {
                row![
                    secondary_button(tr!("close-force-stop"), self.palette)
                        .on_press(Message::ForceCloseWork)
                ]
            } else if self.closing {
                row![text(tr!("close-waiting-for-cleanup"))]
            } else {
                row![
                    secondary_button(tr!("close-keep-working"), self.palette)
                        .on_press(Message::KeepWorking),
                    secondary_button(tr!("close-cancel-and-close"), self.palette)
                        .on_press(Message::CancelAndClose),
                ]
            }
            .spacing(12);
            let palette = self.palette;
            let prompt = container(column![text(message), controls].spacing(16))
                .padding(24)
                .style(move |_| {
                    container::Style::default()
                        .background(palette.surface)
                        .border(border::rounded(8).width(1).color(palette.border))
                });
            return page
                .push(iced::widget::opaque(
                    container(prompt)
                        .center(Fill)
                        .width(Fill)
                        .height(Fill)
                        .style(|_| {
                            container::Style::default().background(Color::BLACK.scale_alpha(0.6))
                        }),
                ))
                .into();
        }
        if self.sort_menu_shown() {
            let [backdrop, menu] = self.sort_menu_view();
            let page = page.push(backdrop).push(menu);
            return match self.group_menu_view() {
                Some(groups) => page.push(groups).into(),
                None => page.into(),
            };
        }
        if self.filter_menu_shown() {
            let [backdrop, menu] = self.filter_menu_view();
            return page.push(backdrop).push(menu).into();
        }
        if self.random_menu_shown() {
            let [backdrop, menu] = self.random_menu_view();
            return page.push(backdrop).push(menu).into();
        }
        if self.more_menu_shown() {
            let [backdrop, menu] = self.more_menu_view();
            return page.push(backdrop).push(menu).into();
        }
        if self.tag_menu_shown() {
            let [backdrop, menu] = self.tag_menu_view();
            return page.push(backdrop).push(menu).into();
        }
        if self.bulk_progress_menu_shown() {
            let [backdrop, menu] = self.bulk_progress_menu_view();
            return page.push(backdrop).push(menu).into();
        }
        if let Some(name) = &self.action_menu {
            let palette = self.palette;
            // A Linux-only game runs nothing here, not even a tool.
            let wine_actions = self.wine_actions_with(&self.facts, name) && !self.linux_only(name);
            let snapshots = wine_actions && self.can(Feature::Snapshots);
            let winetricks = wine_actions && self.can(Feature::Winetricks);
            let transfer_actions = self.transfer_actions(name);
            let uninstall_action = self.uninstall_action(name);
            let update_action = self.gog_update_action(name);
            let epic_update_action = self.epic_update_action(name);
            let version_action = self
                .cards
                .iter()
                .any(|card| card.name == *name && crate::version_picker::has_version(card));
            let removal_reason = self.remove_reason_with(&self.facts, name);
            let card = self.cards.iter().find(|card| card.name == *name);
            let favorite = card.is_some_and(|card| card.favorite);
            let hidden = card.is_some_and(|card| card.hidden);
            let menu_buttons = 6
                + usize::from(wine_actions)
                + usize::from(snapshots)
                + usize::from(winetricks)
                + usize::from(transfer_actions) * 2
                + usize::from(uninstall_action)
                + usize::from(update_action || epic_update_action)
                + usize::from(version_action);
            let menu_dividers = 2 + usize::from(wine_actions);
            let body_content_height =
                action_menu_body_height(menu_buttons, menu_dividers, removal_reason.as_deref());
            let menu_height = action_menu_height(self.window_size.height, body_content_height);
            let position = menu_position(self.action_menu_position, self.window_size, menu_height);
            let mut scroll_items = column![
                context_menu_button(
                    Flag::Favorite.action_label(favorite),
                    palette,
                    false,
                    Some(Message::Mark(Event::Toggle(name.clone(), Flag::Favorite))),
                ),
                context_menu_button(
                    Flag::Hidden.action_label(hidden),
                    palette,
                    false,
                    Some(Message::Mark(Event::Toggle(name.clone(), Flag::Hidden))),
                ),
                ui::separator(palette),
                context_menu_button(
                    tr!("menu-settings"),
                    palette,
                    false,
                    Some(Message::ContextSettings(name.clone())),
                ),
                context_menu_button(
                    tr!("menu-art"),
                    palette,
                    false,
                    Some(Message::ContextArt(name.clone())),
                ),
            ]
            .spacing(ACTION_MENU_SPACING);
            if update_action {
                let enabled = self
                    .cards
                    .iter()
                    .find(|card| &card.name == name)
                    .is_some_and(|card| self.gog_update_enabled_with(&self.facts, card));
                scroll_items = scroll_items.push(context_menu_button(
                    tr!("menu-update"),
                    palette,
                    false,
                    enabled.then(|| Message::GogUpdate(name.clone())),
                ));
            }
            if epic_update_action && !update_action {
                let enabled = self
                    .cards
                    .iter()
                    .find(|card| &card.name == name)
                    .is_some_and(|card| self.gog_update_enabled_with(&self.facts, card));
                scroll_items = scroll_items.push(context_menu_button(
                    tr!("menu-update"),
                    palette,
                    false,
                    enabled.then(|| Message::EpicUpdate(name.clone())),
                ));
            }
            if version_action {
                scroll_items = scroll_items.push(context_menu_button(
                    tr!("menu-version"),
                    palette,
                    false,
                    Some(Message::Version(crate::version_picker::Event::Open(
                        name.clone(),
                    ))),
                ));
            }
            if uninstall_action {
                // Steam's own dialog asks before anything is removed.
                scroll_items = scroll_items.push(context_menu_button(
                    tr!("menu-uninstall"),
                    palette,
                    false,
                    self.steam_request
                        .is_none()
                        .then(|| Message::Uninstall(name.clone())),
                ));
            }
            if snapshots {
                scroll_items = scroll_items.push(context_menu_button(
                    tr!("menu-snapshots"),
                    palette,
                    false,
                    Some(Message::SnapshotsEnvironment(name.clone())),
                ));
            }
            if transfer_actions {
                scroll_items = scroll_items.push(context_menu_button(
                    tr!("menu-copy-portable"),
                    palette,
                    false,
                    Some(Message::CopyPortable(name.clone())),
                ));
            }
            if wine_actions {
                scroll_items = scroll_items
                    .push(ui::separator(palette))
                    .push(context_menu_button(
                        tr!("menu-run-program"),
                        palette,
                        false,
                        Some(Message::OpenTool(
                            name.clone(),
                            crate::tools_page::Kind::Exec,
                        )),
                    ));
            }
            if winetricks {
                scroll_items = scroll_items.push(context_menu_button(
                    tr!("menu-winetricks"),
                    palette,
                    false,
                    Some(Message::OpenTool(
                        name.clone(),
                        crate::tools_page::Kind::Winetricks,
                    )),
                ));
            }
            scroll_items = scroll_items
                .push(context_menu_button(
                    tr!("menu-check"),
                    palette,
                    false,
                    Some(Message::Checkup(crate::checkup::Event::Open(
                        crate::checkup::Scope::Environment(name.clone()),
                    ))),
                ))
                .push(ui::separator(palette));
            if transfer_actions {
                scroll_items = scroll_items.push(context_menu_button(
                    tr!("menu-clone"),
                    palette,
                    false,
                    (!self.management_busy() && removal_reason.is_none())
                        .then(|| Message::CloneEnvironment(name.clone())),
                ));
            }
            scroll_items = scroll_items.push(context_menu_button(
                tr!("menu-remove"),
                palette,
                true,
                removal_reason
                    .is_none()
                    .then(|| Message::Remove(name.clone())),
            ));
            if let Some(reason) = removal_reason {
                scroll_items = scroll_items.push(
                    text(reason)
                        .size(12)
                        .width(Fill)
                        .wrapping(iced::widget::text::Wrapping::WordOrGlyph)
                        .color(palette.muted),
                );
            }
            let menu_items = column![
                text(truncate_name(name, 224.0))
                    .size(14)
                    .font(crate::fonts::semibold())
                    .color(palette.foreground)
                    .height(ACTION_MENU_HEADER_HEIGHT)
                    .align_y(Center)
                    .wrapping(iced::widget::text::Wrapping::None),
                scrollable(scroll_items)
                    .wineo_style(palette)
                    .height(action_menu_scroll_height(menu_height)),
                context_menu_button(tr!("menu-close"), palette, false, Some(Message::CloseMenu),),
            ]
            .spacing(ACTION_MENU_SPACING)
            .height(Fill);
            let menu = container(menu_items)
                .padding(ACTION_MENU_PADDING)
                .width(ACTION_MENU_WIDTH)
                .height(menu_height)
                .style(move |_| {
                    container::Style::default()
                        .background(palette.surface)
                        .border(
                            border::rounded(ui::SECTION_RADIUS)
                                .width(1)
                                .color(palette.border),
                        )
                        .shadow(iced::Shadow {
                            color: Color::BLACK.scale_alpha(0.2),
                            offset: iced::Vector::new(0.0, 4.0),
                            blur_radius: 14.0,
                        })
                });
            return page
                .push(
                    mouse_area(Space::new().width(Fill).height(Fill))
                        .on_press(Message::CloseMenu)
                        .on_right_press(Message::CloseMenu),
                )
                .push(
                    container(menu)
                        .padding(iced::Padding {
                            top: position.y,
                            left: position.x,
                            right: 0.0,
                            bottom: 0.0,
                        })
                        .width(Fill)
                        .height(Fill),
                )
                .into();
        }
        page.into()
    }

    fn page_view(&self) -> Element<'_, Message> {
        let palette = self.palette;
        if let Some((name, kind)) = &self.tool_page
            && let Some(page) = self.tool_pages.get(&(name.clone(), *kind))
        {
            let name = name.clone();
            let kind = *kind;
            let reason = if page.busy() {
                None
            } else {
                self.tool_start_reason_with(&self.facts, &name, kind)
            };
            let blocked = reason.is_some();
            let content: Element<'_, crate::tools_page::Event> = column![
                reason.map(|reason| text(reason).color(palette.warning)),
                page.view(palette, blocked),
            ]
            .into();
            return content.map(move |event| Message::Tool(name.clone(), kind, event));
        }
        if let Some(name) = &self.portable_page
            && let Some(page) = self.portable_pages.get(name)
        {
            let name = name.clone();
            return page
                .view(
                    palette,
                    self.management_busy() || self.remove_reason_with(&self.facts, &name).is_some(),
                )
                .map(move |event| Message::Portable(name.clone(), event));
        }
        if self.section == crate::sidebar::Section::Snapshots
            && let Some(page) = &self.snapshots_page
        {
            let blocked = self.management_busy()
                || page.selected_name().is_some_and(|name| {
                    self.prefix_change_reason_with(&self.facts, name).is_some()
                });
            return page.view(palette, blocked).map(Message::Snapshots);
        }
        if let Some(name) = &self.art_page
            && let Some(page) = self.art_pages.get(name)
        {
            let name = name.clone();
            let generation = page.generation;
            return page
                .view_with_key_availability(palette, self.steamgriddb_available)
                .map(move |event| Message::ArtPage(name.clone(), generation, event));
        }
        if let Some(page) = &self.settings {
            return page.view(&self.paths, palette);
        }
        let mut page = column![
            self.top_bar(),
            container(Space::new())
                .height(1)
                .style(move |_| container::Style::default().background(palette.border))
        ];
        if let Some(change) = &self.change {
            page = page.push(
                container(text(change.reason()).size(12).color(palette.muted)).padding([4, 16]),
            );
        }
        if self.section == crate::sidebar::Section::Downloads {
            return container(page.push(self.downloads_view()))
                .width(Fill)
                .height(Fill)
                .style(move |_| container::Style::default().background(palette.background))
                .into();
        }
        if self.section == crate::sidebar::Section::Trash {
            return container(page.push(self.trash_view()))
                .width(Fill)
                .height(Fill)
                .style(move |_| container::Style::default().background(palette.background))
                .into();
        }
        if self.section == crate::sidebar::Section::Checkup {
            return container(
                page.push(
                    container(
                        column![
                            crate::ui::page_title(self.section.label(), palette),
                            self.checkup_page(),
                        ]
                        .spacing(12),
                    )
                    .padding(24),
                ),
            )
            .width(Fill)
            .height(Fill)
            .style(move |_| container::Style::default().background(palette.background))
            .into();
        }
        // One child however many apply, so the grid after it keeps its place
        // in the tree and its state, like its scroll position, when a strip
        // comes or goes. Empty, it has no height and no gap.
        let mut strips = column![];
        if let Some(banner) = self.library_banner() {
            strips = strips.push(banner);
        }
        if let Some(banner) = self.trash_banner() {
            strips = strips.push(banner);
        }
        // Problems come first; the offer sits nearest the grid.
        if let Some(banner) = self.steam_banner() {
            strips = strips.push(banner);
        }
        if let Some(error) = &self.error {
            let error = error.within(|error| tr!("library-load-failed", error = error));
            strips = strips.push(container(text(error).color(palette.danger)).padding(16));
        }
        // Not `refreshing`, which flips every background refresh and made the
        // empty state blink.
        if self.cards.is_empty() && self.loaded {
            strips = strips.push(
                container(
                    column![
                        text(tr!("library-empty")).size(22),
                        crate::ui::accent_control(
                            tr!("library-add-something"),
                            palette.primary,
                            !self.management_busy() && self.operation.is_none(),
                            Message::Add,
                        ),
                    ]
                    .spacing(12),
                )
                .padding(24),
            );
        }
        let page = page.push(strips);
        let visible = self.scroll_visible_until.is_some();
        let coverflow = self.layout == crate::grid_motion::ViewLayout::Coverflow;
        // The strip takes no scroll, so the scroll holds nothing under it.
        let grid: Element<'_, Message> = if coverflow {
            Space::new().into()
        } else {
            self.grid()
        };
        // Always there, so the grid keeps its place in the tree.
        let scroll = scrollable(column![grid, Space::new().height(self.bar_room())])
            .id(iced::widget::Id::new(SCROLL_ID))
            .width(Fill)
            .height(Fill)
            .direction(scrollable::Direction::Vertical(
                scrollable::Scrollbar::new()
                    .width(crate::ui::SCROLLBAR_WIDTH)
                    .scroller_width(crate::ui::SCROLLER_WIDTH),
            ))
            .on_scroll(Message::Scrolled)
            .style(move |theme, status| crate::ui::scroll_style(theme, status, palette, visible));
        // Always a child, so the scroll after it keeps its place in the tree.
        let header: Element<'_, Message> = if self.layout == crate::grid_motion::ViewLayout::List {
            self.list_header()
        } else {
            Space::new().into()
        };
        let scroll = wheel::zoom(
            wheel::scale(scroll, WHEEL_STEP_SCALE),
            wheel::Zoom {
                on_zoom: self
                    .zoom_allowed()
                    .then_some(|delta| Message::Zoom(crate::zoom::Event::Wheel(delta))),
                on_input: self
                    .zooming
                    .anchoring()
                    .then_some(Message::Zoom(crate::zoom::Event::Interrupted)),
                modifiers: self.modifiers,
            },
        );
        // Always a layer, so the scroll under it keeps its place.
        let strip: Element<'_, Message> = if coverflow {
            self.strip_view()
        } else {
            Space::new().into()
        };
        let library = mouse_area(column![header, stack![scroll, strip]])
            .on_exit(Message::Zoom(crate::zoom::Event::PointerLeft));
        let library = if self.panel_open {
            library.on_press(Message::ClosePanel)
        } else if self.collapse.faded() {
            library.on_press(Message::Rebuild)
        } else {
            library
        };
        // A card hiding the panel keeps its room, so the strip holds still.
        let panel_layer: Element<'_, Message> =
            if self.panel_reserved() && !self.panel_hidden_by_card() {
                let panel = self
                    .selected
                    .as_ref()
                    .and_then(|name| self.cards.iter().find(|card| &card.name == name))
                    .map(|card| self.panel(card))
                    .unwrap_or_else(|| {
                        container(Space::new())
                            .width(crate::grid_motion::PANEL_WIDTH)
                            .height(Fill)
                            .into()
                    });
                container(
                    row![
                    iced::widget::opaque(
                        container(crate::panel_motion::presentation(
                            panel,
                            self.panel_motion.progress(),
                            self.panel_open && self.panel_motion.interactive(),
                            !self.motion.reduced(),
                            palette.surface,
                        ))
                        .width(crate::grid_motion::PANEL_WIDTH)
                        .height(Fill)
                        .style(move |_| container::Style::default().background(palette.surface)),
                    ),
                    Space::new().width(crate::grid_motion::RAIL_WIDTH),
                ]
                    .width(crate::grid_motion::DOCK_WIDTH)
                    .height(Fill),
                )
                .width(Fill)
                .height(Fill)
                .align_right(Fill)
                .into()
            } else {
                container(Space::new()).width(Fill).height(Fill).into()
            };
        // Always a layer, so the panel's place in the tree never moves.
        let content = stack![library, self.empty_state_view(), panel_layer];
        container(page.push(content))
            .width(Fill)
            .height(Fill)
            .style(move |_| container::Style::default().background(palette.background))
            .into()
    }
    fn top_bar(&self) -> Element<'_, Message> {
        let palette = self.palette;
        if self.section != crate::sidebar::Section::Library {
            return container(
                row![text("wineo").size(18).color(palette.foreground)].align_y(Center),
            )
            .padding([8, 16])
            .width(Fill)
            .into();
        }
        let placeholder = tr!("toolbar-search-placeholder");
        let input = text_input(&placeholder, &self.search)
            .id(iced::widget::Id::new(SEARCH_ID))
            .on_input(Message::SearchChanged)
            .width(Fill)
            .padding(iced::Padding::from([6, 10]).right(30))
            .style(move |_, status| iced::widget::text_input::Style {
                background: palette.surface.into(),
                border: border::rounded(crate::ui::CONTROL_RADIUS).width(1).color(
                    if matches!(status, iced::widget::text_input::Status::Focused { .. }) {
                        palette.primary
                    } else {
                        palette.border
                    },
                ),
                icon: palette.muted,
                placeholder: palette.muted,
                value: palette.foreground,
                selection: palette.primary.scale_alpha(0.4),
            });
        let input: Element<'_, Message> = if self.flow.is_some() {
            container(
                text(if self.search.is_empty() {
                    placeholder
                } else {
                    self.search.clone()
                })
                .color(palette.muted),
            )
            .padding([6, 10])
            .width(Fill)
            .style(move |_| {
                container::Style::default()
                    .background(palette.surface)
                    .border(
                        border::rounded(crate::ui::CONTROL_RADIUS)
                            .width(1)
                            .color(palette.border),
                    )
            })
            .into()
        } else {
            input.into()
        };
        // Keep the tree shape stable so clearing text does not drop input focus.
        let clear: Element<'_, Message> = if self.search.is_empty() {
            Space::new().into()
        } else {
            button(text("x").size(15).color(palette.muted))
                .on_press(Message::SearchChanged(String::new()))
                .padding(4)
                .style(|_, _| button::Style::default())
                .into()
        };
        let search = stack![
            input,
            container(clear)
                .width(Fill)
                .height(Fill)
                .align_right(Fill)
                .center_y(Fill)
                .padding([0, 6])
        ];
        use crate::toolbar_squeeze::{Control, child};
        // The zoom and titles size the grid's posters only.
        let grid = self.layout == crate::grid_motion::ViewLayout::Grid;
        // Every child stays in the tree, folded or absent, so the controls
        // before it keep their places, and their focus.
        let zoom_slot = |element: fn(&App) -> Element<'_, Message>| {
            if grid {
                element(self)
            } else {
                Space::new().into()
            }
        };
        let controls = crate::toolbar_squeeze::squeeze(
            crate::toolbar_squeeze::SearchParts {
                field: search.into(),
                icon: crate::search_drop::toolbar(self),
                range: crate::toolbar_squeeze::Search {
                    min: SEARCH_MIN_WIDTH,
                    max: SEARCH_WIDTH,
                    icon: ui::BUTTON_HEIGHT,
                },
                open: self.search_open,
                on_collapse_focused: Message::Search(crate::search_drop::Event::CollapsedWithFocus),
                on_close: Message::Search(crate::search_drop::Event::Close),
                palette,
            },
            vec![
                child(crate::sort_control::toolbar(self), None, true),
                child(
                    crate::filter_control::toolbar(self),
                    Some(Control::Filters),
                    true,
                ),
                child(crate::random_pick::toolbar(self), Some(Control::Dice), true),
                child(
                    crate::layout_switch::toolbar(self),
                    Some(Control::Layout),
                    true,
                ),
                child(
                    zoom_slot(crate::zoom_control::toolbar_slider),
                    Some(Control::Zoom),
                    grid,
                ),
                child(
                    zoom_slot(crate::zoom_control::toolbar_toggle),
                    Some(Control::Titles),
                    grid,
                ),
            ],
            crate::more_menu::toolbar(self),
            8.0,
            |fit| Message::More(crate::more_menu::Event::Fitted(fit)),
        );
        container(
            row![
                text("wineo")
                    .size(18)
                    .font(crate::fonts::semibold())
                    .color(palette.foreground),
                {
                    let enabled = !self.management_busy() && self.operation.is_none();
                    crate::focus_button::control(
                        crate::ui::accent_control(
                            tr!("toolbar-add"),
                            palette.primary,
                            enabled,
                            Message::Add,
                        )
                        .into(),
                        enabled,
                        ADD_ID,
                        Message::Add,
                    )
                },
                controls,
            ]
            .spacing(16)
            .align_y(Center),
        )
        .padding(iced::Padding {
            top: 8.0,
            bottom: crate::filter_tab::TOOLBAR_PADDING_BOTTOM,
            left: 16.0,
            right: 16.0,
        })
        .width(Fill)
        .into()
    }
}

/// A thin bar along the poster's bottom edge while Steam installs. It only
/// moves when the library reloads, so nothing animates while idle.
/// The GOG pill, or the badge that stands in for it on a poster too small
/// for its words.
enum Gog<'a> {
    Pill(Element<'a, Message>),
    Badge(Element<'a, Message>),
}

/// What a press on a store badge does.
pub(crate) enum BadgePress {
    /// The card's own, as on its art.
    Card,
    Update(Box<Message>),
    /// Nothing, while the update can't start.
    Nothing,
}

/// `face` filled with its badge's `color`. One that offers Update takes the
/// left press from its card, as the star does, so it never starts the game.
pub(crate) fn badge_face<'a>(
    face: container::Container<'a, Message>,
    color: Color,
    radius: f32,
    press: BadgePress,
) -> Element<'a, Message> {
    let filled = move |_: &iced::Theme| {
        container::Style::default()
            .background(color)
            .border(border::rounded(radius))
    };
    match press {
        BadgePress::Card => face.style(filled).into(),
        BadgePress::Update(update) => button(face)
            .padding(0)
            .on_press(*update)
            .style(move |theme: &iced::Theme, status| {
                // A button reads as disabled until it sees an event, which
                // a card drawn on its way out never does.
                let status = match status {
                    button::Status::Disabled => button::Status::Active,
                    status => status,
                };
                button::Style {
                    border: border::rounded(radius),
                    ..ui::accent_style(color, theme.palette().text, status)
                }
            })
            .into(),
        BadgePress::Nothing => mouse_area(face.style(filled))
            .on_press(Message::OverlayInput)
            .interaction(mouse::Interaction::Idle)
            .into(),
    }
}

/// The GOG pill: `badge`'s label, for `badge_face` to fill. A poster's wraps
/// between words when squeezed; a list row's never wraps.
pub(crate) fn gog_pill(
    badge: crate::gog_library::Badge,
    palette: Palette,
    alpha: f32,
    wrap: bool,
) -> container::Container<'static, Message> {
    let mut label = text(badge.label())
        .size(GOG_PILL_SIZE)
        .color(ui::accent_ink(badge.color(palette)).scale_alpha(alpha));
    if !wrap {
        label = label.wrapping(iced::widget::text::Wrapping::None);
    }
    container(label).padding([GOG_PILL_PADDING, GOG_PILL_SIDE])
}

/// Whether the pill's longest word fits on one line in `room`, the width
/// the corner leaves it. A pill that fits wraps between its words at most.
fn pill_fits(label: &str, room: f32) -> bool {
    let longest = label
        .split_whitespace()
        .map(|word| {
            crate::tile_title::wrapped_size(word, f32::INFINITY, GOG_PILL_SIZE, Font::DEFAULT).width
        })
        .fold(0.0, f32::max);
    longest <= room - 2.0 * GOG_PILL_SIDE
}

/// The GOG pill as a round badge like the marks, with a down arrow in its
/// ink, for `badge_face` to fill.
fn gog_badge(ink: Color, alpha: f32) -> container::Container<'static, Message> {
    let size = crate::library_actions::MARK_SIZE;
    // The renderer's tint ignores its alpha, so the arrow fades by opacity.
    container(
        crate::library_menu::icon(crate::sort_control::ARROW_DOWN, ink, GOG_BADGE_ICON)
            .opacity(alpha),
    )
    .width(size)
    .height(size)
    .center(size)
}

/// A card's content as one pointer target.
/// A card's pointer input. A press and the hover belong to the slot under
/// the pointer; the rest acts on its game.
pub(crate) fn card_area<'a>(
    content: impl Into<Element<'a, Message>>,
    slot: &SlotId,
) -> Element<'a, Message> {
    let name = slot.name().to_owned();
    mouse_area(content)
        .on_press(Message::Press(slot.clone()))
        .on_double_click(Message::DoubleClick(name.clone()))
        .on_right_press(Message::Context(name))
        .on_enter(Message::Hover(Some(slot.clone())))
        .on_exit(Message::Unhover(slot.clone()))
        .interaction(mouse::Interaction::Pointer)
        .into()
}

/// The poster-only title over the bottom of the art, on a gradient that's
/// dark in both themes so white text reads on any art. It ends above the
/// install bar's edge and clear of the Steam mark and the hidden card's eye.
fn title_overlay(
    title: &str,
    layout: GridLayout,
    steam_mark: bool,
    eye: bool,
    ink: Color,
    alpha: f32,
) -> Element<'static, Message> {
    let font = crate::fonts::semibold();
    let right = if steam_mark {
        STEAM_MARK_ROOM
    } else {
        OVERLAY_PADDING
    };
    let left = if eye { EYE_MARK_ROOM } else { OVERLAY_PADDING };
    let width = (layout.art_frame().width - left - right).max(0.0);
    let lines = crate::tile_title::lines(title, width, CARD_TITLE_SIZE, font);
    let line = iced::widget::text::LineHeight::default()
        .to_absolute(CARD_TITLE_SIZE.into())
        .0;
    let height = OVERLAY_FADE + lines.len() as f32 * line + OVERLAY_PADDING;
    let shade = iced::gradient::Linear::new(iced::Radians::PI)
        .add_stop(0.0, Color::BLACK.scale_alpha(0.0))
        .add_stop(
            OVERLAY_FADE / height,
            Color::BLACK.scale_alpha(OVERLAY_SHADE),
        )
        .add_stop(1.0, Color::BLACK.scale_alpha(OVERLAY_SHADE_BOTTOM));
    let shade = iced::Background::Gradient(iced::Gradient::Linear(shade).scale_alpha(alpha));
    let label = container(
        text(lines.join("\n"))
            .size(CARD_TITLE_SIZE)
            .font(font)
            .color(ink)
            .wrapping(iced::widget::text::Wrapping::None),
    )
    .width(Fill)
    .height(height)
    .padding(iced::Padding {
        top: OVERLAY_FADE,
        right,
        bottom: OVERLAY_PADDING,
        left,
    })
    .style(move |_| {
        container::Style::default()
            .background(shade)
            .border(border::rounded(border::bottom(4)))
    });
    container(label)
        .width(Fill)
        .height(Fill)
        .align_bottom(Fill)
        .into()
}

pub(crate) fn install_bar(percent: u8, palette: Palette, alpha: f32) -> Element<'static, Message> {
    let done = u16::from(percent.min(100));
    let mut bar = row![].width(Fill).height(INSTALL_BAR_HEIGHT);
    if done > 0 {
        bar = bar.push(
            container(Space::new())
                .width(FillPortion(done))
                .height(Fill)
                .style(move |_| container::Style::default().background(palette.primary)),
        );
    }
    if done < 100 {
        bar = bar.push(Space::new().width(FillPortion(100 - done)));
    }
    container(bar)
        .width(Fill)
        .height(INSTALL_BAR_HEIGHT)
        .style(move |_| {
            container::Style::default().background(Color::BLACK.scale_alpha(0.55 * alpha))
        })
        .into()
}

fn text_width(content: &str) -> f32 {
    #[cfg(test)]
    crate::fonts::install_once();
    iced::advanced::graphics::text::Paragraph::with_text(iced::advanced::Text {
        content,
        bounds: Size::INFINITE,
        size: 14.into(),
        line_height: iced::widget::text::LineHeight::default(),
        font: crate::fonts::semibold(),
        align_x: iced::advanced::text::Alignment::Default,
        align_y: iced::alignment::Vertical::Top,
        shaping: iced::widget::text::Shaping::Advanced,
        wrapping: iced::widget::text::Wrapping::None,
    })
    .min_bounds()
    .width
}

pub(crate) fn menu_position(pointer: iced::Point, window: Size, menu_height: f32) -> iced::Point {
    menu_position_of(pointer, window, ACTION_MENU_WIDTH, menu_height)
}

/// `menu_position` for a menu of another width.
pub(crate) fn menu_position_of(
    pointer: iced::Point,
    window: Size,
    menu_width: f32,
    menu_height: f32,
) -> iced::Point {
    iced::Point::new(
        (pointer.x + 4.0).clamp(
            ACTION_MENU_MARGIN,
            (window.width - menu_width - ACTION_MENU_MARGIN).max(ACTION_MENU_MARGIN),
        ),
        (pointer.y + 4.0).clamp(
            ACTION_MENU_MARGIN,
            (window.height - menu_height - ACTION_MENU_MARGIN).max(ACTION_MENU_MARGIN),
        ),
    )
}

fn action_menu_height(window_height: f32, body_content_height: f32) -> f32 {
    let chrome = ACTION_MENU_PADDING * 2.0
        + ACTION_MENU_HEADER_HEIGHT
        + ui::BUTTON_HEIGHT
        + ACTION_MENU_SPACING * 2.0;
    (chrome + body_content_height)
        .min(ACTION_MENU_MAX_HEIGHT)
        .min((window_height - ACTION_MENU_MARGIN * 2.0).max(0.0))
}

fn action_menu_scroll_height(menu_height: f32) -> f32 {
    (menu_height
        - ACTION_MENU_PADDING * 2.0
        - ACTION_MENU_HEADER_HEIGHT
        - ui::BUTTON_HEIGHT
        - ACTION_MENU_SPACING * 2.0)
        .max(0.0)
}

fn action_menu_body_height(buttons: usize, dividers: usize, reason: Option<&str>) -> f32 {
    let reason_height = reason.map_or(0.0, |reason| text_height(reason, ACTION_MENU_WIDTH - 24.0));
    let items = buttons + dividers + usize::from(reason.is_some());
    buttons as f32 * ui::BUTTON_HEIGHT
        + dividers as f32 * ACTION_MENU_DIVIDER
        + reason_height
        + items.saturating_sub(1) as f32 * ACTION_MENU_SPACING
}

fn text_height(content: &str, width: f32) -> f32 {
    #[cfg(test)]
    crate::fonts::install_once();
    iced::advanced::graphics::text::Paragraph::with_text(iced::advanced::Text {
        content,
        bounds: Size::new(width, f32::INFINITY),
        size: 12.into(),
        line_height: iced::widget::text::LineHeight::default(),
        font: Font::DEFAULT,
        align_x: iced::advanced::text::Alignment::Default,
        align_y: iced::alignment::Vertical::Top,
        shaping: iced::widget::text::Shaping::Advanced,
        wrapping: iced::widget::text::Wrapping::WordOrGlyph,
    })
    .min_bounds()
    .height
}

fn context_menu_button(
    label: String,
    palette: Palette,
    danger: bool,
    message: Option<Message>,
) -> iced::widget::Button<'static, Message> {
    button(text(label).size(14).height(Fill).align_y(Center))
        .width(Fill)
        .height(ui::BUTTON_HEIGHT)
        .padding([0, 10])
        .on_press_maybe(message)
        .style(move |_, status| context_menu_style(palette, danger, status))
}

/// A quiet menu row, with danger for Remove.
pub(crate) fn context_menu_style(
    palette: Palette,
    danger: bool,
    status: button::Status,
) -> button::Style {
    let background = match status {
        button::Status::Active | button::Status::Disabled => Color::TRANSPARENT,
        button::Status::Hovered if danger => palette.danger.scale_alpha(0.12),
        button::Status::Pressed if danger => palette.danger.scale_alpha(0.2),
        button::Status::Hovered => palette.foreground.scale_alpha(0.06),
        button::Status::Pressed => palette.primary.scale_alpha(0.16),
    };
    iced::widget::button::Style {
        background: Some(background.into()),
        text_color: if status == button::Status::Disabled {
            palette.muted
        } else if danger {
            palette.danger
        } else {
            palette.foreground
        },
        border: border::rounded(ui::CONTROL_RADIUS)
            .width(1)
            .color(Color::TRANSPARENT),
        ..iced::widget::button::Style::default()
    }
}

fn truncate_name(name: &str, max_width: f32) -> String {
    if text_width(name) <= max_width {
        return name.to_owned();
    }
    let chars: Vec<_> = name.chars().collect();
    let (mut low, mut high) = (0, chars.len());
    while low < high {
        let mid = (low + high).div_ceil(2);
        let candidate = chars[..mid].iter().collect::<String>() + "...";
        if text_width(&candidate) <= max_width {
            low = mid;
        } else {
            high = mid - 1;
        }
    }
    chars[..low]
        .iter()
        .collect::<String>()
        .trim_end()
        .to_owned()
        + "..."
}

#[cfg(test)]
mod poster_tests;

#[cfg(test)]
mod star_tests;

#[cfg(test)]
mod badge_tests;

#[cfg(test)]
mod fade_tests;

#[cfg(test)]
mod tests {

    #[test]
    fn every_poster_layer_fades_with_its_card() {
        use wineo_core::runtime::State;
        let mut app = crate::tests::app();
        let mut card = crate::tests::card("game", State::Inactive, 60);
        card.kind = Some(crate::library::CardKind::Proxied);
        card.steam = Some(crate::library::SteamDetails {
            app_id: "1".into(),
            install: wineo_core::steam::AppState::Installing(Some(40)).into(),
            proton: None,
            size: None,
        });
        // A pill, both marks, the Steam mark, the install bar, and the
        // selection border.
        card.gog = Some(crate::gog_library::GogCard {
            gog_id: Some("1".into()),
            unfinished: true,
            blocked_by: None,
            install: true,
            version: None,
        });
        card.favorite = true;
        card.hidden = true;
        app.selected = Some("game".into());
        assert!(card.install_progress().is_some());
        let size = Size::new(200.0, 400.0);
        let layout = GridLayout::default();
        let shown = crate::layout_probe::render(
            &mut app.card_drawn(
                &card.name.as_str().into(),
                &card,
                1.0,
                layout,
                Details::Inline,
            ),
            size,
        );
        assert!(shown.chunks(4).any(|pixel| pixel[3] > 0));
        let gone = crate::layout_probe::render(
            &mut app.card_drawn(
                &card.name.as_str().into(),
                &card,
                0.0,
                layout,
                Details::Inline,
            ),
            size,
        );
        assert!(gone.chunks(4).all(|pixel| pixel[3] == 0));
    }
    use super::*;

    #[test]
    fn card_height_counts_wrapped_state_and_playtime() {
        use crate::layout_probe::layout;
        use wineo_core::runtime::State;
        let app = crate::tests::app();
        let grid = GridLayout::default();
        let plain = crate::tests::card("game", State::Inactive, 60);
        let mut steam = crate::tests::card("game", State::SteamRunning, 60);
        steam.display_title = "Game".to_owned();
        let mut long_playtime = crate::tests::card("game", State::Stopped, 60);
        long_playtime.playtime_text = Some("1234 hours 56 minutes across many sessions".to_owned());
        let mut both = crate::tests::card("game", State::SteamRunning, 60);
        both.playtime_text = long_playtime.playtime_text.clone();
        for card in [&plain, &steam, &long_playtime, &both] {
            let mut view = app.card(card);
            let built = layout(&mut view, Size::new(400.0, 900.0)).bounds().height;
            assert_eq!(card_height(card, grid), built, "{:?}", card.state);
        }
        assert!(card_height(&steam, grid) > card_height(&plain, grid) + 15.0);
        assert!(card_height(&long_playtime, grid) > card_height(&plain, grid));
    }

    #[test]
    fn card_titles_wrap_to_two_balanced_lines_in_a_fixed_height() {
        use crate::layout_probe::{bounds_at, layout};
        let app = crate::tests::app();
        let font = crate::fonts::semibold();
        let grid = GridLayout::default();
        let lines =
            |title| crate::tile_title::lines(title, grid.card_width(), CARD_TITLE_SIZE, font);
        assert_eq!(
            lines("Halo: The Master Chief Collection"),
            ["Halo: The Master", "Chief Collection"]
        );
        assert_eq!(lines("Portal 2"), ["Portal 2"]);
        let mut heights = Vec::new();
        for title in ["Portal 2", "Halo: The Master Chief Collection"] {
            let mut card = crate::tests::card("game", wineo_core::runtime::State::Inactive, 60);
            card.display_title = title.to_owned();
            let mut view = app.card(&card);
            let node = layout(&mut view, Size::new(400.0, 600.0));
            let title = bounds_at(&node, &[1]);
            assert_eq!(
                title.height,
                crate::tile_title::two_line_height(CARD_TITLE_SIZE)
            );
            // The identifier and the state and playtime row stay below.
            assert_eq!(iced::advanced::Layout::new(&node).children().count(), 4);
            heights.push(node.bounds().height);
        }
        assert_eq!(heights[0], heights[1]);
        // Art loading predicts row geometry with `card_height`.
        let mut untitled = crate::tests::card("game", wineo_core::runtime::State::Inactive, 60);
        let mut view = app.card(&untitled);
        assert_eq!(
            card_height(&untitled, grid),
            layout(&mut view, Size::new(400.0, 600.0)).bounds().height
        );
        drop(view);
        untitled.display_title = "Game".to_owned();
        let mut view = app.card(&untitled);
        assert_eq!(
            card_height(&untitled, grid),
            layout(&mut view, Size::new(400.0, 600.0)).bounds().height
        );
    }

    fn cards(count: usize) -> Vec<Card> {
        (0..count)
            .map(|index| {
                crate::tests::card(
                    &format!("game-{index:03}"),
                    wineo_core::runtime::State::Inactive,
                    60,
                )
            })
            .collect()
    }

    #[test]
    fn the_grid_lays_out_cards_at_the_zoomed_size() {
        use crate::layout_probe::{bounds_at, layout};
        let mut app = crate::tests::app();
        app.merge(cards(6));
        // At 100% the cards keep 0.36.0's sizes and spacing, and at 150%
        // they scale with the gap and padding unchanged. Both rows are
        // centered: 164 px left over at 100% and 20 px at 150%.
        for (zoom, columns, xs, width, poster) in [
            (100, 5, vec![98.0, 274.0, 450.0, 626.0, 802.0], 160.0, 240.0),
            (150, 4, vec![26.0, 282.0, 538.0, 794.0], 240.0, 360.0),
        ] {
            app.zoom = zoom;
            let grid = app.grid_layout();
            assert_eq!(grid.card_width(), width);
            let height = card_height(&app.cards[0], grid);
            let mut view = app.grid();
            let node = layout(&mut view, Size::new(1060.0, 2000.0));
            for index in 0..6 {
                let card = bounds_at(&node, &[index]);
                let (row, column) = (index / columns, index % columns);
                assert_eq!(card.x, xs[column], "{zoom}% card {index}");
                assert_eq!(card.y, 16.0 + row as f32 * (height + 16.0), "{zoom}%");
                assert_eq!(card.size(), Size::new(width, height), "{zoom}%");
                let frame = bounds_at(&node, &[index, 0]);
                assert_eq!(frame.size(), Size::new(width, poster), "{zoom}%");
                let art = bounds_at(&node, &[index, 0, 0]);
                assert_eq!(art.size(), grid.art_frame(), "{zoom}%");
                assert_eq!(
                    art.position(),
                    frame.position() + iced::Vector::new(2.0, 2.0)
                );
            }
        }
        // 0.36.0's card: a 160 x 240 poster, then the two-line title and
        // the state and playtime row.
        app.zoom = 100;
        let mut view = app.card(&app.cards[0]);
        assert_eq!(
            layout(&mut view, Size::new(400.0, 900.0)).bounds().height,
            card_height(&app.cards[0], GridLayout::default())
        );
    }

    #[test]
    fn card_heights_predict_the_layout_at_every_zoom() {
        use crate::layout_probe::layout;
        use wineo_core::runtime::State;
        let mut app = crate::tests::app();
        let mut titled =
            crate::tests::card("a-very-long-identifier-for-a-game", State::SteamRunning, 60);
        titled.display_title = "Halo: The Master Chief Collection".to_owned();
        titled.playtime_text = Some("1234 hours 56 minutes across many sessions".to_owned());
        let plain = crate::tests::card("game", State::Inactive, 60);
        for zoom in [60, 73, 100, 137, 150, 200] {
            app.zoom = zoom;
            for card in [&plain, &titled] {
                let mut view = app.card(card);
                let built = layout(&mut view, Size::new(800.0, 2000.0)).bounds();
                assert_eq!(
                    built.height,
                    card_height(card, app.grid_layout()),
                    "{zoom}%"
                );
                assert_eq!(built.width, app.grid_layout().card_width(), "{zoom}%");
            }
        }
    }

    #[test]
    fn art_less_tiles_scale_their_title_only() {
        use crate::layout_probe::{bounds_at, layout};
        let mut app = crate::tests::app();
        let card = crate::tests::card("game", wineo_core::runtime::State::Inactive, 60);
        let mut sizes = Vec::new();
        for zoom in [60, 100, 200] {
            app.zoom = zoom;
            let mut view = app.card(&card);
            let node = layout(&mut view, Size::new(800.0, 2000.0));
            // The tile's title, and the title under the poster.
            let tile = bounds_at(&node, &[0, 0, 0, 0, 0]);
            let below = bounds_at(&node, &[1]);
            sizes.push((tile.height, below.height));
        }
        let line = |size: f32| {
            iced::widget::text::LineHeight::default()
                .to_absolute(size.into())
                .0
        };
        assert_eq!(sizes[0].0, line(12.0));
        assert_eq!(sizes[1].0, line(14.0));
        assert_eq!(sizes[2].0, line(18.0));
        assert!(sizes.iter().all(|(_, below)| *below == sizes[1].1));
    }

    /// The library scrollable's viewport and the bounds of the cards with
    /// these ids, in order.
    struct Placed {
        ids: Vec<iced::widget::Id>,
        found: std::sync::Arc<std::sync::Mutex<(Option<iced::Rectangle>, Vec<iced::Rectangle>)>>,
    }

    impl iced::advanced::widget::Operation for Placed {
        fn traverse(
            &mut self,
            operate: &mut dyn FnMut(&mut dyn iced::advanced::widget::Operation),
        ) {
            operate(self);
        }

        fn container(&mut self, id: Option<&iced::widget::Id>, bounds: iced::Rectangle) {
            if id.is_some_and(|id| self.ids.contains(id)) {
                self.found.lock().unwrap().1.push(bounds);
            }
        }

        fn scrollable(
            &mut self,
            id: Option<&iced::widget::Id>,
            bounds: iced::Rectangle,
            _content_bounds: iced::Rectangle,
            _translation: iced::Vector,
            _state: &mut dyn iced::advanced::widget::operation::Scrollable,
        ) {
            if id == Some(&iced::widget::Id::new(SCROLL_ID)) {
                self.found.lock().unwrap().0 = Some(bounds);
            }
        }
    }

    /// The library viewport's width and how many cards the grid put in its
    /// first row, laid out the way the window draws them.
    fn drawn_columns(app: &App) -> (f32, usize) {
        let mut laid = crate::layout_probe::lay_out(app.view(), app.window_size);
        let found = std::sync::Arc::default();
        laid.run(Box::new(Placed {
            ids: app
                .filtered()
                .iter()
                .map(|card| iced::widget::Id::from(format!("library-card:{}", card.name)))
                .collect(),
            found: std::sync::Arc::clone(&found),
        }));
        let (viewport, cards) = std::mem::take(&mut *found.lock().unwrap());
        let viewport = viewport.expect("the library scrollable");
        let first_row = cards.iter().filter(|card| card.y == cards[0].y).count();
        (viewport.width, first_row)
    }

    #[test]
    fn the_grid_and_the_app_agree_on_columns_with_a_scrollbar() {
        use std::time::{Duration, Instant};
        let mut app = crate::tests::app();
        // Enough rows that the scrollbar shows at every zoom here.
        app.merge(cards(120));
        // Viewports one pixel either side of a column boundary, closed and
        // docked: 896 fits five 160 px cards, and 896 more than the dock.
        let closed = [1035.0, 1036.0, 1037.0];
        let docked = [1465.0, 1466.0, 1467.0];
        for zoom in [60, 100, 150, 200] {
            app.zoom = zoom;
            for width in closed {
                let _ = app.window_resized(Size::new(width, 800.0));
                let (viewport, drawn) = drawn_columns(&app);
                assert_eq!(viewport, app.viewport_width, "{zoom}% at {width}");
                assert_eq!(drawn, app.columns(), "{zoom}% at {width}");
            }
        }
        app.zoom = 100;
        let _ = app.window_resized(Size::new(1035.0, 800.0));
        assert_eq!(drawn_columns(&app).1, 4);
        let _ = app.window_resized(Size::new(1036.0, 800.0));
        assert_eq!(drawn_columns(&app).1, 5);
        let _ = app.window_resized(Size::new(1466.0, 800.0));
        let _ = app.update(Message::Select(app.cards[0].name.clone()));
        let _ = app.update(Message::GridTick(
            app.grid_motion.generation(),
            Instant::now() + Duration::from_secs(1),
        ));
        assert!(app.panel_open && !app.grid_motion.active());
        for zoom in [60, 100, 150, 200] {
            app.zoom = zoom;
            for width in docked {
                let _ = app.window_resized(Size::new(width, 800.0));
                let (viewport, drawn) = drawn_columns(&app);
                assert_eq!(viewport, app.viewport_width, "{zoom}% docked at {width}");
                assert_eq!(drawn, app.columns(), "{zoom}% docked at {width}");
            }
        }
        app.zoom = 100;
        let _ = app.window_resized(Size::new(1465.0, 800.0));
        assert_eq!(drawn_columns(&app).1, 4);
        let _ = app.window_resized(Size::new(1466.0, 800.0));
        assert_eq!(drawn_columns(&app).1, 5);
    }

    #[test]
    fn the_window_draws_the_centered_cards_where_the_app_places_them() {
        let mut app = crate::tests::app();
        // Enough rows that the scrollbar shows, so a width it took from the
        // grid would put the cards off the app's places.
        app.merge(cards(120));
        let check = |app: &App, label: &str| {
            let mut laid = crate::layout_probe::lay_out(app.view(), app.window_size);
            let found = std::sync::Arc::default();
            laid.run(Box::new(Placed {
                ids: app
                    .filtered()
                    .iter()
                    .map(|card| iced::widget::Id::from(format!("library-card:{}", card.name)))
                    .collect(),
                found: std::sync::Arc::clone(&found),
            }));
            let (viewport, cards) = std::mem::take(&mut *found.lock().unwrap());
            let viewport = viewport.expect("the library scrollable");
            assert_eq!(viewport.width, app.viewport_width, "{label}");
            let places = app.grid_places();
            assert!(app.grid_shift() > 0.0, "{label}");
            assert_eq!(cards.len(), places.slots.len(), "{label}");
            for (card, slot) in cards.iter().zip(&places.slots) {
                assert_eq!(card.x - viewport.x, slot.x, "{label}");
            }
        };
        for zoom in [60, 100, 150, 200] {
            app.zoom = zoom;
            for width in [1100.0, 1237.0, 1510.0] {
                let _ = app.window_resized(Size::new(width, 800.0));
                check(&app, &format!("{zoom}% at {width}"));
            }
        }
        let _ = app.update(Message::Select(app.cards[0].name.clone()));
        let _ = crate::tests::settle_grid(&mut app);
        assert!(app.panel_open && !app.grid_motion.active());
        for zoom in [60, 100, 150, 200] {
            app.zoom = zoom;
            for width in [1500.0, 1637.0, 1900.0] {
                let _ = app.window_resized(Size::new(width, 800.0));
                check(&app, &format!("{zoom}% docked at {width}"));
            }
        }
    }

    #[test]
    fn context_menu_follows_pointer_and_stays_inside_window() {
        let height = action_menu_height(800.0, 400.0);
        assert_eq!(
            menu_position(
                iced::Point::new(100.0, 200.0),
                Size::new(1200.0, 800.0),
                height,
            ),
            iced::Point::new(104.0, 204.0)
        );
        let position = menu_position(
            iced::Point::new(1199.0, 799.0),
            Size::new(1200.0, 800.0),
            height,
        );
        assert_eq!(position, iced::Point::new(944.0, 308.0));
        assert_eq!(
            menu_position(
                iced::Point::ORIGIN,
                Size::new(100.0, 100.0),
                action_menu_height(100.0, 0.0),
            ),
            iced::Point::new(8.0, 8.0)
        );
    }

    #[test]
    fn context_menu_keeps_close_reachable_for_long_reasons_in_small_windows() {
        let reason = format!("Busy: removing {}", "long-environment-name-".repeat(80));
        let content_height = action_menu_body_height(6, 1, Some(&reason));
        let window = Size::new(800.0, 600.0);
        let height = action_menu_height(window.height, content_height);
        let scroll_height = action_menu_scroll_height(height);
        let position = menu_position(iced::Point::new(799.0, 599.0), window, height);

        assert!(content_height > scroll_height);
        assert!(scroll_height > 0.0);
        assert!(height <= window.height - ACTION_MENU_MARGIN * 2.0);
        assert!(position.y + height <= window.height - ACTION_MENU_MARGIN);
        assert_eq!(height, window.height - ACTION_MENU_MARGIN * 2.0);
        // A tall window still caps it.
        assert_eq!(
            action_menu_height(2000.0, content_height),
            ACTION_MENU_MAX_HEIGHT
        );
    }

    #[test]
    fn context_menu_shrinks_to_its_content_for_native_environments() {
        // Favorite and Hide, Settings, Art, Copy, Check, Clone, Remove.
        let body_height = action_menu_body_height(8, 2, None);
        assert_eq!(action_menu_height(800.0, body_height), 378.0);
    }

    #[test]
    fn a_wine_prefix_menu_fits_without_scrolling_in_an_800_px_window() {
        // Favorite and Hide, Settings, Art, Snapshots, Copy, Run program,
        // Winetricks, Check, Clone, Remove, with three separators.
        let content_height = action_menu_body_height(11, 3, None);
        let height = action_menu_height(800.0, content_height);
        assert_eq!(height, 491.0);
        assert!(action_menu_scroll_height(height) >= content_height);
    }
}
