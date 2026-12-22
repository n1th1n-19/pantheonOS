use ra::Argb;
use slint::platform::software_renderer::{PremultipliedRgbaColor, TargetPixel};

fn color(r: u8, g: u8, b: u8, a: u8) -> PremultipliedRgbaColor {
    PremultipliedRgbaColor {
        red: r,
        green: g,
        blue: b,
        alpha: a,
    }
}

#[test]
fn opaque_color_replaces_the_pixel() {
    let mut p = Argb(0xff10_2030);
    p.blend(color(0xec, 0xeb, 0xe7, 255));
    assert_eq!(p.0, 0xffec_ebe7);
}

#[test]
fn transparent_color_keeps_the_pixel() {
    let mut p = Argb(0xff10_2030);
    p.blend(color(0, 0, 0, 0));
    assert_eq!(p.0, 0xff10_2030);
}

#[test]
fn half_alpha_mixes_halfway() {
    // premultiplied white at alpha 128 over black
    let mut p = Argb(0xff00_0000);
    p.blend(color(128, 128, 128, 128));
    assert_eq!(p.0, 0xff80_8080);
}

#[test]
fn pixels_are_opaque_argb() {
    assert_eq!(Argb::from_rgb(1, 2, 3).0, 0xff01_0203);
}
