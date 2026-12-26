use super::*;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

// ---- Superscript files ----

/// The text lines of a .sup file: a small zip. Anything bigger or stranger is refused before it is unpacked.
pub fn read_sup(bytes: &[u8]) -> Res<Vec<String>> {
    let Ok(mut a) = ZipArchive::new(std::io::Cursor::new(bytes)) else { return refuse("not a Superscript file") };
    if a.len() > 64 {
        return refuse("not a Superscript file");
    }
    let Ok(f) = a.by_name("script.json") else { return refuse("the file has no script.json") };
    let mut b = vec![];
    if f.take(MAX_DOC + 1).read_to_end(&mut b).is_err() || b.len() as u64 > MAX_DOC {
        return refuse("script.json could not be read");
    }
    let Ok(t) = String::from_utf8(b) else { return refuse("script.json is not UTF-8") };
    sup_text(&t)
}

pub fn write_sup(lines: &[String]) -> Vec<u8> {
    let mut z = ZipWriter::new(std::io::Cursor::new(vec![]));
    let plain = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    for (name, text) in [("preferences.json", "{}".to_string()), ("script.json", sup_delta(lines))] {
        z.start_file(name, plain).expect("two different names");
        z.write_all(text.as_bytes()).expect("memory takes it");
    }
    z.finish().expect("memory takes it").into_inner()
}

/// Reads a .sup as a new script of `story`. Nothing is lost: if a line could not be placed, the import is refused.
pub fn import_sup(root: &str, story: &str, name: &str, file: &str, ids: &mut Ids) -> Res<String> {
    if name.is_empty() {
        return refuse("a script needs a name");
    }
    let st = load_story(root, story)?;
    let lines = read_sup(&read_file(file, MAX_DOC)?)?;
    let back = st.numbers().into_iter().zip(st.beats.iter().map(|b| b.id.clone())).collect();
    let id = fresh_id(name, &script_ids(root, story));
    let s = sup_parse(&lines, &back, ids, &id, story, name);
    if s.pages.is_empty() {
        return refuse("the file has no pages");
    }
    // Everything but the spacing must come back out.
    let words = |l: &[String]| l.iter().flat_map(|l| l.split(' ')).collect::<String>();
    if words(&lines) != words(&sup_lines(&s, &number_map(&st))) {
        return refuse("the file uses a layout this app cannot keep word for word");
    }
    let key = format!("{story}/{id}");
    create(root, &key, &s)?;
    Ok(key)
}

// ---- documents ----

/// A script as readable Markdown.
pub fn script_to_md(s: &Script, numbers: &Numbers) -> String {
    let mut out = format!("# {}\n", if s.title.is_empty() { &s.name } else { &s.title });
    for (i, p) in s.pages.iter().enumerate() {
        out += &format!("\n## Page {}{}\n", i + 1, after(": ", &p.title));
        if !p.lead.is_empty() {
            out += &format!("\n{}\n", p.lead);
        }
        for (k, q) in s.panels_of(&p.id).into_iter().map(|q| &s.panels[q]).enumerate() {
            let shot = if q.shot.is_empty() { String::new() } else { format!(" {}.", q.shot) };
            out += &format!("\n**Panel {}.**{shot} {}\n", k + 1, q.text.replace('\n', " "));
            if !q.beats.is_empty() {
                out += &format!("*Beats {}*\n", beat_names(&q.beats, numbers));
            }
            for l in &q.lines {
                out += &format!("\n> {}\n", l.show());
            }
        }
    }
    out
}

fn put_file(out: &str, bytes: &[u8]) -> Res<()> {
    write_whole(out, bytes).map_err(io_why(out))
}

/// A folder as Windows really names it, for comparing.
fn real(path: &str) -> Res<std::path::PathBuf> {
    let p = fs::canonicalize(path).map_err(io_why(path))?;
    Ok(p.to_string_lossy().to_lowercase().into())
}

/// A place to write that is not in the data folder.
fn out_file(root: &str, out: &str) -> Res<String> {
    let out = out.replace('\\', "/");
    if out.is_empty() {
        return refuse("say which file to write");
    }
    let folder = match parent(&out) {
        "" => "/".into(),
        p if p.ends_with(':') => format!("{p}/"),
        p => p.to_string(),
    };
    if real(&folder)?.starts_with(real(root)?) {
        return refuse("exports go outside the data folder");
    }
    Ok(out)
}

