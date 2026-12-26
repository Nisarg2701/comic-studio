use super::*;

/// A small PDF writer: text pages in Courier, the usual script font, and full page pictures.
/// Indian scripts, which Courier does not have, are drawn from `fonts`.
pub struct Pdf {
    fonts: Option<Fonts>,
    pages: Vec<String>,
    images: Vec<(Vec<u8>, u32, u32)>,
    y: f64,
    footer: String,
}

const A4_H: f64 = 842.0;
const MARGIN: f64 = 60.0;
const PT: f64 = 10.5;
const LEAD: f64 = 13.0;
/// Characters on a full line: Courier is 0.6 of its size wide.
const COLS: usize = 75;

/// Text as a PDF string in the Windows Latin character set.
// shortcut: characters outside Windows Latin and the Indian scripts print as "?", embed a font if a script needs other alphabets
fn pdf_str(s: &str) -> String {
    let mut out = String::from("(");
    for c in s.chars() {
        let b = match c {
            '\u{2018}' => 0x91,
            '\u{2019}' => 0x92,
            '\u{201C}' => 0x93,
            '\u{201D}' => 0x94,
            '\u{2022}' => 0x95,
            '\u{2013}' => 0x96,
            '\u{2014}' => 0x97,
            '\u{2026}' => 0x85,
            '\u{20AC}' => 0x80,
            ' '..='~' | '\u{A0}'..='\u{FF}' => c as u32,
            _ => '?' as u32,
        };
        match b {
            0x28 | 0x29 | 0x5C => out += &format!("\\{c}"),
            0..=126 => out.push(b as u8 as char),
            _ => out += &format!("\\{b:03o}"),
        }
    }
    out + ")"
}

fn wrap_cols(s: &str, cols: usize) -> Vec<String> {
    let mut out = vec![];
    for para in s.split('\n') {
        let (mut row, mut n) = (String::new(), 0);
        for w in para.split(' ').filter(|w| !w.is_empty()) {
            let m = w.chars().count();
            if n > 0 && n + 1 + m > cols {
                out.push(std::mem::take(&mut row));
                n = 0;
            }
            if n > 0 {
                row.push(' ');
                n += 1;
            }
            row += w;
            n += m;
        }
        out.push(row);
    }
    out
}

impl Pdf {
    /// One row of text as page commands, starting at `x`, `y` (y grows up).
    fn row(&self, s: &str, mut x: f64, y: f64, face: &str, size: f64) -> String {
        let font = self.fonts.as_ref().map(|f| f.of(Face::Talk));
        let mut out = String::new();
        for (spare, t) in font.map_or(vec![(None, s)], |f| f.runs(s)) {
            if let Some(f) = font.filter(|_| spare.is_some()) {
                for l in f.shapes(t, x, 0.0, size) {
                    for (i, p) in l.iter().enumerate() {
                        out += &format!("{:.2} {:.2} {}\n", p.0, y - p.1, if i == 0 { "m" } else { "l" });
                    }
                }
                out += "f\n";
                x += f.width(t) * size;
            } else {
                out += &format!("BT /{face} {size} Tf {} {} Td {} Tj ET\n", x as i64, y as i64, pdf_str(t));
                x += t.chars().count() as f64 * size * 0.6;
            }
        }
        out
    }

    pub fn new(footer: &str, fonts: Option<Fonts>) -> Pdf {
        Pdf { fonts, pages: vec![], images: vec![], y: 0.0, footer: footer.into() }
    }

    pub fn page(&mut self) {
        self.pages.push(String::new());
        self.y = A4_H - MARGIN;
    }

    /// Writes wrapped text `indent` characters in, moving to a new page when needed.
    pub fn text(&mut self, s: &str, indent: usize, cols: usize, bold: bool) {
        for row in wrap_cols(s, cols) {
            if self.pages.is_empty() || self.y < MARGIN + LEAD {
                self.page();
            }
            let x = MARGIN + indent as f64 * PT * 0.6;
            let face = if bold { "B" } else { "R" };
            let line = self.row(&row, x, self.y, face, PT);
            self.pages.last_mut().expect("a page was just made sure of").push_str(&line);
            self.y -= LEAD;
        }
    }

    pub fn gap(&mut self, lines: usize) {
        self.y -= LEAD * lines as f64;
    }

    /// Starts a new page unless `lines` more lines fit on this one.
    pub fn keep(&mut self, lines: usize) {
        if self.pages.is_empty() || self.y - LEAD * (lines as f64) < MARGIN {
            self.page();
        }
    }

    pub fn picture(&mut self, jpeg: Vec<u8>, w: u32, h: u32) {
        self.images.push((jpeg, w, h));
    }

