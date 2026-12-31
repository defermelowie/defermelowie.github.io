//! QR codes for the drawings of the signs.
use qrcodegen::{QrCode, QrCodeEcc};
use wasm_bindgen::prelude::*;

/// A QR code as an SVG path, without the white border around it.
#[wasm_bindgen(getter_with_clone)]
pub struct Qr {
    /// Width and height, for the `viewBox`.
    pub size: i32,
    /// The `d` attribute: one rectangle for each horizontal run of dark modules.
    pub path: String,
}

/// Error correction level of the QR codes on the real signs.
const ECC: QrCodeEcc = QrCodeEcc::Quartile;

/// For JavaScript: encode a text in the smallest QR code that fits.
#[wasm_bindgen]
pub fn qr(text: &str) -> Result<Qr, JsError> {
    Ok(draw(&QrCode::encode_text(text, ECC)?))
}

fn draw(code: &QrCode) -> Qr {
    let size = code.size();
    let mut path = String::new();
    for y in 0..size {
        let mut x = 0;
        while x < size {
            let start = x;
            while x < size && code.get_module(x, y) { x += 1; }
            if x > start {
                path += &format!("M{start} {y}h{0}v1h-{0}z", x - start);
            } else {
                x += 1;
            }
        }
    }
    Qr { size, path }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_covers_all_dark_modules() {
        let code = QrCode::encode_text("32-71-066-068\nNB 50°59'38\" - OL 5°27'4\"", ECC).unwrap();
        let qr = draw(&code);
        assert_eq!(qr.size, 33); // Same as on the real sign
        let dark = (0..qr.size).flat_map(|y| (0..qr.size).map(move |x| (x, y)))
            .filter(|&(x, y)| code.get_module(x, y)).count() as i32;
        let drawn: i32 = qr.path.split('h').skip(1).step_by(2)
            .map(|s| s.split('v').next().unwrap().parse::<i32>().unwrap()).sum();
        assert_eq!(drawn, dark);
        assert!(qr.path.starts_with("M0 0h7v1h-7z")); // Top of the finder pattern
    }
}
