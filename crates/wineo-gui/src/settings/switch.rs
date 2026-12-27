//! Settings' switches. iced's takes no focus, so this wraps it for Tab.

use iced::Element;
use iced::widget::{Id, toggler};

use crate::Message;

/// A switch under `id`, which Space and Enter flip once Tab lands on it. A
/// locked one isn't a stop. Whatever aligns it goes around it, so the focus
/// ring fits the switch.
pub(super) fn switch<'a>(
    id: impl Into<Id>,
    on: bool,
    toggle: impl Fn(bool) -> Message + 'a,
    locked: bool,
) -> Element<'a, Message> {
    let press = toggle(!on);
    crate::focus_button::keyboard_control(
        toggler(on)
            .on_toggle_maybe((!locked).then_some(toggle))
            .into(),
        !locked,
        id,
        press,
    )
}
