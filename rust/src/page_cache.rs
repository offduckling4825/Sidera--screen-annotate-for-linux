//! Lossless page snapshots: compressed in memory, then private temporary files.
//! A storage error keeps the snapshot in memory; page-count limits never discard ink.
use std::collections::{BTreeMap, VecDeque};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use image::ImageEncoder;
use tiny_skia::{IntSize, Pixmap};

/// 进程级页缓存上限。以前是"每个实例 32 MiB"，而每个输出各有批注和白板
/// 两份缓存，内存上限会随屏幕数量相乘；这里改成全进程共享一份预算。
#[cfg(not(test))]
const GLOBAL_BUDGET: usize = 64 * 1024 * 1024;
static LIVE_BYTES: AtomicUsize = AtomicUsize::new(0);

/// 单元测试各自构造私有缓存，关掉全局预算以免互相干扰。
#[cfg(test)]
fn global_budget() -> usize { usize::MAX }
#[cfg(not(test))]
fn global_budget() -> usize { GLOBAL_BUDGET }

fn live_bytes() -> usize { LIVE_BYTES.load(Ordering::Relaxed) }

/// 是否需要把页快照落盘：本实例超份额，或全进程超总预算。
fn should_spill(local_bytes: usize, local_budget: usize, live: usize, limit: usize) -> bool {
    local_bytes > local_budget || live > limit
}

fn account_add(bytes: usize) {
    if bytes > 0 { LIVE_BYTES.fetch_add(bytes, Ordering::Relaxed); }
}

fn account_sub(bytes: usize) {
    if bytes == 0 { return; }
    let mut current = LIVE_BYTES.load(Ordering::Relaxed);
    loop {
        let next = current.saturating_sub(bytes);
        match LIVE_BYTES.compare_exchange_weak(
            current, next, Ordering::Relaxed, Ordering::Relaxed,
        ) {
            Ok(_) => return,
            Err(observed) => current = observed,
        }
    }
}

enum Snapshot { Png(Vec<u8>), Raw(Pixmap), File(PathBuf) }

fn snapshot_len(snapshot: &Snapshot) -> usize {
    match snapshot {
        Snapshot::Png(data) => data.len(),
        Snapshot::Raw(pixmap) => pixmap.data().len(),
        Snapshot::File(_) => 0,
    }
}
/// A single raw page larger than this is compressed even when it is the newest:
/// two 4K pages alone would be 66 MB, more than a low-end classroom box should
/// hold. 48 MB still allows one 4K/5K page to stay raw.
#[cfg(not(test))]
const MAX_RAW_PAGE: usize = 48 * 1024 * 1024;
#[cfg(test)]
const MAX_RAW_PAGE: usize = 0;

/// Diagnostics switch: `SIDERA_NO_RAW_CACHE=1` forces the old PNG storage so a
/// raw-page problem can be ruled out without rebuilding.
fn raw_pages_enabled() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var_os("SIDERA_NO_RAW_CACHE").is_none())
}
pub struct PageCache {
    pages: BTreeMap<i32, Snapshot>,
    hot: VecDeque<i32>,
    // Only the ten-page whiteboard keeps reduced ink alongside its lossless snapshots.
    previews: Option<BTreeMap<i32, Pixmap>>,
    directory: Option<PathBuf>,
    budget: usize,
    /// Experimental preview cache: keep `centre ± radius` raw in memory.
    window: Option<(i32, i32)>,
    /// Fixed directory for pages pushed out of the window.
    fixed: Option<PathBuf>,
}
impl Default for PageCache {
    fn default() -> Self { Self { pages: BTreeMap::new(), hot: VecDeque::new(), previews: None, directory: None, budget: 32 * 1024 * 1024, window: None, fixed: None } }
}
impl PageCache {
    pub fn with_previews() -> Self {
        let mut cache = Self::default();
        cache.previews = Some(BTreeMap::new());
        cache
    }

