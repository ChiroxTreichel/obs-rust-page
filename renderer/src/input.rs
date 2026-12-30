use page_protocol::Event;
use servo::{
    DevicePoint, InputEvent, Key, KeyState, KeyboardEvent, Modifiers, MouseButtonAction,
    MouseButtonEvent, MouseLeftViewportEvent, MouseMoveEvent, NamedKey, WheelDelta, WheelEvent,
    WheelMode,
};

fn modifiers(bits: u32) -> Modifiers {
    let mut m = Modifiers::empty();
    for (bit, flag) in [
        (1, Modifiers::CAPS_LOCK),
        (2, Modifiers::SHIFT),
        (4, Modifiers::CONTROL),
        (8, Modifiers::ALT),
        (128, Modifiers::META),
        (256, Modifiers::NUM_LOCK),
    ] {
        m.set(flag, bits & bit != 0);
    }
    m
}

// Native OBS interaction uses Win32 virtual keys or X11 keysyms.
fn key(v: u32, text: String) -> Key {
    use NamedKey::*;
    if !text.is_empty() && !text.chars().any(char::is_control) {
        return Key::Character(text);
    }
    Key::Named(match v {
        8 | 0xff08 => Backspace,
        9 | 0xff09 => Tab,
        13 | 0xff0d | 0xff8d => Enter,
        27 | 0xff1b => Escape,
        33 | 0xff55 => PageUp,
        34 | 0xff56 => PageDown,
        35 | 0xff57 => End,
        36 | 0xff50 => Home,
        37 | 0xff51 => ArrowLeft,
        38 | 0xff52 => ArrowUp,
        39 | 0xff53 => ArrowRight,
        40 | 0xff54 => ArrowDown,
        45 | 0xff63 => Insert,
        46 | 0xffff => Delete,
        16 | 0xffe1 | 0xffe2 => Shift,
        17 | 0xffe3 | 0xffe4 => Control,
        18 | 0xffe9 | 0xffea => Alt,
        _ => Unidentified,
    })
}

pub fn convert(event: Event) -> Option<InputEvent> {
    let point = |x: i32, y: i32| DevicePoint::new(x as f32, y as f32).into();
    Some(match event {
        Event::Move(_, _, true) => InputEvent::MouseLeftViewport(MouseLeftViewportEvent {
            focus_moving_to_another_iframe: false,
        }),
        Event::Move(x, y, false) => InputEvent::MouseMove(MouseMoveEvent::new(point(x, y))),
        Event::Button(x, y, b, up) => InputEvent::MouseButton(MouseButtonEvent::new(
            if up {
                MouseButtonAction::Up
            } else {
                MouseButtonAction::Down
            },
            b.into(),
            point(x, y),
        )),
        Event::Wheel(x, y, dx, dy, m) => InputEvent::Wheel(WheelEvent::new(
            WheelDelta {
                x: -(dx as f64),
                y: -(dy as f64),
                z: 0.,
                mode: WheelMode::DeltaPixel,
            },
            point(x, y),
            modifiers(m),
        )),
        Event::Key(v, m, text, up) => {
            let mut k = KeyboardEvent::from_state_and_key(
                if up { KeyState::Up } else { KeyState::Down },
                key(v, text),
            );
            k.event.modifiers = modifiers(m);
            InputEvent::Keyboard(k)
        }
        _ => return None,
    })
}
