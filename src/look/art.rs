use ferritron::gpu_view::fng::{
    Color, CpuRenderer, FontQuery, Fonts, Generic, Point, Scene, TextStyle,
};
use std::{
    collections::{HashMap, VecDeque},
    sync::{Arc, OnceLock},
};

#[derive(Clone, Debug)]
pub struct Sprite {
    pub w: i32,
    pub h: i32,
    pub dots: Vec<u8>,
    pub(crate) y_offset: i32,
}
impl Sprite {
    fn rows(rows: &[&str]) -> Self {
        let w = rows.iter().map(|r| r.len()).max().unwrap_or(0);
        let mut dots = vec![0; w * rows.len()];
        for (y, row) in rows.iter().enumerate() {
            for (x, b) in row.bytes().enumerate() {
                dots[y * w + x] = match b {
                    b'#' => 1,
                    b'o' => 2,
                    b'*' => 3,
                    _ => 0,
                };
            }
        }
        Self {
            w: w as i32,
            h: rows.len() as i32,
            dots,
            y_offset: 0,
        }
    }
}
struct Assets {
    icons: HashMap<&'static str, Sprite>,
    font: HashMap<char, Arc<Sprite>>,
    #[cfg(test)]
    order: Vec<&'static str>,
    #[cfg(test)]
    letters: Vec<char>,
}
fn assets() -> &'static Assets {
    static ASSETS: OnceLock<Assets> = OnceLock::new();
    ASSETS.get_or_init(|| {
        let mut icons = HashMap::new();
        let mut order = Vec::new();
        for block in include_str!("icons.txt").split('@').skip(1) {
            let mut lines = block.lines();
            let name = lines.next().unwrap().trim();
            let rows: Vec<_> = lines
                .filter(|s| !s.is_empty() && !s.starts_with(';'))
                .collect();
            icons.insert(name, Sprite::rows(&rows));
            order.push(name);
        }
        let mut font = HashMap::new();
        font.insert(' ', Arc::new(Sprite::rows(&["..."; 7])));
        let mut letters = vec![' '];
        for line in include_str!("font.txt")
            .lines()
            .filter(|s| !s.starts_with("; Letters") && !s.is_empty())
        {
            let ch = line.chars().next().unwrap();
            let rows: Vec<_> = line[2..].split_whitespace().collect();
            font.insert(ch, Arc::new(Sprite::rows(&rows)));
            letters.push(ch);
        }
        Assets {
            icons,
            font,
            #[cfg(test)]
            order,
            #[cfg(test)]
            letters,
        }
    })
}
pub fn icon(name: &str) -> &'static Sprite {
    assets()
        .icons
        .get(name)
        .unwrap_or_else(|| panic!("Missing pictogram: {name}"))
}
pub fn has_icon(name: &str) -> bool {
    assets().icons.contains_key(name)
}
#[cfg(test)]
pub(crate) fn icon_names() -> &'static [&'static str] {
    &assets().order
}
#[cfg(test)]
pub(crate) fn font_chars() -> &'static [char] {
    &assets().letters
}