    /// Per-session cache directory under a fixed root. A new run never wipes a
    /// live instance's files; directories whose process is gone are removed.
    pub fn fixed_dir(sub: &str) -> Option<PathBuf> {
        // Tests run concurrently and create many short-lived App instances.
        // Give each cache its own directory so one test cannot consume another
        // test's spilled page file.
        #[cfg(test)]
        {
            static NEXT: AtomicU64 = AtomicU64::new(0);
            let root = std::env::temp_dir().join(format!(
                "sidera-test-pages-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed),
            ));
            let dir = root.join(sub);
            fs::create_dir_all(&dir).ok()?;
            return Some(dir);
        }
        #[cfg(not(test))]
        {
            static ROOT: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
            let root = ROOT.get_or_init(|| {
                let base = dirs::cache_dir()?.join("sidera/pages");
                fs::create_dir_all(&base).ok()?;
                #[cfg(unix)]
                if let Ok(entries) = fs::read_dir(&base) {
                    for entry in entries.flatten() {
                        let Some(pid) = entry.file_name().to_str().and_then(|name| name.parse::<u32>().ok())
                        else { continue };
                        if pid != std::process::id()
                            && !std::path::Path::new(&format!("/proc/{pid}")).exists() {
                            let _ = fs::remove_dir_all(entry.path());
                        }
                    }
                }
                let session = base.join(std::process::id().to_string());
                let _ = fs::remove_dir_all(&session);
                fs::create_dir_all(&session).ok()?;
                Some(session)
            }).as_ref()?.clone();
            let dir = root.join(sub);
            fs::create_dir_all(&dir).ok()?;
            Some(dir)
        }
    }

    pub fn with_fixed_dir(sub: &str) -> Self {
        let mut cache = Self::default();
        cache.fixed = Self::fixed_dir(sub);
        cache
    }

    pub fn with_previews_and_fixed_dir(sub: &str) -> Self {
        let mut cache = Self::with_previews();
        cache.fixed = Self::fixed_dir(sub);
        cache
    }

    /// Keep `centre ± radius` pages raw in memory; everything else goes to the
    /// fixed directory. `clear_window` returns to the budget-based policy.
    pub fn set_window(&mut self, centre: i32, radius: i32) {
        self.window = Some((centre, radius.max(0)));
        self.evict_outside_window();
    }

    pub fn clear_window(&mut self) { self.window = None; }

    fn in_window(&self, page: i32) -> bool {
        self.window.is_some_and(|(centre, radius)| (page - centre).abs() <= radius)
    }