/// Writes a document to `out` and returns the path. Never writes into the data folder.
/// `page` picks one page, for finished pages.
/// `gate` starts a heavy graphics job, for a PC where those take turns.
pub fn export_doc(root: &str, doc: &str, format: &str, out: &str, version: Option<u64>, page: &str, gate: &[String]) -> Res<String> {
    let out = &out_file(root, out)?;
    let bytes = if format == "json" {
        read_doc(root, doc)?.into_bytes()
    } else if doc.starts_with('@') {
        match format {
            "md" => character_to_md(&load_character(root, doc)?).into_bytes(),
            _ => return refuse("a character sheet is exported as md or json"),
        }
    } else if !doc.contains('/') {
        match format {
            "md" => story_to_md(&load_story(root, doc)?).into_bytes(),
            "pdf" => pdf_story(&load_story(root, doc)?),
            _ => return refuse("a storyboard is exported as md, pdf or json"),
        }
    } else {
        let s = match version {
            Some(n) => load_version(root, doc, n)?.script,
            None => load_script(root, doc)?,
        };
        let numbers = number_map(&load_story(root, &s.story)?);
        match format {
            "md" => script_to_md(&s, &numbers).into_bytes(),
            "sup" => write_sup(&sup_lines(&s, &numbers)),
            "pdf" => pdf_script(&s, &numbers),
            "pages" | "png" | "print" => return export_pages(root, &s, format, out, page, gate),
            _ => return refuse("a script is exported as md, pdf, pages, png, print, sup or json"),
        }
    };
    put_file(out, &bytes)?;
    Ok(out.clone())
}

/// Finished pages with art and lettering: one PDF, PNG files, or JPG files cleaned up for print.
fn export_pages(root: &str, s: &Script, format: &str, out: &str, page: &str, gate: &[String]) -> Res<String> {
    let fonts = app_fonts()?;
    let which = if page.is_empty() {
        0..s.pages.len()
    } else {
        let i = s.find_page(page)?;
        i..i + 1
    };
    let mut pdf = Pdf::new("");
    let mut last = out.to_string();
    for i in which {
        let p = page_image(root, s, i, &fonts);
        if format == "pages" {
            pdf.picture(jpeg(&p, 92), p.width(), p.height());
            continue;
        }
        let mut b = std::io::Cursor::new(vec![]);
        if p.write_to(&mut b, image::ImageFormat::Png).is_err() {
            return refuse(format!("page {} could not be written", i + 1));
        }
        let end = if format == "print" { ".jpg" } else { ".png" };
        if page.is_empty() {
            last = format!("{}-{:03}{end}", out.strip_suffix(end).unwrap_or(out), i + 1);
        }
        put_file(&last, &if format == "print" { for_print(b.get_ref(), (p.width(), p.height()), gate)? } else { b.into_inner() })?;
    }
    if format == "pages" {
        put_file(out, &pdf.bytes())?;
    }
    Ok(last)
}

/// Where Upscayl puts itself. It runs on this PC, on the graphics card.
const UPSCAYL: &str = "C:/Program Files/Upscayl/resources";

/// Draws a page four times larger with Upscayl, which sharpens its lines, and brings it back to `size` as a JPG.
fn for_print(png: &[u8], size: (u32, u32), gate: &[String]) -> Res<Vec<u8>> {
    let bin = format!("{UPSCAYL}/bin/upscayl-bin.exe");
    if !exists(&bin) {
        return refuse("pages for print need the free app Upscayl, which is not installed");
    }
    let dir = std::env::temp_dir().join(format!("comic-print-{}", std::process::id()));
    let dir = dir.to_string_lossy();
    fs::create_dir_all(&*dir).map_err(io_why(&dir))?;
    let (small, large, models) = (format!("{dir}/page.png"), format!("{dir}/large.png"), format!("{UPSCAYL}/models"));
    let work = || {
        put_file(&small, png)?;
        let steps = [&bin, "-i", &small, "-o", &large, "-s", "4", "-m", &models, "-n", "digital-art-4x", "-f", "png"];
        let mut all = gate.iter().map(String::as_str).chain(steps);
        let mut run = std::process::Command::new(all.next().expect("the program is there"));
        run.args(all).stdin(std::process::Stdio::null());
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut run, 0x0800_0000); // no console window
        let did = run.output().map_err(io_why("Upscayl"))?;
        if !did.status.success() || !exists(&large) {
            let said = String::from_utf8_lossy(&did.stderr);
            return refuse(format!("Upscayl could not finish the page: {}", said.lines().last().unwrap_or("no reason given")));
        }
        let b = fs::read(&large).map_err(io_why(&large))?;
        let Ok(big) = image::load_from_memory_with_format(&b, image::ImageFormat::Png) else { return refuse("Upscayl made a file that cannot be read") };
        let page = big.into_rgb8();
        let page = image::imageops::resize(&page, size.0, size.1, image::imageops::FilterType::Lanczos3);
        let mut out = vec![];
        let mut jpg = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 95);
        jpg.set_pixel_density(image::codecs::jpeg::PixelDensity::dpi(300));
        jpg.encode_image(&page).expect("a page fits in a JPG");
        Ok(out)
    };
    let out = work();
    let _ = fs::remove_dir_all(&*dir);
    out
}

