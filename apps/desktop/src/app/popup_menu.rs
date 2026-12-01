//! Right-click menus opened from app state instead of from a widget.
//!
//! The timeline and the notes views report a right-click; the app then
//! shows the menu here. It is an egui menu popup, so submenus open
//! on hover like any other egui menu, and it closes only on a press outside
//! the menu (and its submenus) or on Escape. The release of the right-click
//! that opened it never closes it, which made the menu blink before.

use egui::{Context, Id, LayerId, Order, Pos2, Ui};

/// Shows the menu `id` at `pos`. Returns what `add_contents` returned and
/// whether the menu stays open; the caller forgets the menu when it is
/// false.
pub(super) fn show<R>(
    context: &Context,
    id: Id,
    pos: Pos2,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> (Option<R>, bool) {
    // One popup per place, so a right-click somewhere else opens a fresh
    // menu instead of closing this one.
    let popup_id = id.with((pos.x.to_bits(), pos.y.to_bits()));
    let fresh = context.read_response(popup_id).is_none();
    let shown = crate::theme::with_menu_style(context, || {
        egui::Popup::new(
            popup_id,
            context.clone(),
            egui::PopupAnchor::Position(pos),
            LayerId::new(Order::Foreground, id.with("popup-menu-layer")),
        )
        .kind(egui::PopupKind::Menu)
        .layout(egui::Layout::top_down_justified(egui::Align::Min))
        .style(egui::containers::menu::menu_style)
        .open(true)
        .close_behavior(egui::PopupCloseBehavior::IgnoreClicks)
        .show(|ui| {
            ui.set_min_width(200.0);
            add_contents(ui)
        })
    });
    let Some(shown) = shown else {
        return (None, false);
    };

    // A press outside the menu closes it, but not on the frame it opened:
    // that frame still carries the right-click that opened it. Submenus
    // are popups too, so a press on any foreground popup counts as inside.
    let press = context.input(|input| {
        input
            .pointer
            .any_pressed()
            .then(|| input.pointer.interact_pos())
            .flatten()
    });
    let pressed_outside = !fresh
        && press.is_some_and(|at| {
            !shown.response.rect.contains(at)
                && context
                    .layer_id_at(at)
                    .is_none_or(|layer| layer.order != Order::Foreground)
        });
    let stays = !shown.response.should_close() && !pressed_outside;
    (Some(shown.inner), stays)
}

#[cfg(test)]
mod tests {
    use egui::{Event, PointerButton, Pos2, RawInput, Rect, pos2, vec2};

    /// Runs one frame of the menu at a fractional point, as on a scaled
    /// display; returns whether it stays open.
    fn frame(context: &egui::Context, events: Vec<Event>) -> bool {
        let mut stays = false;
        let _ = crate::settled(context.run_pass(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))),
                events,
                ..RawInput::default()
            },
            |context| {
                stays = super::show(
                    context,
                    egui::Id::unique("menu"),
                    pos2(100.3, 100.7),
                    |ui| {
                        let _ = ui.button("Item");
                    },
                )
                .1;
            },
        ));
        stays
    }

    fn button(at: Pos2, button: PointerButton, pressed: bool) -> Event {
        Event::PointerButton {
            pos: at,
            button,
            pressed,
            modifiers: egui::Modifiers::NONE,
        }
    }

    #[test]
    fn the_right_click_that_opens_the_menu_does_not_close_it() {
        let context = egui::Context::default();
        let at = pos2(100.3, 100.7);
        // The release of the right-click arrives on the frame it opens.
        assert!(frame(
            &context,
            vec![
                Event::PointerMoved(at),
                button(at, PointerButton::Secondary, true),
                button(at, PointerButton::Secondary, false),
            ],
        ));
        assert!(frame(&context, Vec::new()));
        assert!(frame(&context, Vec::new()));
        // A press outside closes it.
        let away = pos2(600.0, 500.0);
        assert!(!frame(
            &context,
            vec![
                Event::PointerMoved(away),
                button(away, PointerButton::Primary, true)
            ],
        ));
    }

    #[test]
    fn escape_closes_the_menu() {
        let context = egui::Context::default();
        assert!(frame(&context, Vec::new()));
        assert!(!frame(
            &context,
            vec![Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        ));
    }
}
