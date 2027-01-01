//! The same physical bounds drive rendering and input, including on a DPI change.
use hibiki::player::{Hit, Player, Pointer};
use winit::{
    dpi::{PhysicalPosition, PhysicalSize},
    event::{ElementState, MouseButton, WindowEvent},
    window::{CursorIcon, Window},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Card {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl Card {
    pub fn layout(size: PhysicalSize<u32>, scale: f64) -> Option<Self> {
        let unit = scale
            .min(4.0)
            .min(size.width as f64 / 360.0)
            .min(size.height as f64 / 128.0);
        if unit < 0.65 {
            return None;
        }
        let width = (456.0 * unit)
            .round()
            .min((size.width as f64 - 32.0 * unit).floor()) as u32;
        Some(Self {
            x: (size.width - width) / 2,
            y: (24.0 * unit).round() as u32,
            width,
            height: (84.0 * unit).round() as u32,
        })
    }

    pub fn px(self, dip: i32) -> i32 {
        (dip as f64 * self.height as f64 / 84.0).round() as i32
    }

    pub fn center(self, hit: Hit) -> i32 {
        self.width as i32
            - self.px(match hit {
                Hit::Previous => 160,
                Hit::Playback => 114,
                Hit::Next => 68,
                Hit::Menu => 28,
                Hit::Drag => unreachable!("the drag area is not a button"),
            })
    }

    pub fn hit(self, point: PhysicalPosition<f64>) -> Option<Hit> {
        let x = point.x - self.x as f64;
        let y = point.y - self.y as f64;
        if !(0.0..self.width as f64).contains(&x) || !(0.0..self.height as f64).contains(&y) {
            return None;
        }
        // The shader rounds the corners using 43% of the half height.
        let radius = self.height as f64 * 0.215;
        let dx = (radius - x.min(self.width as f64 - x)).max(0.0);
        let dy = (radius - y.min(self.height as f64 - y)).max(0.0);
        if dx * dx + dy * dy > radius * radius {
            return None;
        }
        for button in [Hit::Previous, Hit::Playback, Hit::Next, Hit::Menu] {
            let half = self.px(if button == Hit::Playback { 24 } else { 19 }) as f64;
            if (x - self.center(button) as f64).abs() < half
                && (y - self.height as f64 / 2.0).abs() < half
            {
                return Some(button);
            }
        }
        Some(Hit::Drag)
    }
}

pub(super) fn input(
    pointer: &mut Pointer,
    window: &Window,
    player: &Player,
    event: &WindowEvent,
) -> Option<Hit> {
    match event {
        WindowEvent::CursorMoved { position, .. } => motion(pointer, window, Some(*position)),
        WindowEvent::CursorLeft { .. } => motion(pointer, window, None),
        WindowEvent::Focused(false) => pointer.cancel(),
        WindowEvent::MouseInput {
            state,
            button: MouseButton::Left,
            ..
        } => match state {
            ElementState::Pressed => pointer.press(player),
            ElementState::Released => return pointer.release(player),
        },
        _ => {}
    }
    None
}

pub(super) fn motion(
    pointer: &mut Pointer,
    window: &Window,
    position: Option<PhysicalPosition<f64>>,
) {
    let hover =
        position.and_then(|p| Card::layout(window.inner_size(), window.scale_factor())?.hit(p));
    if pointer.hover != hover {
        pointer.hover = hover;
        window.set_cursor(match hover {
            Some(Hit::Drag) => CursorIcon::Grab,
            Some(_) => CursorIcon::Pointer,
            None => CursorIcon::Default,
        });
        window.request_redraw();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hit_regions_follow_the_card_across_dpi_and_resize() {
        for (width, scale) in [(800, 1.0), (640, 1.5), (1920, 2.0)] {
            let card = Card::layout(PhysicalSize::new(width, 450), scale).unwrap();
            let hit = |x: i32, y: i32| card.hit(PhysicalPosition::new(x as f64, y as f64));
            let y = card.y as i32 + card.px(42);
            assert_eq!(hit(0, y), None);
            assert_eq!(hit(card.x as i32, card.y as i32), None);
            assert_eq!(hit(width as i32 / 2, y), Some(Hit::Drag));
            for button in [Hit::Previous, Hit::Playback, Hit::Next, Hit::Menu] {
                assert_eq!(hit(card.x as i32 + card.center(button), y), Some(button));
            }
            assert_eq!(hit(width as i32 / 2, (card.y + card.height) as i32), None);
        }
        assert!(Card::layout(PhysicalSize::new(0, 0), 1.0).is_none());
    }
}
