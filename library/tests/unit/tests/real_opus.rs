use std::os::unix::fs::FileExt;

struct FileReader(std::fs::File);
impl library_unit::series::ReadAt for FileReader {
    fn read_at(&self, offset: u32, out: &mut [u8]) -> i32 {
        match self.0.read_at(out, offset as u64) {
            Ok(n) => n as i32,
            Err(_) => -1,
        }
    }
}

#[test]
fn parse_all_books_library_sidecars() {
    let mut total = 0usize;
    let mut with_series = 0usize;
    let mut missing = Vec::new();
    fn walk(dir: &std::path::Path, total: &mut usize, with_series: &mut usize, missing: &mut Vec<String>) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, total, with_series, missing);
            } else if p.file_name().is_some_and(|n| n == "metadata.opf") {
                *total += 1;
                let text = std::fs::read_to_string(&p).unwrap_or_default();
                let has_tag = text.contains("calibre:series") || text.contains("belongs-to-collection");
                let f = std::fs::File::open(&p).unwrap();
                let meta = library_unit::series::extract_opf_metadata(&FileReader(f));
                let parsed = meta.is_some_and(|m| !m.series.is_empty());
                if parsed { *with_series += 1; }
                if has_tag && !parsed { missing.push(format!("{}", p.display())); }
            }
        }
    }
    walk(std::path::Path::new("/var/srv/nas/media/Books Library"), &mut total, &mut with_series, &mut missing);
    println!("total={total} with_series={with_series} missing={missing:?}");
    assert!(total > 0);
    assert!(missing.is_empty());
}
