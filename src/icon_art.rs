// Vorbesc application icon.
//
// The window and executable icons use the same mark as the brand square in the
// title bar: a blue rounded square with a white V. The artwork is generated
// here so there is no binary asset to keep in sync, and both `main.rs` (window
// icon) and `build.rs` (embedded `.ico`) call the same routine.

const BLUE: [u8; 3] = [0x25, 0x63, 0xEB];
const WHITE: [u8; 3] = [0xFF, 0xFF, 0xFF];

/// Renders the icon at `size` × `size` pixels as straight RGBA bytes.
pub fn rgba(size: usize) -> Vec<u8> {
    let size = size.max(16);
    let scale = size as f32 / 256.0;
    let mut pixels = vec![0u8; size * size * 4];
    let v = [(90.0, 84.0), (128.0, 178.0), (166.0, 84.0)];

    for py in 0..size {
        for px in 0..size {
            let x = (px as f32 + 0.5) / scale;
            let y = (py as f32 + 0.5) / scale;
            let background = rounded_square(x, y, 128.0, 128.0, 112.0, 56.0);
            if background <= 0.0 {
                continue;
            }
            let stroke = v_shape(x, y, v, 14.0).clamp(0.0, 1.0);
            let index = (py * size + px) * 4;
            for channel in 0..3 {
                let base = BLUE[channel] as f32;
                let top = WHITE[channel] as f32;
                pixels[index + channel] = (base + (top - base) * stroke).round() as u8;
            }
            pixels[index + 3] = (background * 255.0).round() as u8;
        }
    }

    pixels
}

/// Coverage of a rounded square centred on `(cx, cy)` with half extents
/// `half` and corner radius `radius`, antialiased over one pixel.
fn rounded_square(x: f32, y: f32, cx: f32, cy: f32, half: f32, radius: f32) -> f32 {
    let qx = (x - cx).abs() - (half - radius);
    let qy = (y - cy).abs() - (half - radius);
    let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    let inside = qx.max(qy).min(0.0);
    let distance = outside + inside - radius;
    (0.5 - distance).clamp(0.0, 1.0)
}

/// Coverage of a thick polyline (the V), with rounded caps and joins.
fn v_shape(x: f32, y: f32, points: [(f32, f32); 3], half_width: f32) -> f32 {
    let distance = segment_distance(x, y, points[0], points[1])
        .min(segment_distance(x, y, points[1], points[2]))
        - half_width;
    (0.5 - distance).clamp(0.0, 1.0)
}

fn segment_distance(x: f32, y: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
    let abx = b.0 - a.0;
    let aby = b.1 - a.1;
    let apx = x - a.0;
    let apy = y - a.1;
    let length_squared = abx * abx + aby * aby;
    let t = if length_squared <= f32::EPSILON {
        0.0
    } else {
        ((apx * abx + apy * aby) / length_squared).clamp(0.0, 1.0)
    };
    let dx = apx - abx * t;
    let dy = apy - aby * t;
    (dx * dx + dy * dy).sqrt()
}