    pub fn bytes(&self) -> Vec<u8> {
        let mut out = "%PDF-1.4\n%\u{E2}\u{E3}\n".as_bytes().to_vec();
        let mut at = vec![];
        let mut obj = |body: &[u8]| {
            at.push(out.len());
            out.extend(format!("{} 0 obj\n", at.len()).bytes());
            out.extend(body);
            out.extend(b"\nendobj\n");
        };
        let stream = |body: &str| format!("<< /Length {} >>\nstream\n{body}endstream", body.len());
        let n = self.pages.len() + self.images.len();
        obj(b"<< /Type /Catalog /Pages 2 0 R >>");
        let kids: String = (0..n).map(|i| format!("{} 0 R ", 5 + i * 2)).collect();
        obj(format!("<< /Type /Pages /Count {n} /Kids [{kids}] >>").as_bytes());
        obj(b"<< /Type /Font /Subtype /Type1 /BaseFont /Courier /Encoding /WinAnsiEncoding >>");
        obj(b"<< /Type /Font /Subtype /Type1 /BaseFont /Courier-Bold /Encoding /WinAnsiEncoding >>");
        for (i, p) in self.pages.iter().enumerate() {
            obj(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /R 3 0 R /B 4 0 R >> >> /Contents {} 0 R >>", 6 + i * 2).as_bytes());
            obj(stream(&format!("{p}{}", self.row(&format!("{}  {}", self.footer, i + 1), MARGIN, 32.0, "R", 8.0))).as_bytes());
        }
        let tall = |w: u32, h: u32| 497 * h / w.max(1);
        for (i, (jpeg, w, h)) in self.images.iter().enumerate() {
            let id = 6 + (self.pages.len() + i) * 2;
            obj(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 497 {}] /Resources << /XObject << /P {id} 0 R >> >> /Contents {} 0 R >>", tall(*w, *h), 5 + n * 2 + i)
                .as_bytes());
            let mut body = format!(
                "<< /Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n",
                jpeg.len()
            )
            .into_bytes();
            body.extend(jpeg);
            body.extend(b"\nendstream");
            obj(&body);
        }
        for (_, w, h) in &self.images {
            obj(stream(&format!("q 497 0 0 {} 0 0 cm /P Do Q\n", tall(*w, *h))).as_bytes());
        }
        let start = out.len();
        let mut end = format!("xref\n0 {}\n0000000000 65535 f \n", at.len() + 1);
        for a in &at {
            end += &format!("{a:010} 00000 n \n");
        }
        end += &format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n", at.len() + 1);
        out.extend(end.bytes());
        out
    }
}

pub fn pdf_story(s: &Story, fonts: Option<Fonts>) -> Vec<u8> {
    let mut p = Pdf::new(&s.name, fonts);
    p.page();
    p.text(if s.title.is_empty() { &s.name } else { &s.title }, 0, COLS, true);
    p.gap(1);
    if !s.intro.is_empty() {
        p.text(&s.intro, 0, COLS, false);
        p.gap(1);
    }
    let mut section = "";
    for (b, n) in s.beats.iter().zip(s.numbers()) {
        if b.section != section {
            let from = s.section_index(section).map_or(0, |k| k + 1);
            section = &b.section;
            p.keep(8);
            p.gap(1);
            for x in s.sections.iter().take(s.section_index(section).unwrap_or(0) + 1).skip(from) {
                p.text(&x.title, 0, COLS, true);
            }
            p.gap(1);
        }
        p.keep(4);
        p.text(&format!("{n}. {}", b.action), 0, COLS, false);
        for l in &b.lines {
            p.text(&l.show(), 6, COLS - 12, l.is_sound());
        }
        if b.silent {
            p.text("(silent)", 6, COLS - 12, false);
        }
        p.gap(1);
    }
    p.bytes()
}

pub fn pdf_script(s: &Script, numbers: &Numbers, fonts: Option<Fonts>) -> Vec<u8> {
    let mut p = Pdf::new(&format!("{}, {}", s.title, s.name), fonts);
    p.page();
    p.text(if s.title.is_empty() { &s.name } else { &s.title }, 0, COLS, true);
    p.gap(2);
    for (i, page) in s.pages.iter().enumerate() {
        let on = s.panels_of(&page.id);
        if i > 0 {
            p.keep(12);
            p.gap(1);
        }
        let word = if on.len() == 1 { "PANEL" } else { "PANELS" };
        p.text(&format!("PAGE {} ({} {word}){}", i + 1, on.len(), after(": ", &page.title)), 0, COLS, true);
        if !page.lead.is_empty() {
            p.text(&page.lead, 0, COLS, false);
        }
        p.gap(1);
        for (k, q) in on.iter().map(|q| &s.panels[*q]).enumerate() {
            p.keep(5);
            let shot = if q.shot.is_empty() { String::new() } else { format!(" {}.", q.shot) };
            let beats = if q.beats.is_empty() { String::new() } else { format!(" [beats {}]", beat_names(&q.beats, numbers)) };
            p.text(&format!("Panel {}.{shot} {}{beats}", k + 1, q.text), 0, COLS, false);
            p.gap(1);
            for l in &q.lines {
                if l.is_note() {
                    p.text(&format!("Note: {}", l.text), 6, COLS - 12, false);
                } else {
                    p.keep(3);
                    p.text(&l.speaker(), 22, 40, true);
                    p.text(&l.text, 12, 48, false);
                }
                p.gap(1);
            }
        }
    }
    p.bytes()
}

/// `by` and `s`, or nothing when `s` is empty.
pub fn after(by: &str, s: &str) -> String {
    if s.is_empty() { String::new() } else { format!("{by}{s}") }
}
