//! Gremlin packs: a folder of pictures plus a small `pack.toml`.

use include_dir::{include_dir, Dir};
use serde::Deserialize;
use std::{collections::HashMap, path::Path};

static BUILT_IN: Dir = include_dir!("$CARGO_MANIFEST_DIR/../packs");
/// Lines every gremlin can say, unless the pack has its own.
const COMMON_LINES: &str = include_str!("lines.toml");

/// Every move he knows. Only `idle` and `walk` are needed; the rest fall back.
pub const MOVES: [(&str, &str); 21] = [
    ("idle", "idle"),
    ("walk", "idle"),
    ("climb", "walk"),
    ("nap", "sleepy"),
    ("fall", "idle"),
    ("tumble", "fall"),
    ("land", "idle"),
    ("held", "fall"),
    ("steal", "walk"),
    ("bored", "idle"),
    ("sleepy", "idle"),
    ("angry", "idle"),
    ("happy", "idle"),
    ("sit", "idle"),
    ("dance", "happy"),
    ("cover", "angry"),
    ("watch", "sit"),
    ("game", "sit"),
    ("laptop", "sit"),
    ("juggle", "happy"),
    ("eat", "sit"),
];

const MAX_FRAMES: usize = 60;
const MAX_PICTURE: u32 = 1024;
const MAX_BYTES: u64 = 4 * 1024 * 1024;

/// Hats he can wear: the name of the picture in `ui/hats`, and what the menu says.
pub const HATS: [(&str, &str); 6] = [
    ("santa", "Santa hat"),
    ("party", "Party hat"),
    ("crown", "Crown"),
    ("tophat", "Top hat"),
    ("wizard", "Wizard hat"),
    ("propeller", "Propeller hat"),
];

#[derive(Deserialize)]
struct PackFile {
    name: String,
    size: u32,
    feet: f64,
    wall: Option<f64>,
    hand: Option<[f64; 2]>,
    favorite: Option<String>,
    hat_size: Option<f64>,
    moves: HashMap<String, MoveFile>,
    #[serde(default)]
    says: HashMap<String, Vec<String>>,
}

#[derive(Deserialize)]
struct MoveFile {
    frames: usize,
    fps: f64,
    #[serde(rename = "loop", default = "yes")]
    looped: bool,
    #[serde(default)]
    hat: Vec<[f64; 3]>,
}

fn yes() -> bool {
    true
}

pub struct Move {
    pub frames: usize,
    pub fps: f64,
    pub looped: bool,
    /// Where a hat sits in each picture. See `Move::hat`.
    hat: Vec<[f64; 3]>,
    pictures: Vec<Picture>,
}

impl Move {
    /// The middle of the hat's brim in this picture (parts of the picture, from 0 to 1), and
    /// how far his head is tilted. With fewer spots than pictures, the last one is for the rest.
    pub fn hat(&self, i: usize) -> Option<[f64; 3]> {
        self.hat.get(i).or(self.hat.last()).copied()
    }
}

struct Picture {
    png: Vec<u8>,
    solid: Vec<bool>,
}

/// Width of the little map that remembers which parts of a picture are solid.
const GRID: usize = 64;

pub struct Pack {
    pub name: String,
    size: f64,
    feet: f64,
    wall: f64,
    hand: (f64, f64),
    /// The snack he likes best.
    pub favorite: String,
    /// How wide a hat is on his head, as a part of the picture.
    pub hat_size: f64,
    moves: HashMap<String, Move>,
    says: HashMap<String, Vec<String>>,
}

impl Pack {
    /// The asked move, or the closest one this pack has.
    pub fn find(&self, name: &str) -> (&str, &Move) {
        let mut name = name;
        loop {
            if let Some((k, m)) = self.moves.get_key_value(name) {
                return (k, m);
            }
            name = MOVES.iter().find(|m| m.0 == name).map_or("idle", |m| m.1);
        }
    }

    pub fn moves(&self) -> impl Iterator<Item = (&String, &Move)> {
        self.moves.iter()
    }

    pub fn png(&self, name: &str, i: usize) -> Option<&[u8]> {
        Some(&self.moves.get(name)?.pictures.get(i)?.png)
    }

    /// Is his picture solid here? `u` and `v` go from 0 to 1.
    pub fn solid(&self, name: &str, i: usize, u: f64, v: f64) -> bool {
        if !(0.0..1.0).contains(&u) || !(0.0..1.0).contains(&v) {
            return false;
        }
        let at = (v * GRID as f64) as usize * GRID + (u * GRID as f64) as usize;
        self.moves.get(name).and_then(|m| m.pictures.get(i)).is_some_and(|p| p.solid[at])
    }

