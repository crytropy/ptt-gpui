use std::path::PathBuf;
use std::process::Command;

use bbs_app::titled_window::TITLE_BAR_HEIGHT;
use gpui::AsyncApp;
use image::{RgbaImage, imageops};
use windows::Win32::Foundation::{LPARAM, RECT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    SendMessageW, USER_DEFAULT_SCREEN_DPI, WM_DPICHANGED,
};

use crate::test_window::TestWindow;

const LARGEST_ROUNDING_DIFFERENCE: u8 = 1;

fn move_to_a_screen_at(window: &TestWindow, scale: f32, ratio: f32) {
    let dpi = (USER_DEFAULT_SCREEN_DPI as f32 * scale) as usize;
    let outer = window.outer();
    let scaled = |length: i32| (length as f32 * ratio).round() as i32;
    let suggested = RECT {
        right: outer.left + scaled(outer.right - outer.left),
        bottom: outer.top + scaled(outer.bottom - outer.top),
        ..outer
    };
    unsafe {
        SendMessageW(
            window.win32,
            WM_DPICHANGED,
            Some(WPARAM(dpi << 16 | dpi)),
            Some(LPARAM(&raw const suggested as isize)),
        );
    }
}

fn window_that_never_moved(scale: f32, (width, height): (u32, u32)) -> RgbaImage {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("never-moved-{scale}-{width}x{height}.png"));
    let status = Command::new(env!("CARGO_BIN_EXE_ptt-screenshot"))
        .args(["--scale", &scale.to_string()])
        .args(["--size", &format!("{width}x{height}")])
        .arg("--below-title-bar")
        .arg(&path)
        .status()
        .unwrap();
    assert!(status.success());
    image::open(&path).unwrap().into_rgba8()
}

fn largest_difference(left: &RgbaImage, right: &RgbaImage) -> u8 {
    assert_eq!(left.dimensions(), right.dimensions());
    left.iter()
        .zip(right.iter())
        .map(|(left, right)| left.abs_diff(*right))
        .max()
        .unwrap()
}

pub async fn the_grid_is_the_same_after_moving_between_screens(cx: &mut AsyncApp) {
    let window = TestWindow::open_hidden(cx).await;
    let mut current = window.scaled(100.0) as f32 / 100.0;
    for scale in [1.0, 1.5, 1.0, 1.25, 2.0, 1.5] {
        move_to_a_screen_at(&window, scale, scale / current);
        current = scale;
        let picture = window.picture(cx);
        let never_moved = window_that_never_moved(scale, picture.dimensions());
        let title_bar = (TITLE_BAR_HEIGHT * scale) as u32;
        let (width, height) = (picture.width(), picture.height() - title_bar);
        let grid_in = |picture: &RgbaImage| {
            imageops::crop_imm(picture, 0, title_bar, width, height).to_image()
        };
        let difference = largest_difference(&grid_in(&picture), &grid_in(&never_moved));
        println!("moved to {scale}: grid {width}x{height}, largest difference {difference}");
        assert!(difference <= LARGEST_ROUNDING_DIFFERENCE);
    }
}