/// Canonical kana keep decomposed macOS file names the same size.
fn canonical(text: &str) -> String {
    let mut out = String::new();
    for ch in text.chars() {
        if matches!(ch, '\u{3099}' | '\u{309a}') {
            if let Some(last) = out.pop() {
                let plain = if ch == '\u{3099}' {
                    "かきくけこさしすせそたちつてとはひふへほうカキクケコサシスセソタチツテトハヒフヘホウ"
                } else {
                    "はひふへほハヒフヘホ"
                };
                let voiced = if ch == '\u{3099}' {
                    "がぎぐげござじずぜぞだぢづでどばびぶべぼゔガギグゲゴザジズゼゾダヂヅデドバビブベボヴ"
                } else {
                    "ぱぴぷぺぽパピプペポ"
                };
                if let Some(i) = plain.chars().position(|c| c == last) {
                    out.push(voiced.chars().nth(i).unwrap());
                } else {
                    out.push(last);
                    out.push(ch);
                }
            }
        } else {
            out.push(if ch == '〜' { '～' } else { ch });
        }
    }
    out
}
struct RunCache {
    entries: VecDeque<(String, Arc<Sprite>)>,
    fonts: Fonts,
    renderer: CpuRenderer,
}
thread_local! {
    static RUNS: std::cell::RefCell<RunCache> = std::cell::RefCell::new(RunCache { entries: VecDeque::new(), fonts: pixel_fonts(), renderer: CpuRenderer::new() });
    #[cfg(test)]
    static FONT_READS: std::cell::Cell<usize> = const {std::cell::Cell::new(0)};
}
#[cfg(test)]
pub(crate) fn font_reads() -> usize {
    FONT_READS.get()
}
fn run(text: &str) -> Arc<Sprite> {
    RUNS.with_borrow_mut(|cache| {
        if let Some(i) = cache.entries.iter().position(|(s, _)| s == text) {
            let item = cache.entries.remove(i).unwrap();
            let sprite = item.1.clone();
            cache.entries.push_back(item);
            return sprite;
        }
        #[cfg(test)]
        FONT_READS.set(FONT_READS.get() + 1);
        let font = cache.fonts.query(&FontQuery {
            families: &["PixelMplus10", "Hiragino Sans"],
            generic: Generic::SansSerif,
            weight: 400,
            language: Some("ja"),
            ..Default::default()
        });
        let layout = cache.fonts.layout(text, &TextStyle::new(font, 10.0));
        let w = layout.width().ceil().max(1.0) as i32;
        let mut scene = Scene::new();
        // The dot font's baseline is y=7. Leave room above it for tall kana.
        scene.text(
            &layout,
            Point::new(0.0, 11.0 - layout.baseline()),
            Color::hex(0xffffff),
        );
        let image = cache.renderer.render(&scene, (w as u32, 14), 1.0);
        let dots = image
            .data
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| u8::from(p[3] >= 96))
            .collect();
        let sprite = Arc::new(Sprite {
            w,
            h: 14,
            dots,
            y_offset: -4,
        });
        // Bound both count and the size of a cached run.
        if text.len() <= 1024 {
            if cache.entries.len() == 128 {
                cache.entries.pop_front();
            }
            cache.entries.push_back((text.to_owned(), sprite.clone()));
        }
        sprite
    })
}
pub(crate) fn letters(text: &str) -> Vec<(usize, Arc<Sprite>)> {
    let text = canonical(text);
    let chars: Vec<_> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i].is_ascii() {
            out.push((
                i,
                assets()
                    .font
                    .get(&chars[i])
                    .unwrap_or(&assets().font[&'?'])
                    .clone(),
            ));
            i += 1;
        } else {
            let start = i;
            while i < chars.len() && !chars[i].is_ascii() {
                i += 1;
            }
            out.push((start, run(&chars[start..i].iter().collect::<String>())));
        }
    }
    out
}
pub fn width(text: &str) -> i32 {
    letters(text).iter().map(|(_, s)| s.w + 1).sum::<i32>() - 1
}
pub fn fitted(text: &str, room: i32) -> String {
    if width(text) <= room {
        return text.to_owned();
    }
    let mut s = canonical(text);
    while !s.is_empty() && width(&format!("{s}...")) > room {
        s.pop();
    }
    s + "..."
}
pub fn wrapped(text: &str, room: i32) -> Vec<String> {
    let mut out = Vec::new();
    for paragraph in canonical(text).split('\n') {
        let mut line = String::new();
        let mut word = String::new();
        let flush = |word: &mut String, line: &mut String, out: &mut Vec<String>| {
            if word.is_empty() {
                return;
            }
            if !line.is_empty() && width(&format!("{line}{word}")) > room {
                out.push(line.trim_end().to_owned());
                line.clear();
            }
            line.push_str(word);
            word.clear();
        };
        for c in paragraph.chars() {
            if c.is_ascii() && !c.is_whitespace() {
                word.push(c);
            } else {
                flush(&mut word, &mut line, &mut out);
                if !line.is_empty() && width(&format!("{line}{c}")) > room {
                    out.push(line.trim_end().to_owned());
                    line.clear();
                }
                if !line.is_empty() || !c.is_whitespace() {
                    line.push(c);
                }
            }
        }
        flush(&mut word, &mut line, &mut out);
        out.push(line.trim_end().to_owned());
    }
    out
}
pub fn line_height(text: &str) -> i32 {
    if text.is_ascii() { 11 } else { 13 }
}

fn pixel_fonts() -> Fonts {
    let mut f = Fonts::new();
    f.register(Arc::<[u8]>::from(
        include_bytes!("pixelmplus/PixelMplus10-Regular.ttf").as_slice(),
    ))
    .expect("bundled font");
    f
}