    /// Feet height as a part of the picture (0 is the top, 1 the bottom).
    pub fn feet(&self) -> f64 {
        self.feet / self.size
    }

    /// Where he holds a snack, as parts of the picture, when he looks right.
    pub fn hand(&self) -> (f64, f64) {
        self.hand
    }

    /// How far in front of his middle his hands touch a wall.
    pub fn wall_offset(&self) -> f64 {
        self.wall / self.size - 0.5
    }

    pub fn lines(&self, topic: &str) -> &[String] {
        self.says.get(topic).map_or(&[], |v| v)
    }

    fn build(text: &str, read: impl Fn(&str) -> Result<Vec<u8>, String>) -> Result<Self, String> {
        let file: PackFile = toml::from_str(text).map_err(|e| format!("pack.toml: {e}"))?;
        if file.size == 0 || file.size > MAX_PICTURE {
            return Err(format!("size must be from 1 to {MAX_PICTURE}"));
        }
        let size = f64::from(file.size);
        let wall = file.wall.unwrap_or(size * 0.74);
        if !(0.0..=size).contains(&file.feet) || !(0.0..=size).contains(&wall) {
            return Err("feet and wall must be inside the picture".into());
        }
        let hand = file.hand.map_or((0.6, 0.6), |[x, y]| ((x / size).clamp(0.0, 1.0), (y / size).clamp(0.0, 1.0)));
        let favorite = file.favorite.unwrap_or_else(|| "cookie".into());
        let hat_size = (file.hat_size.unwrap_or(size / 3.0) / size).clamp(0.05, 1.0);
        let mut moves = HashMap::new();
        for (name, m) in file.moves {
            // Only known names, so a pack can never point at some other file.
            if !MOVES.iter().any(|k| k.0 == name) {
                return Err(format!("\"{name}\" is not a move he knows"));
            }
            if m.frames == 0 || m.frames > MAX_FRAMES || !(0.1..=60.0).contains(&m.fps) {
                return Err(format!("{name}: use 1 to {MAX_FRAMES} frames and 0.1 to 60 fps"));
            }
            let pictures = (1..=m.frames)
                .map(|i| {
                    let f = format!("{name}_{i}.png");
                    let png = read(&f).map_err(|e| format!("{f}: {e}"))?;
                    let solid = solid_map(&png, file.size).map_err(|e| format!("{f}: {e}"))?;
                    Ok(Picture { png, solid })
                })
                .collect::<Result<_, String>>()?;
            let hat = m.hat.iter().map(|[x, y, tilt]| [(x / size).clamp(0.0, 1.0), (y / size).clamp(0.0, 1.0), tilt.clamp(-360.0, 360.0)]).collect();
            moves.insert(name, Move { frames: m.frames, fps: m.fps, looped: m.looped, hat, pictures });
        }
        for need in ["idle", "walk"] {
            if !moves.contains_key(need) {
                return Err(format!("the \"{need}\" move is missing"));
            }
        }
        let mut says: HashMap<String, Vec<String>> = toml::from_str(COMMON_LINES).expect("lines.toml is ours");
        for (k, mut v) in file.says {
            v.retain(|s| !s.trim().is_empty());
            v.iter_mut().for_each(|s| *s = s.chars().take(120).collect());
            says.insert(k, v);
        }
        Ok(Self { name: file.name.chars().take(40).collect(), size, feet: file.feet, wall, hand, favorite, hat_size, moves, says })
    }
}

fn solid_map(png: &[u8], size: u32) -> Result<Vec<bool>, String> {
    let mut d = png::Decoder::new(std::io::Cursor::new(png));
    d.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
    let mut r = d.read_info().map_err(|e| e.to_string())?;
    let (w, h) = (r.info().width, r.info().height);
    if w != size || h != size {
        return Err(format!("the picture is {w}x{h}, but pack.toml says {size}x{size}"));
    }
    let mut buf = vec![0; r.output_buffer_size().ok_or("too big")?];
    let info = r.next_frame(&mut buf).map_err(|e| e.to_string())?;
    let (n, row) = (info.color_type.samples(), info.line_size);
    let step = f64::from(size) / GRID as f64;
    Ok((0..GRID * GRID)
        .map(|i| {
            let at = |k: usize| ((k as f64 + 0.5) * step) as usize;
            buf[at(i / GRID) * row + at(i % GRID) * n + n - 1] > 40
        })
        .collect())
}

