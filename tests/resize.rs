#![allow(clippy::needless_pass_by_value)]

use std::io::Cursor;

use betterusebot::core::private::Size;
use betterusebot::resize::{Failure, MAX_BYTES, MAX_SIDE, clamp_output, crop_box, render};
use image::{DynamicImage, ImageFormat, Rgb, RgbImage, Rgba, RgbaImage};

fn png(image: DynamicImage) -> Vec<u8> {
    let mut out = Vec::new();
    image.write_to(&mut Cursor::new(&mut out), ImageFormat::Png).expect("png encodes");
    out
}

fn decoded(bytes: &[u8]) -> RgbImage {
    image::load_from_memory_with_format(bytes, ImageFormat::Jpeg).expect("output is a jpeg").into_rgb8()
}

fn exact(width: u32, height: u32) -> Size {
    Size::Exact { width, height }
}

fn ratio(a: u32, b: u32) -> Size {
    Size::Ratio { a, b }
}

#[test]
fn crop_keeps_the_largest_centred_region_of_the_target_aspect() {
    assert_eq!(crop_box((40, 20), (20, 20)), (10, 0, 20, 20));
    assert_eq!(crop_box((20, 40), (20, 20)), (0, 10, 20, 20));
    assert_eq!(crop_box((1920, 1080), (640, 360)), (0, 0, 1920, 1080));
    assert_eq!(crop_box((100, 100), (16, 9)), (0, 22, 100, 56));
    assert_eq!(crop_box((1, 1), (1, 2)), (0, 0, 1, 1));
    assert_eq!(crop_box((7, 3), (1, 1)), (2, 0, 3, 3));
}

#[test]
fn output_is_scaled_down_only_when_telegram_or_memory_needs_it() {
    assert_eq!(clamp_output((640, 360)), (640, 360));
    assert_eq!(clamp_output((0, 0)), (1, 1));
    let (w, h) = clamp_output((10_000, 17_778));
    assert!(w + h <= 10_000 && u64::from(w) * u64::from(h) <= 25_000_000, "{w}x{h}");
    let aspect = |w: u32, h: u32| f64::from(w) / f64::from(h);
    assert!((aspect(w, h) - aspect(10_000, 17_778)).abs() < 0.01);
}

#[test]
fn exact_size_fills_the_target_from_the_centre() {
    let mut source = RgbImage::new(40, 20);
    for (x, _, pixel) in source.enumerate_pixels_mut() {
        *pixel = match x {
            0..=9 => Rgb([255, 0, 0]),
            10..=29 => Rgb([0, 255, 0]),
            _ => Rgb([0, 0, 255]),
        };
    }
    let out = render(&png(DynamicImage::ImageRgb8(source)), exact(20, 20)).expect("renders");
    let out = decoded(&out);
    assert_eq!(out.dimensions(), (20, 20));
    for (x, y) in [(0, 10), (10, 10), (19, 10), (10, 0), (10, 19)] {
        let [r, g, b] = out.get_pixel(x, y).0;
        assert!(g > 200 && r < 60 && b < 60, "({x}, {y}) is {r},{g},{b}");
    }
}

#[test]
fn exact_size_enlarges_a_small_image() {
    let out = render(&png(DynamicImage::ImageRgb8(RgbImage::from_pixel(1, 1, Rgb([10, 200, 30])))), exact(640, 360));
    assert_eq!(decoded(&out.expect("renders")).dimensions(), (640, 360));
}

#[test]
fn ratio_keeps_the_width_and_sets_the_height() {
    let source = || png(DynamicImage::ImageRgb8(RgbImage::from_pixel(1, 1, Rgb([10, 200, 30]))));
    let out = |a, b| decoded(&render(&source(), ratio(a, b)).expect("renders")).dimensions();
    assert_eq!(out(16, 9), (1, 1));
    assert_eq!(out(1, 1), (1, 1));
    assert_eq!(out(9, 16), (1, 2));

    let wide = png(DynamicImage::ImageRgb8(RgbImage::from_pixel(160, 100, Rgb([10, 200, 30]))));
    assert_eq!(decoded(&render(&wide, ratio(16, 9)).expect("renders")).dimensions(), (160, 90));
    assert_eq!(decoded(&render(&wide, ratio(9, 16)).expect("renders")).dimensions(), (160, 284));
}

#[test]
fn transparency_is_drawn_on_white() {
    let source = RgbaImage::from_pixel(8, 8, Rgba([255, 0, 0, 0]));
    let out = decoded(&render(&png(DynamicImage::ImageRgba8(source)), exact(8, 8)).expect("renders"));
    assert!(out.pixels().all(|p| p.0.iter().all(|&c| c > 240)));
}

#[test]
fn files_that_are_not_images_or_are_too_big_fail_with_a_reason() {
    assert_eq!(render(b"not an image at all", exact(10, 10)), Err(Failure::Unsupported));
    assert_eq!(render(&[], exact(10, 10)), Err(Failure::Unsupported));
    let big = vec![0_u8; usize::try_from(MAX_BYTES).unwrap() + 1];
    assert_eq!(render(&big, exact(10, 10)), Err(Failure::FileTooLarge));
    let wide = png(DynamicImage::ImageRgb8(RgbImage::new(MAX_SIDE + 1, 1)));
    assert_eq!(render(&wide, exact(10, 10)), Err(Failure::ImageTooLarge));
    assert!(Failure::ImageTooLarge.reason().len() < 200);
}
