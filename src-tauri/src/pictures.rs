//! What is on the pictures he brings: his own drawings, and photos the user picked for him.
//! Those are small copies in his own folder. He never looks around, and never touches the
//! real photos.

use crate::{
    gift,
    home::Gremlin,
    pack::{self, Pack},
};
use image::{imageops::FilterType, metadata::Orientation, DynamicImage, ImageDecoder, ImageReader, Limits, Rgb, RgbImage};
use std::path::{Path, PathBuf};

/// He keeps this many photos at most.
pub const MOST: usize = 30;
/// The copies are at most this many pixels wide and tall.
const COPY: u32 = 900;
/// The kinds of photo he can read.
pub const KINDS: [&str; 5] = ["jpg", "jpeg", "png", "webp", "gif"];

const EDGE: f64 = 8.0;
/// Windows does not like tiny windows.
const LEAST: f64 = 140.0;

/// Everything the page needs to draw one picture. `ui/gift.js` and `ui/style.css` count on
/// the sizes, which are for a normal screen.
#[derive(Clone, Debug, serde::Serialize)]
pub struct Card {
    /// The address of the picture on it.
    pub src: String,
    /// The words on a drawing. Photos have none.
    pub words: Option<String>,
    /// Which color of paper a drawing has.
    pub paper: usize,
    pub wide: f64,
    pub tall: f64,
    #[serde(skip)]
    pub file: Option<PathBuf>,
}

fn folder(dir: &Path) -> PathBuf {
    dir.join("pictures")
}

/// The copies he has.
pub fn photos(dir: &Path) -> Vec<PathBuf> {
    let all = std::fs::read_dir(folder(dir)).into_iter().flatten().flatten().map(|e| e.path());
    all.filter(|p| p.extension().is_some_and(|e| e == "jpg")).collect()
}

/// Throws away his copies.
pub fn forget(dir: &Path) {
    for p in photos(dir) {
        let _ = std::fs::remove_file(p);
    }
}

/// Makes a small copy of a photo.
pub fn keep(dir: &Path, photo: &Path) -> Result<(), String> {
    let e = |e: &dyn std::fmt::Display| e.to_string();
    let mut reader = ImageReader::open(photo).and_then(|r| r.with_guessed_format()).map_err(|x| e(&x))?;
    let mut limits = Limits::default();
    (limits.max_image_width, limits.max_image_height) = (Some(20_000), Some(20_000));
    reader.limits(limits);
    let mut decoder = reader.into_decoder().map_err(|x| e(&x))?;
    // Phones save photos on their side, with a note that says how to turn them.
    let turn = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let mut img = DynamicImage::from_decoder(decoder).map_err(|x| e(&x))?;
    if img.width().max(img.height()) > COPY {
        img = img.resize(COPY, COPY, FilterType::Triangle);
    }
    img.apply_orientation(turn);
    // See-through parts become white, like paper.
    let img = img.into_rgba8();
    let flat = RgbImage::from_fn(img.width(), img.height(), |x, y| {
        let [r, g, b, a] = img.get_pixel(x, y).0;
        let on_white = |c: u8| ((u32::from(c) * u32::from(a) + 255 * (255 - u32::from(a))) / 255) as u8;
        Rgb([on_white(r), on_white(g), on_white(b)])
    });
    let dir = folder(dir);
    std::fs::create_dir_all(&dir).map_err(|x| e(&x))?;
    flat.save(dir.join(format!("{:016x}.jpg", fastrand::u64(..)))).map_err(|x| e(&x))
}

/// Pick the next thing to bring. Never the same photo twice in a row, if he has more.
pub fn next(dir: &Path, him: &Gremlin, last: Option<&Path>) -> Card {
    let mut mine = photos(dir);
    if mine.len() > 1 {
        mine.retain(|p| Some(p.as_path()) != last);
    }
    if !mine.is_empty() && fastrand::usize(..3) > 0 {
        if let Some(card) = photo(mine.swap_remove(fastrand::usize(..mine.len()))) {
            return card;
        }
    }
    drawing(&him.pack, him.pack_no)
}

fn photo(file: PathBuf) -> Option<Card> {
    let (w, h) = image::image_dimensions(&file).ok()?;
    let (w, h) = (f64::from(w), f64::from(h));
    let k = (240.0 / w).min(260.0 / h).min(1.0);
    // The page puts a white edge around it, like a printed photo.
    let wide = (w * k).max(LEAST) + 2.0 * EDGE;
    let tall = (h * k).max(LEAST) + 3.0 * EDGE;
    // The name is only there so the page never shows an old picture again.
    let src = format!("photo~{}", file.file_stem()?.to_str()?);
    Some(Card { src, words: None, paper: 0, wide, tall, file: Some(file) })
}

fn drawing(pack: &Pack, no: u32) -> Card {
    let (pose, words) = gift::drawing(pack);
    Card { src: format!("{no}~{}~0", pack::MOVES[pose].0), words: Some(words), paper: fastrand::usize(..4), wide: 180.0, tall: 206.0, file: None }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_small_copies_only() {
        let dir = std::env::temp_dir().join(format!("grumble-pictures-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let real = dir.join("holiday.png");
        image::RgbaImage::from_pixel(2000, 1000, image::Rgba([255, 0, 0, 0])).save(&real).unwrap();
        let before = std::fs::read(&real).unwrap();
        keep(&dir, &real).unwrap();
        let mine = photos(&dir);
        assert_eq!(mine.len(), 1);
        let copy = image::open(&mine[0]).unwrap().into_rgb8();
        assert_eq!(copy.dimensions(), (900, 450));
        assert!(copy.get_pixel(5, 5).0.iter().all(|c| *c > 250), "see-through is white");
        let card = photo(mine[0].clone()).unwrap();
        assert_eq!((card.wide, card.tall), (256.0, 164.0));

        std::fs::write(dir.join("fake.jpg"), "not a photo").unwrap();
        assert!(keep(&dir, &dir.join("fake.jpg")).is_err());
        forget(&dir);
        assert!(photos(&dir).is_empty());
        assert_eq!(std::fs::read(&real).unwrap(), before, "the real photo is never touched");
        assert!(dir.join("fake.jpg").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