pub fn built_in(id: &str) -> Result<Pack, String> {
    let dir = BUILT_IN.get_dir(id).ok_or("no such pack")?;
    let read = |f: &str| {
        dir.get_file(format!("{id}/{f}")).map(|f| f.contents().to_vec()).ok_or_else(|| "missing".to_string())
    };
    let text = String::from_utf8(read("pack.toml")?).map_err(|e| e.to_string())?;
    Pack::build(&text, read)
}

fn from_folder(dir: &Path) -> Result<Pack, String> {
    let read = |f: &str| {
        let p = dir.join(f);
        let size = std::fs::metadata(&p).map_err(|e| e.to_string())?.len();
        if size > MAX_BYTES {
            return Err("file is over 4 MB".into());
        }
        std::fs::read(p).map_err(|e| e.to_string())
    };
    let text = String::from_utf8(read("pack.toml")?).map_err(|e| e.to_string())?;
    Pack::build(&text, read)
}

/// Packs added by the user are called "my:<folder>".
pub fn load(id: &str, packs_dir: &Path) -> Result<Pack, String> {
    match id.strip_prefix("my:") {
        Some(folder) if list_folders(packs_dir).iter().any(|f| f == folder) => from_folder(&packs_dir.join(folder)),
        Some(_) => Err("the pack folder is gone".into()),
        None => built_in(id),
    }
}

fn list_folders(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().join("pack.toml").is_file())
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    v.sort();
    v
}

/// All packs as (id, name).
pub fn list(packs_dir: &Path) -> Vec<(String, String)> {
    #[derive(Deserialize)]
    struct Name {
        name: String,
    }
    let name = |text: &str, or: &str| toml::from_str::<Name>(text).map_or(or.to_string(), |n| n.name.chars().take(40).collect());
    let mut out: Vec<_> = BUILT_IN
        .dirs()
        .filter_map(|d| {
            let id = d.path().to_str()?;
            Some((id.to_string(), name(d.get_file(format!("{id}/pack.toml"))?.contents_utf8()?, id)))
        })
        .collect();
    out.sort_by(|a, b| a.1.cmp(&b.1));
    out.extend(list_folders(packs_dir).into_iter().map(|f| {
        let text = std::fs::read_to_string(packs_dir.join(&f).join("pack.toml")).unwrap_or_default();
        (format!("my:{f}"), name(&text, &f))
    }));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_built_in_pack_works() {
        let all = list(Path::new("/nope"));
        assert_eq!(all.len(), 5);
        for (id, _) in all {
            let p = built_in(&id).unwrap_or_else(|e| panic!("{id}: {e}"));
            assert_eq!(p.moves.len(), MOVES.len(), "{id}");
            for (name, m) in p.moves() {
                assert_eq!(m.hat.len(), m.frames, "{id} {name}: a hat for every picture");
            }
            assert!(p.solid("idle", 0, 0.5, 0.6) && !p.solid("idle", 0, 0.01, 0.01), "{id}");
        }
    }

    #[test]
    fn small_packs_fall_back() {
        let png = built_in("ghost").unwrap().png("idle", 0).unwrap().to_vec();
        let toml = "name='Tiny'\nsize=256\nfeet=238\n[moves.idle]\nframes=1\nfps=1\n[moves.walk]\nframes=1\nfps=1\n[says]\nhello=['yo']";
        let p = Pack::build(toml, |_| Ok(png.clone())).unwrap();
        assert_eq!(p.find("climb").0, "walk");
        assert_eq!(p.find("cover").0, "idle");
        assert_eq!(p.lines("hello"), ["yo"]);
        assert!(p.find("idle").1.hat(0).is_none(), "no head known, so no hat");
        assert!(!p.lines("held").is_empty());
    }

    #[test]
    fn bad_packs_say_what_is_wrong() {
        let e = |t: &str| Pack::build(t, |_| Err("missing".into())).err().unwrap();
        assert!(e("name='x'\nsize=256\nfeet=1\n[moves.'../../secret']\nframes=1\nfps=1").contains("not a move"));
        assert!(e("name='x'\nsize=256\nfeet=1\n[moves.idle]\nframes=1\nfps=1").contains("idle_1.png"));
        assert!(e("name='x'\nsize=99999\nfeet=1\n[moves]").contains("size"));
    }
}
