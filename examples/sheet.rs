//! Puts pictures of pages side by side, smaller, to look at them all at once.
//! Usage: cargo run --example sheet -- out.png columns page.png...

use std::fs::File;

const W: usize = 500;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (out, across, files) = (&args[0], args[1].parse::<usize>().expect("how many side by side"), &args[2..]);
    assert!(across > 0 && !files.is_empty(), "no pages");
    let pages: Vec<(usize, usize, Vec<u8>)> = files.iter().map(|f| {
        let mut d = png::Decoder::new(File::open(f).unwrap_or_else(|e| panic!("{f}: {e}")));
        d.set_transformations(png::Transformations::normalize_to_color8());
        let mut r = d.read_info().unwrap();
        let mut px = vec![0; r.output_buffer_size()];
        let i = r.next_frame(&mut px).unwrap();
        let each = i.color_type.samples();
        let (w, h) = (i.width as usize, i.height as usize);
        // Every pixel is the mean of those it stands for.
        let down = h * W / w;
        let small = (0..W * down).map(|n| {
            let (x0, y0) = (n % W * w / W, n / W * h / down);
            let (x1, y1) = (((n % W + 1) * w / W).max(x0 + 1), ((n / W + 1) * h / down).max(y0 + 1));
            let sum: usize = (y0..y1).flat_map(|y| (x0..x1).map(move |x| (y * w + x) * each)).map(|i| px[i] as usize).sum();
            (sum / ((x1 - x0) * (y1 - y0))) as u8
        }).collect();
        (W, down, small)
    }).collect();
    let (gap, tall) = (8, pages.iter().map(|p| p.1).max().unwrap());
    let (w, h) = (across.min(pages.len()) * (W + gap) + gap, pages.len().div_ceil(across) * (tall + gap) + gap);
    let mut sheet = vec![136u8; w * h];
    for (n, (pw, ph, px)) in pages.iter().enumerate() {
        let (x, y) = (gap + n % across * (W + gap), gap + n / across * (tall + gap));
        for row in 0..*ph {
            sheet[(y + row) * w + x..][..*pw].copy_from_slice(&px[row * pw..][..*pw]);
        }
    }
    let mut e = png::Encoder::new(File::create(out).unwrap(), w as u32, h as u32);
    e.set_color(png::ColorType::Grayscale);
    e.write_header().unwrap().write_image_data(&sheet).unwrap();
}