// ---- repairs ----

/// What to repair in a picture: stars found by themselves in `look` (thousandths), or `stars` and `boxes` in pixels.
#[derive(Default)]
pub struct Repair {
    pub look: Vec<[i64; 4]>,
    pub stars: Vec<[i64; 3]>,
    pub boxes: Vec<[i64; 4]>,
    pub only: Vec<usize>,
    pub grid: bool,
}

fn png(p: &image::RgbImage) -> Vec<u8> {
    let mut b = std::io::Cursor::new(vec![]);
    p.write_to(&mut b, image::ImageFormat::Png).expect("memory takes it");
    b.into_inner()
}

fn open_rgb(file: &str) -> Res<image::RgbImage> {
    Ok(image::DynamicImage::from(open_picture(&read_file(file, MAX_MEDIA)?, 0)?).into_rgb8())
}

/// The repaired picture as PNG, and the patches that were found. Both stay as they are when nothing is found.
fn repaired(file: &str, r: &Repair) -> Res<(Vec<u8>, Vec<Patch>)> {
    let p = open_rgb(file)?;
    let by_hand = !r.stars.is_empty() || !r.boxes.is_empty();
    let m = if by_hand {
        mark(p.width() as usize, p.height() as usize, &r.stars, &r.boxes)
    } else {
        // The lower right corner is where image tools leave their mark.
        find_stars(&p, &[&[[780, 700, 1000, 1000]], &r.look[..]].concat())
    };
    let (m, found) = keep_patches(&m, &r.only);
    let mut out = inpaint(&p, &m, if by_hand { 9 } else { 7 });
    if r.grid {
        regrid(&p, &m, &mut out);
    }
    Ok((png(&out), found))
}

/// Repairs a picture file and writes the result as PNG.
pub fn clean_file(root: &str, file: &str, out: &str, r: &Repair) -> Res<Vec<Patch>> {
    let out = out_file(root, out)?;
    let (b, found) = repaired(file, r)?;
    put_file(&out, &b)?;
    Ok(found)
}

/// Repairs a picture of the data folder. The old one stays, and the name of the new one comes back.
pub fn clean_media(root: &str, name: &str, r: &Repair) -> Res<(String, Vec<Patch>)> {
    let (b, found) = repaired(&media_path(root, name)?, r)?;
    if found.is_empty() {
        return Ok((name.into(), found));
    }
    Ok((put_media(root, &b)?, found))
}

/// Letters the words of a transparent PNG along the glowing band in `area` of a picture.
pub fn band_file(root: &str, file: &str, words: &str, out: &str, area: [i64; 4], fill: f64) -> Res<()> {
    let out = out_file(root, out)?;
    let ink = open_picture(&read_file(words, MAX_MEDIA)?, 0)?;
    let see: Vec<f64> = ink.pixels().map(|p| p[3] as f64 / 255.0).collect();
    let p = letter_band(&open_rgb(file)?, &see, ink.width() as usize, area.map(|n| n.max(0) as usize), fill)?;
    put_file(&out, &png(&p))
}

/// The folder the app was started from.
pub fn app_dir() -> String {
    let exe = std::env::current_exe().unwrap_or_default().to_string_lossy().replace('\\', "/");
    parent(&exe).into()
}

pub fn app_fonts() -> Res<Fonts> {
    let windows = std::env::var("SystemRoot").unwrap_or("C:/Windows".into());
    load_fonts(&format!("{}/fonts", app_dir()), &format!("{windows}/Fonts"))
}