    fn evict_outside_window(&mut self) {
        let Some((centre, radius)) = self.window else { return };
        let outside: Vec<i32> = self.pages.keys().copied()
            .filter(|page| (page - centre).abs() > radius).collect();
        for page in outside {
            self.hot.retain(|queued| *queued != page);
            // Only raw snapshots move out of the hot window. Compressed and
            // spilled pages must stay in the map; removing them here would
            // silently delete a page that is still needed on a later flip.
            if !matches!(self.pages.get(&page), Some(Snapshot::Raw(_))) { continue; }
            if let Some(Snapshot::Raw(pixmap)) = self.pages.remove(&page) {
                account_sub(pixmap.data().len());
                let snapshot = match self.fixed.as_ref() {
                    Some(dir) => match write_snapshot(dir, page, &pixmap) {
                        Ok(path) => Snapshot::File(path),
                        Err(_) => encode_snapshot(pixmap),
                    },
                    None => encode_snapshot(pixmap),
                };
                account_add(snapshot_len(&snapshot));
                self.pages.insert(page, snapshot);
            }
        }
    }
    pub fn preview(&self, page: i32) -> Option<&Pixmap> {
        self.previews.as_ref()?.get(&page)
    }
    pub fn contains_key(&self, page: &i32) -> bool { self.pages.contains_key(page) }
    #[cfg(test)]
    pub fn is_empty(&self) -> bool { self.pages.is_empty() }
    pub fn remove(&mut self, page: &i32) {
        self.hot.retain(|queued| queued != page);
        if let Some(image) = self.previews.as_mut().and_then(|p| p.remove(page)) {
            account_sub(image.data().len());
        }
        if let Some(snapshot) = self.pages.remove(page) {
            account_sub(snapshot_len(&snapshot));
            if let Snapshot::File(path) = snapshot { let _ = fs::remove_file(path); }
        }
    }
    pub fn clear(&mut self) {
        account_sub(self.preview_bytes());
        if let Some(previews) = &mut self.previews { previews.clear(); }
        for snapshot in self.pages.values() {
            account_sub(snapshot_len(snapshot));
            if let Snapshot::File(path) = snapshot { let _ = fs::remove_file(path); }
        }
        self.pages.clear();
        self.hot.clear();
    }
    /// Move a snapshot out of the cache. Raw pages are handed over without a
    /// copy; only compressed or spilled pages are decoded.
    pub fn take(&mut self, page: i32) -> Option<Pixmap> {
        let snapshot = self.pages.remove(&page)?;
        self.hot.retain(|queued| *queued != page);
        account_sub(snapshot_len(&snapshot));
        let result = match snapshot {
            Snapshot::Raw(pixmap) => Some(pixmap),
            Snapshot::Png(data) => decode(&data),
            Snapshot::File(path) => {
                let result = fs::read(&path).ok().and_then(|data| decode(&data));
                let _ = fs::remove_file(&path);
                result
            }
        };
        if result.is_none() { log::error!("无法读取第 {page} 页笔迹缓存"); }
        result
    }
    pub fn get(&self, page: &i32) -> Option<Pixmap> {
        let result = match self.pages.get(page)? {
            Snapshot::Raw(pixmap) => return Some(pixmap.clone()),
            Snapshot::Png(data) => decode(data),
            Snapshot::File(path) => fs::read(path).ok().and_then(|data| decode(&data)),
        };
        if result.is_none() { log::error!("无法读取第 {page} 页笔迹缓存"); }
        result
    }
    fn preview_bytes(&self) -> usize {
        self.previews.iter().flat_map(|pages| pages.values()).map(|image| image.data().len()).sum()
    }
    pub fn insert(&mut self, page: i32, pixmap: Pixmap) {
        let preview = self.previews.as_ref().and_then(|_| ink_preview(&pixmap));
        self.remove(&page);
        if let (Some(previews), Some(preview)) = (&mut self.previews, preview) {
            account_add(preview.data().len());
            previews.insert(page, preview);
        }
        let raw = pixmap.data().len();
        let (snapshot, slots) = if self.window.is_some() {
            // Window mode: the current ± radius stays raw; the rest goes to the
            // fixed directory so it can come back without a re-encode.
            if self.in_window(page) {
                (Snapshot::Raw(pixmap), 0)
            } else if let Some(dir) = self.fixed.as_ref() {
                match write_snapshot(dir, page, &pixmap) {
                    Ok(path) => (Snapshot::File(path), 0),
                    Err(_) => (encode_snapshot(pixmap), 0),
                }
            } else {
                (encode_snapshot(pixmap), 0)
            }
        } else {
            // 1080p/2K keep two raw pages; a 4K page keeps one (see MAX_RAW_PAGE);
            // anything larger is compressed so peak memory stays bounded.
            let slots = if !raw_pages_enabled() || raw == 0 || raw > MAX_RAW_PAGE {
                0
            } else if raw.saturating_mul(2) <= self.budget {
                2
            } else {
                1
            };
            (if slots > 0 { Snapshot::Raw(pixmap) } else { encode_snapshot(pixmap) }, slots)
        };
        account_add(snapshot_len(&snapshot));
        self.pages.insert(page, snapshot);
        if slots > 0 { self.hot.push_back(page); }
        while self.hot.len() > slots {
            let old = self.hot.pop_front().unwrap();
            self.compress(old);
        }
        let mut bytes = self.pages.values().map(snapshot_len).sum::<usize>() + self.preview_bytes();
        if !should_spill(bytes, self.budget, live_bytes(), global_budget()) { return; }
        let directory = match self.directory() {
            Ok(path) => path,
            Err(error) => { log::warn!("临时缓存不可用，笔迹继续保留在内存：{error}"); return; }
        };
        for (key, snapshot) in self.pages.iter_mut() {
            if !should_spill(bytes, self.budget, live_bytes(), global_budget()) { break; }
            if let Snapshot::Png(data) = snapshot {
                let len = data.len();
                let path = directory.join(format!("{key}.png"));
                match crate::persistence::atomic_write(&path, data) {
                    Ok(()) => { bytes -= len; account_sub(len); *snapshot = Snapshot::File(path); }
                    Err(error) => { log::warn!("写入缓存失败，笔迹继续保留在内存：{error}"); break; }
                }
            }
        }
    }
    /// Compress a raw snapshot that just left the hot window.
    fn compress(&mut self, page: i32) {
        if !matches!(self.pages.get(&page), Some(Snapshot::Raw(_))) { return; }
        let Some(Snapshot::Raw(pixmap)) = self.pages.remove(&page) else { return };
        account_sub(pixmap.data().len());
        let snapshot = encode_snapshot(pixmap);
        account_add(snapshot_len(&snapshot));
        self.pages.insert(page, snapshot);
    }
    fn directory(&mut self) -> std::io::Result<PathBuf> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        if let Some(path) = &self.directory { return Ok(path.clone()); }
        for _ in 0..100 {
            let path = std::env::temp_dir().join(format!("sidera-pages-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
            #[allow(unused_mut)]
            let mut builder = fs::DirBuilder::new();
            #[cfg(unix)]
            {
                use std::os::unix::fs::DirBuilderExt;
                builder.mode(0o700);
            }
            match builder.create(&path) {
                Ok(()) => { self.directory = Some(path.clone()); return Ok(path); }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
        Err(std::io::Error::other("无法创建独立缓存目录"))
    }
}
fn write_snapshot(dir: &std::path::Path, page: i32, pixmap: &Pixmap) -> std::io::Result<PathBuf> {
    let mut data = Vec::new();
    let encoder = image::codecs::png::PngEncoder::new_with_quality(&mut data,
        image::codecs::png::CompressionType::Fast, image::codecs::png::FilterType::Sub);
    encoder.write_image(pixmap.data(), pixmap.width(), pixmap.height(),
        image::ExtendedColorType::Rgba8)
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    let path = dir.join(format!("page-{page}.png"));
    crate::persistence::atomic_write(&path, &data)?;
    Ok(path)
}

fn encode_snapshot(pixmap: Pixmap) -> Snapshot {
    let mut data = Vec::new();
    // Encode the premultiplied bytes verbatim, unlike exported PNGs; restore
    // them verbatim too, so translucent strokes do not change after paging.
    let encoder = image::codecs::png::PngEncoder::new_with_quality(&mut data,
        image::codecs::png::CompressionType::Fast, image::codecs::png::FilterType::Sub);
    match encoder.write_image(pixmap.data(), pixmap.width(), pixmap.height(), image::ExtendedColorType::Rgba8) {
        Ok(()) => Snapshot::Png(data),
        Err(error) => { log::warn!("笔迹压缩失败，保留原始快照：{error}"); Snapshot::Raw(pixmap) }
    }
}

/// Area-average premultiplied ink so thin strokes survive on a classroom-size canvas.
pub(crate) fn ink_preview(source: &Pixmap) -> Option<Pixmap> {
    let size = preview_size(source.width(), source.height(), 456, 256);
    reduced_ink(source, size)
}

pub(crate) fn reduced_ink(source: &Pixmap, size: IntSize) -> Option<Pixmap> {
    if size.width() == source.width() && size.height() == source.height() { return Some(source.clone()); }
    let image = image::ImageBuffer::<image::Rgba<u8>, _>::from_raw(
        source.width(), source.height(), source.data())?;
    let small = image::imageops::thumbnail(&image, size.width(), size.height());
    Pixmap::from_vec(small.into_raw(), size)
}

pub(crate) fn preview_size(width: u32, height: u32, max_w: u32, max_h: u32) -> IntSize {
    let scale = (max_w as f64 / width as f64).min(max_h as f64 / height as f64).min(1.0);
    IntSize::from_wh((width as f64 * scale).round().max(1.0) as u32,
                     (height as f64 * scale).round().max(1.0) as u32).unwrap()
}

fn decode(data: &[u8]) -> Option<Pixmap> {
    let image = image::load_from_memory_with_format(data, image::ImageFormat::Png).ok()?.into_rgba8();
    let size = IntSize::from_wh(image.width(), image.height())?;
    Pixmap::from_vec(image.into_raw(), size)
}
impl Drop for PageCache {
    fn drop(&mut self) {
        self.clear();
        if let Some(path) = self.directory.take() { let _ = fs::remove_dir(path); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn whiteboard_previews_keep_fine_ink_across_spill_replace_and_remove() {
        let mut cache = PageCache::with_previews();
        cache.budget = 1; // Force the full snapshot to disk.
        let mut ink = Pixmap::new(1920, 1080).unwrap();
        for row in ink.data_mut().chunks_exact_mut(1920 * 4) {
            row[903 * 4..904 * 4].copy_from_slice(&[96, 0, 0, 96]);
        }
        cache.insert(4, ink);
        assert!(matches!(cache.pages.get(&4), Some(Snapshot::File(_))));
        let preview = cache.preview(4).unwrap();
        assert!(preview.width() <= 456 && preview.height() <= 256);
        let middle = preview.height() / 2;
        assert!((0..preview.width()).any(|x| {
            let ink = preview.pixel(x, middle).unwrap();
            ink.alpha() > 0 && ink.alpha() < 96 && ink.red() == ink.alpha()
        }));
        cache.insert(4, Pixmap::new(17, 23).unwrap());
        assert_eq!(cache.preview(4).unwrap().width(), 17);
        assert!(cache.preview(4).unwrap().pixels().iter().all(|p| p.alpha() == 0));
        cache.remove(&4);
        assert!(cache.preview(4).is_none());
        cache.insert(1, Pixmap::new(10, 10).unwrap());
        cache.clear();
        assert!(cache.preview(1).is_none());
    }

    #[test]
    fn preview_window_keeps_neighbours_raw_and_spills_the_rest() {
        let mut cache = PageCache::with_fixed_dir("test-window");
        cache.set_window(5, 1);
        for page in 1..=8 {
            cache.insert(page as i32, Pixmap::new(16, 16).unwrap());
        }
        for page in [4, 5, 6] {
            let kind = match cache.pages.get(&page) {
                Some(Snapshot::Raw(_)) => "raw",
                Some(Snapshot::Png(_)) => "png",
                Some(Snapshot::File(_)) => "file",
                None => "missing",
            };
            assert!(kind == "raw", "page {page} is {kind}, window {:?}", cache.window);
        }
        for page in [1, 2, 3, 7, 8] {
            assert!(matches!(cache.pages.get(&page), Some(Snapshot::File(_))),
                "page {page} should be on disk");
        }
        assert!(cache.take(2).is_some(), "an evicted page must come back from disk");
        cache.set_window(7, 1);
        assert!(matches!(cache.pages.get(&6), Some(Snapshot::Raw(_))),
            "a page still inside the new window stays raw");
        assert!(matches!(cache.pages.get(&5), Some(Snapshot::File(_))),
            "a page leaving the window is written to disk");
        // Re-saving a disk page inside the window brings it back to memory.
        assert!(cache.take(7).is_some());
        cache.insert(7, Pixmap::new(16, 16).unwrap());
        assert!(matches!(cache.pages.get(&7), Some(Snapshot::Raw(_))));
        cache.clear();
    }

    #[test]
    fn more_than_twenty_pages_spill_restore_replace_and_clear_losslessly() {
        let mut cache = PageCache::default(); cache.budget = 512;
        for page in 1..=45 {
            let mut pixmap = Pixmap::new(32, 24).unwrap();
            pixmap.fill(tiny_skia::Color::from_rgba8(page, 150, 40, 97));
            cache.insert(page as i32, pixmap);
        }
        assert!(cache.pages.values().any(|p| matches!(p, Snapshot::File(_))));
        for page in (1..=45).rev() {
            let mut expected = Pixmap::new(32, 24).unwrap();
            expected.fill(tiny_skia::Color::from_rgba8(page, 150, 40, 97));
            assert_eq!(cache.get(&(page as i32)).unwrap().data(), expected.data());
        }
        cache.insert(3, Pixmap::new(7, 9).unwrap());
        let restored = cache.get(&3).unwrap();
        assert_eq!((restored.width(), restored.height()), (7, 9));
        cache.remove(&2); assert!(cache.get(&2).is_none());
        let directory = cache.directory.clone().unwrap();
        drop(cache); assert!(!directory.exists());
    }
    #[cfg(unix)]
    #[test]
    fn unavailable_spill_directory_keeps_ink_in_memory() {
        let mut cache = PageCache::default();
        cache.budget = 0; cache.directory = Some(PathBuf::from("/dev/null/cache"));
        let mut pixmap = Pixmap::new(8, 8).unwrap(); pixmap.fill(tiny_skia::Color::WHITE);
        cache.insert(30, pixmap.clone());
        assert_eq!(cache.get(&30).unwrap().data(), pixmap.data());
    }
    #[test]
    fn spill_decision_honours_local_and_global_budgets() {
        // 双屏时总占用会超过单实例份额：只要全进程超预算就要落盘。
        assert!(!should_spill(10, 100, 10, 100));
        assert!(should_spill(101, 100, 10, 1_000));
        assert!(should_spill(10, 100, 101, 100));
    }
}

#[cfg(test)]
mod perf_notes {
    use super::*;
    use std::time::Instant;

    /// Run with: cargo test --release -- --ignored --nocapture flip_cost
    #[test]
    #[ignore]
    fn flip_cost_1080p() {
        let mut source = Pixmap::new(1920, 1080).unwrap();
        // A realistic ink pattern: a few thousand translucent stroke pixels.
        for y in (100..900).step_by(17) {
            for x in (100..1800).step_by(3) {
                let i = ((y * 1920 + x) * 4) as usize;
                source.data_mut()[i..i + 4].copy_from_slice(&[40, 20, 10, 120]);
            }
        }
        let t = Instant::now();
        let copy = super::super::app::clone_pixmap(&source);
        println!("clone_pixmap: {:?}", t.elapsed());
        let t = Instant::now();
        let mut blank = Pixmap::new(1920, 1080).unwrap();
        blank.fill(tiny_skia::Color::TRANSPARENT);
        println!("allocate+fill: {:?}", t.elapsed());
        let mut cache = PageCache::default();
        cache.budget = 64 * 1024 * 1024;
        let t = Instant::now();
        cache.insert(1, copy);
        println!("insert(png encode): {:?}", t.elapsed());
        let t = Instant::now();
        let back = cache.get(&1).unwrap();
        println!("get(png decode): {:?}", t.elapsed());
        let t = Instant::now();
        let _ = super::super::app::clone_pixmap(&back);
        println!("fit same size (clone): {:?}", t.elapsed());
    }
}
