use imara_diff::{Algorithm, Diff, InternedInput, sources::byte_lines};

const CONTEXT: u32 = 3;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum LineKind {
    Title,
    File,
    Hunk,
    Context,
    Add,
    Del,
    Info,
}

pub struct DiffLine {
    pub kind: LineKind,
    pub old: Option<u32>,
    pub new: Option<u32>,
    pub text: String,
}

impl DiffLine {
    pub fn plain(kind: LineKind, text: impl Into<String>) -> Self {
        Self { kind, old: None, new: None, text: text.into() }
    }
}

pub fn lines(old: &[u8], new: &[u8], out: &mut Vec<DiffLine>) {
    if is_binary(old) || is_binary(new) {
        out.push(DiffLine::plain(LineKind::Info, "binary file"));
        return;
    }
    let input = InternedInput::new(byte_lines(old), byte_lines(new));
    let mut diff = Diff::compute(Algorithm::Histogram, &input);
    diff.postprocess_lines(&input);
    let hunks: Vec<_> = diff.hunks().collect();
    if hunks.is_empty() {
        out.push(DiffLine::plain(LineKind::Info, "no textual changes"));
        return;
    }
    let text = |t: &imara_diff::Token| render(input.interner[*t]);
    let before_len = input.before.len() as u32;
    let mut i = 0;
    while i < hunks.len() {
        let mut j = i;
        while j + 1 < hunks.len() && hunks[j + 1].before.start - hunks[j].before.end <= 2 * CONTEXT {
            j += 1;
        }
        let start_b = hunks[i].before.start.saturating_sub(CONTEXT);
        let start_a = hunks[i].after.start - (hunks[i].before.start - start_b);
        let end_b = (hunks[j].before.end + CONTEXT).min(before_len);
        let header = out.len();
        out.push(DiffLine::plain(LineKind::Hunk, ""));
        let (mut b, mut a) = (start_b, start_a);
        let context =|out: &mut Vec<DiffLine>, b: &mut u32, a: &mut u32, until: u32| {
            while *b < until {
                out.push(DiffLine {
                    kind: LineKind::Context,
                    old: Some(*b + 1),
                    new: Some(*a + 1),
                    text: text(&input.before[*b as usize]),
                });
                *b += 1;
                *a += 1;
            }
        };
        for hunk in &hunks[i..=j] {
            context(out, &mut b, &mut a, hunk.before.start);
            for k in hunk.before.clone() {
                out.push(DiffLine { kind: LineKind::Del, old: Some(k + 1), new: None, text: text(&input.before[k as usize]) });
            }
            for k in hunk.after.clone() {
                out.push(DiffLine { kind: LineKind::Add, old: None, new: Some(k + 1), text: text(&input.after[k as usize]) });
            }
            b = hunk.before.end;
            a = hunk.after.end;
        }
        context(out, &mut b, &mut a, end_b);
        let range = |start: u32, len: u32| format!("{},{len}", if len == 0 { start } else { start + 1 });
        out[header].text = format!("@@ -{} +{} @@", range(start_b, end_b - start_b), range(start_a, a - start_a));
        i = j + 1;
    }
}

fn is_binary(data: &[u8]) -> bool {
    data[..data.len().min(8000)].contains(&0)
}

fn render(line: &[u8]) -> String {
    let line = line.strip_suffix(b"\n").unwrap_or(line);
    let line = line.strip_suffix(b"\r").unwrap_or(line);
    String::from_utf8_lossy(line).replace('\t', "    ")
}
