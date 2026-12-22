//! State fixtures of what a reply does to the page a person reads: a formula's reply, good or failed, moves nothing they
//! look at, a covered pane's page is whole when it is uncovered, and a pane made another size keeps a formula's shape.

use crate::net::transport::OutgoingReq;
use crate::ui::*;
use std::time::{Duration, Instant};

const HOST: &str = "<host-replies>";

/// A formula's SVG as MathJax's is measured, `w` by `h` ex, drawn as one light rectangle, so its shape is read off the
/// screen.
fn block_svg(w: f32, h: f32) -> Vec<u8> {
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}ex" height="{h}ex" viewBox="0 0 {w} {h}" style="vertical-align: 0ex;"><rect width="{w}" height="{h}" fill="#ffffff"/></svg>"##
    )
    .into_bytes()
}

/// A page of `n` numbered lines, a paragraph each, from `from`.
fn lines(from: usize, n: usize) -> String { (from..from + n).map(|i| format!("line {i}\n\n")).collect() }

impl State {
    /// Rows `r1` and `r2` of one computer, whose requests come out of the receiver.
    fn two_rows(&mut self) -> tokio::sync::mpsc::UnboundedReceiver<OutgoingReq> {
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        self.conns = vec![(HOST.to_string(), tx)];
        let rows = ["default", "r1", "r2"].map(|slug| {
            let mut row = nav::ws_info(slug, &format!("{slug}-session"));
            row.workspace_id = format!("id-{slug}");
            row.is_default = slug == "default";
            if row.is_default {
                row.agent = "none".into();
            }
            row
        });
        self.on_workspaces(HOST.to_string(), rows.to_vec());
        self.to_row("r1");
        rx
    }

    fn to_row(&mut self, slug: &str) { self.switch_to_workspace(HOST.to_string(), Some(slug.into()), None, true); }

    /// The daemon's reply for `node`, through the window's own handler, as a changed file's re-fetch brings it.
    fn page_reply(&mut self, node: &str, page: &str) {
        let generation = self.next_refetch_gen();
        let (host, row) = (self.selected.host().clone(), self.selected.workspace_id().clone());
        self.on_preview(host, Some(node.into()), row, "text/markdown".into(), page.as_bytes().to_vec(), None, generation);
    }

    /// Frames until every formula of the page that has a picture has it drawn, and two more.
    fn draw_formulas(&mut self) -> anyhow::Result<()> {
        let begun = Instant::now();
        let mut still = 0;
        while still < 3 {
            self.redraw()?;
            let waits = self.shaped.md().media_blocks.iter().any(|block| match block {
                crate::ui::preview::markdown::MediaBlock::Math { latex, display, .. } =>
                    self.md_media.math(&(latex.clone(), *display)).is_some_and(|entry| entry.rasterised.is_none()),
                _ => false,
            });
            still = if waits { 0 } else { still + 1 };
            anyhow::ensure!(begun.elapsed() < Duration::from_secs(20), "the page's formulas were not drawn");
            std::thread::sleep(Duration::from_millis(2));
        }
        // A picture asked for again at another size is drawn by the worker's child: time for it, and the frame that takes it.
        std::thread::sleep(Duration::from_millis(400));
        self.redraw()?;
        self.redraw()
    }

    /// The next frame's pixels where the preview was last seen.
    fn pane_pixels(&mut self) -> anyhow::Result<image::RgbaImage> {
        let path = std::env::temp_dir().join(format!("sot-formula-replies-{}.png", std::process::id()));
        self.capture.request_selfie(path.clone());
        self.redraw()?;
        let shot = image::open(&path).map_err(|e| anyhow::anyhow!("the frame was not read back: {e}")).map(|i| i.to_rgba8());
        let _ = std::fs::remove_file(&path);
        let (shot, pane) = (shot?, self.shaped.rect());
        let (x, y) = (pane.x as u32, pane.y as u32);
        Ok(image::imageops::crop_imm(&shot, x, y, (pane.w as u32).min(shot.width() - x), (pane.h as u32).min(shot.height() - y)).to_image())
    }

    /// The screen's light rectangles inside the preview, top to bottom: each run of rows that hold at least eight light
    /// pixels side by side, with the widest run's left, its top, its width and its height. Text has no such run.
    fn light_blocks(&mut self) -> anyhow::Result<Vec<(u32, u32, u32, u32)>> {
        let path = std::env::temp_dir().join(format!("sot-formula-replies-{}.png", std::process::id()));
        self.capture.request_selfie(path.clone());
        self.redraw()?;
        let shot = image::open(&path).map_err(|e| anyhow::anyhow!("the frame was not read back: {e}")).map(|i| i.to_rgba8());
        let _ = std::fs::remove_file(&path);
        let (shot, pane) = (shot?, self.shaped.rect());
        let (left, right) = (pane.x.max(0.0) as u32, ((pane.x + pane.w) as u32 + 4).min(shot.width()));
        let mut found: Vec<(u32, u32, u32, u32)> = Vec::new();
        for y in pane.y as u32..((pane.y + pane.h) as u32).min(shot.height()) {
            let (mut run, mut best) = (0u32, (0u32, 0u32));
            for x in left..right {
                run = if shot.get_pixel(x, y).0[..3].iter().all(|c| *c > 235) { run + 1 } else { 0 };
                if run > best.1 {
                    best = (x + 1 - run, run);
                }
            }
            if best.1 < 8 {
                continue;
            }
            match found.last_mut() {
                Some((x, top, w, h)) if *top + *h == y => {
                    if best.1 > *w {
                        (*x, *w) = best;
                    }
                    *h += 1;
                }
                _ => found.push((best.0, y, best.1, 1)),
            }
        }
        // An edge row blended to grey is no block of its own.
        found.retain(|(_, _, _, h)| *h > 2);
        Ok(found)
    }

    /// What stands at the top of the pane: the text of the first row drawn there, a table's row included, and how far
    /// below the pane's top it starts.
    fn at_the_top(&self) -> (String, f32) {
        let (rect, scroll) = (self.shaped.rect(), self.shaped.scroll_px());
        let run = self.shaped.md().buffer.layout_runs().find(|run| run.line_top + run.line_height > scroll + 0.5 && !run.text.trim().is_empty());
        let Some(run) = run else { return Default::default() };
        let targets = self.collect_media_paint_targets(rect, scroll);
        let places = super::super::media::table_places(&self.shaped.md().media_blocks, &targets);
        let top = rect.y + crate::ui::render::text::EXTRA_TOP_PAD_PX;
        let table = places.iter().find(|(_, place)| place.y < top + 0.5 && place.y + place.h > top + 0.5);
        if let Some((table, place)) = table {
            let blocks = self.shaped.md().media_blocks.iter().filter_map(|block| match block {
                crate::ui::preview::markdown::MediaBlock::Table { rendered, line_h_px, .. } => Some((rendered, *line_h_px)),
                _ => None,
            });
            if let Some((rendered, pitch)) = blocks.into_iter().nth(*table) {
                // The first row from the top on that holds text.
                let from = ((top + 0.5 - place.y) / pitch).floor() as usize;
                let row = rendered.lines().enumerate().skip(from).find(|(_, line)| line.contains("row"));
                if let Some((row, line)) = row {
                    let name = line.split('│').nth(1).unwrap_or_default().trim().to_owned();
                    return (name, place.y + row as f32 * pitch - top);
                }
            }
        }
        (run.text.trim().to_owned(), run.line_top - scroll)
    }

    fn cover_with_the_repl(&mut self, covered: bool) -> anyhow::Result<()> {
        let mut presses = 0;
        while self.preview_covered() != covered || (!covered && self.layout_help.drawer() != DrawerContent::Closed) {
            let base = self.settings.resolve_preset(self.monitor_aspect);
            let effect = self.layout_help.cycle_drawer(DrawerContent::Repl, self.focus_prompts.focus(), base);
            effect.apply(self, None);
            self.redraw()?;
            presses += 1;
            anyhow::ensure!(presses < 6, "the drawer's key never left the preview covered: {covered}");
        }
        Ok(())
    }

    /// A page read again under a full-height drawer, a formula whose reply comes there, and a text-size step there: uncovered,
    /// the page's formulas are drawn as they are in a pane never covered. Then a pane made narrow and wide again: a formula
    /// wider than the pane keeps its shape and fits the pane it is in, in the text and in a cell, and has its own size
    /// back when the pane has room for it.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child; no libtest body can construct one")]
    pub(in crate::ui) fn a_formula_is_sized_by_the_pane_it_is_seen_in(&mut self) -> anyhow::Result<()> {
        let _rx = self.two_rows();
        let mut failed = Vec::new();
        let mut check = |held: bool, words: String| if !held { failed.push(words) };
        let page = |tail: &str| format!("| a | $c$ |\n|---|---|\n| x | $c$ |\n\n$c$ in text {tail}\n");
        self.cover_with_the_repl(false)?;
        self.page_reply("files:cover.md", &page("one"));
        self.on_math_rendered("c".into(), block_svg(6.0, 2.0), 8.0, false);
        self.draw_formulas()?;
        let open = self.light_blocks()?;
        anyhow::ensure!(open.len() == 3, "the page's three formulas are not on the screen: {open:?}");
        // The file changes under the drawer.
        self.cover_with_the_repl(true)?;
        self.page_reply("files:cover.md", &page("two"));
        self.redraw()?;
        self.redraw()?;
        self.cover_with_the_repl(false)?;
        self.draw_formulas()?;
        let got = self.light_blocks()?;
        check(got == open, format!("a page read again under a cover shows {got:?}, not {open:?}"));
        // Nothing of the page is on the drawer that covers it: two pages with nothing in common, one with text selected.
        self.page_reply("files:one.md", &lines(0, 80));
        self.redraw()?;
        let (at, line_h) = (self.shaped.rect(), self.shaped.md().line_height());
        let from = self.shaped.hit((at.x + 1.0, at.y + 3.0 * line_h), true);
        self.shaped.press(from);
        self.shaped.extend_drag((at.x + 60.0, at.y + at.h - line_h));
        self.shaped.release();
        self.cover_with_the_repl(true)?;
        let with_text = self.pane_pixels()?;
        check(self.shaped.selected_text().is_some(), String::from("the selection was lost under the cover"));
        self.page_reply("files:two.md", "`code` ~~struck~~\n");
        let without = self.pane_pixels()?;
        check(with_text == without, String::from("the covered page shows on the drawer"));
        self.cover_with_the_repl(false)?;
        // A formula first drawn under the drawer.
        self.cover_with_the_repl(true)?;
        self.page_reply("files:cover.md", &page("three").replace("$c$", "$d$"));
        self.on_math_rendered("d".into(), block_svg(6.0, 2.0), 8.0, false);
        for _ in 0..20 {
            self.redraw()?;
            std::thread::sleep(Duration::from_millis(20));
        }
        self.cover_with_the_repl(false)?;
        self.draw_formulas()?;
        let got = self.light_blocks()?;
        check(got == open, format!("a formula whose reply came under a cover shows {got:?}, not {open:?}"));

        // One formula in the text and one in a cell, each of the pane's width less a little: 1.1 ex to the em's half.
        let pane = self.shaped.rect().w;
        let em = self.shaped.md().body_em();
        let (text_w, cell_w) = (0.8 * pane, 0.6 * pane);
        let ex = |px: f32, scale: f32| px / (0.5 * em * scale);
        self.page_reply("files:wide.md", "$w$\n\n| $v$ |\n|---|\n| x |\n");
        self.on_math_rendered("w".into(), block_svg(ex(text_w, 1.0), ex(text_w / 12.0, 1.0)), 8.0, false);
        self.on_math_rendered("v".into(), block_svg(ex(cell_w, 0.85), ex(cell_w / 12.0, 0.85)), 8.0, false);
        self.draw_formulas()?;
        let wide = self.light_blocks()?;
        anyhow::ensure!(wide.len() == 2, "the two formulas are not on the screen: {wide:?}");
        let near = |got: u32, want: f32| (got as f32 - want).abs() <= 3.0;
        check(near(wide[0].2, text_w) && near(wide[1].2, cell_w), format!("the formulas are {wide:?} wide, not {text_w} and {cell_w}"));
        let size = self.window.inner_size();
        self.canvas.resize(self.gpu.queue(), size.width * 2 / 5, size.height);
        self.redraw()?;
        self.draw_formulas()?;
        // The table scrolled to its formula's left: scaled to the pane, it is seen whole there.
        let entry = &self.md_media.tables()[0];
        let left = entry.buffer.lines[1].layout_opt().as_ref().and_then(|rows| rows.first()?.glyphs.get(2)).map_or(0.0, |glyph| glyph.x);
        self.md_media.scroll_tables_right(left);
        let (narrow, room) = (self.light_blocks()?, self.shaped.rect().w);
        check(room < 0.55 * pane && narrow.len() == 2, format!("a pane of {room} px (it was {pane}) shows {narrow:?}"));
        for (name, (_, _, w, h)) in ["the text's", "the cell's"].iter().zip(&narrow) {
            check(*w as f32 <= room + 1.0 && *w as f32 >= room - 3.0, format!("{name} formula is {w} px wide in a pane of {room}"));
            // Its top and bottom rows may be blended to grey, where it starts between two rows.
            check((*w as f32 / 12.0 - *h as f32).abs() < 2.0, format!("{name} formula is {w} by {h} px, not 12 times as wide as high"));
        }
        self.md_media.reset_table_scroll();
        self.canvas.resize(self.gpu.queue(), size.width, size.height);
        self.redraw()?;
        self.draw_formulas()?;
        let back = self.light_blocks()?;
        check(back.len() == 2 && back.iter().zip(&wide).all(|(b, w)| near(b.2, w.2 as f32) && near(b.3, w.3 as f32)),
            format!("back in a pane of {pane} px the formulas are {back:?}, not {wide:?}"));
        // First seen in the narrow pane, then in the wide one.
        self.canvas.resize(self.gpu.queue(), size.width * 2 / 5, size.height);
        self.redraw()?;
        self.page_reply("files:wide.md", "$w'$\n\n| $v'$ |\n|---|\n| x |\n");
        self.on_math_rendered("w'".into(), block_svg(ex(text_w, 1.0), ex(text_w / 12.0, 1.0)), 8.0, false);
        self.on_math_rendered("v'".into(), block_svg(ex(cell_w, 0.85), ex(cell_w / 12.0, 0.85)), 8.0, false);
        self.draw_formulas()?;
        self.canvas.resize(self.gpu.queue(), size.width, size.height);
        self.redraw()?;
        self.draw_formulas()?;
        let grown = self.light_blocks()?;
        check(grown.len() == 2 && grown.iter().zip(&wide).all(|(b, w)| near(b.2, w.2 as f32) && near(b.3, w.3 as f32)),
            format!("formulas first seen in a narrow pane are {grown:?} in the wide one, not {wide:?}"));
        anyhow::ensure!(failed.is_empty(), "{}", failed.join("; "));
        Ok(())
    }

    /// A reply for a formula, good or failed, moves nothing the person looks at: the row of text at the pane's top stays
    /// where it is, in the text and inside a table, whatever the formulas above it came to, and so does the selection and
    /// the tables' sideways scroll, which a changed file keeps too. A page whose formulas arrive one by one takes no
    /// other session's built tables. A failed formula is asked for again once at each reply for a page that shows it, its
    /// source standing until its picture is drawn, and by nothing else.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child; no libtest body can construct one")]
    pub(in crate::ui) fn a_formulas_reply_moves_nothing_a_person_looks_at(&mut self) -> anyhow::Result<()> {
        let mut rx = self.two_rows();
        self.settings.smooth_scroll_ms = 0;
        let at_once = Duration::ZERO;
        let mut failed = Vec::new();
        let mut check = |held: bool, words: String| if !held { failed.push(words) };
        self.cover_with_the_repl(false)?;
        // In the text, below formulas of the text and of a table.
        let rows: String = (0..6).map(|r| format!("| row {r} | $t_{r}$ |\n")).collect();
        let page = format!("Start with $a$.\n\n$$b$$\n\n| h | k |\n|---|---|\n{rows}\n{}Then $e$ and text.\n\n{}", lines(0, 40), lines(40, 60));
        self.page_reply("files:read.md", &page);
        self.redraw()?;
        self.shaped.scroll_by(40, Instant::now(), at_once);
        self.redraw()?;
        // Two lines selected, below the pane's top.
        let line_h = self.shaped.md().line_height();
        let pane = self.shaped.rect();
        let from = self.shaped.hit((pane.x + 1.0, pane.y + 6.5 * line_h), true);
        self.shaped.press(from);
        self.shaped.extend_drag((pane.x + 60.0, pane.y + 9.5 * line_h));
        self.shaped.release();
        let selected = self.shaped.selected_text();
        anyhow::ensure!(selected.as_ref().is_some_and(|text| text.contains("line")), "nothing is selected: {selected:?}");
        let top = self.at_the_top();
        anyhow::ensure!(top.0.starts_with("line") || self.shaped.scroll() > 0.0, "the page is not scrolled into its lines: {top:?}");
        type Reply = Box<dyn Fn(&mut State)>;
        let good = |latex: &'static str, display, w, h| -> Reply { Box::new(move |s: &mut State| s.on_math_rendered(latex.into(), block_svg(w, h), 8.0, display)) };
        let bad = |latex: &'static str, display| -> Reply { Box::new(move |s: &mut State| s.on_math_render_failed(latex.into(), display, "no renderer".into())) };
        let replies = [
            ("a formula of another page fails", bad("nowhere", false)), ("the first formula fails", bad("a", false)),
            ("a display formula arrives", good("b", true, 20.0, 31.0)), ("a tall formula arrives in a table above", good("t_2", false, 6.0, 9.0)),
            ("a formula of a table above fails", bad("t_4", false)), ("a formula below arrives", good("e", false, 6.0, 2.0)),
        ];
        for (name, reply) in &replies {
            reply(self);
            for _ in 0..3 {
                self.redraw()?;
            }
            let now = self.at_the_top();
            check(now.0 == top.0 && (now.1 - top.1).abs() <= 1.0, format!("{name}: {now:?} is at the pane's top, not {top:?}"));
            check(self.shaped.selected_text() == selected, format!("{name}: {:?} is selected, not {selected:?}", self.shaped.selected_text()));
        }
        // Inside a table whose rows above grow.
        let rows: String = (0..70).map(|r| if r < 6 { format!("| row {r} | $u_{r}$ |\n") } else { format!("| row {r} | text |\n") }).collect();
        self.page_reply("files:table.md", &format!("| h | k |\n|---|---|\n{rows}"));
        self.redraw()?;
        self.shaped.scroll_by(15, Instant::now(), at_once);
        self.redraw()?;
        let top = self.at_the_top();
        anyhow::ensure!(top.0.starts_with("row"), "the pane's top is not in the table: {top:?}");
        for (latex, h) in [("u_1", 9.0), ("u_3", 2.0), ("u_5", 14.0)] {
            self.on_math_rendered(latex.into(), block_svg(6.0, h), 8.0, false);
            self.redraw()?;
            self.redraw()?;
            let now = self.at_the_top();
            check(now.0 == top.0 && (now.1 - top.1).abs() <= 1.0, format!("`{latex}` arrives in the table: {now:?} is at the top, not {top:?}"));
        }

        // The sideways scroll, through replies and through changes of the file: the words at the left edge stay there,
        // though the columns left of them take their formulas' widths.
        let words: String = (0..60).map(|n| format!("w{n} ")).collect();
        let wide = |n: usize| format!("| $s_1$ | $s_2$ | {words} |\n|---|---|---|\n| a | b | version {n} |\n");
        let at_left = |s: &State| {
            let entry = &s.md_media.tables()[0];
            let row = entry.buffer.lines[1].text().to_owned();
            let at = s.md_media.table_scroll_px() / (entry.natural_w_px / row.chars().count() as f32);
            let from = (at + 0.01).floor();
            (row.chars().skip(from as usize).take(12).collect::<String>(), ((at - from) * 10.0).round())
        };
        self.page_reply("files:side.md", &wide(0));
        self.redraw()?;
        self.redraw()?;
        self.md_media.scroll_tables_right(200.0);
        self.redraw()?;
        let left = at_left(self);
        anyhow::ensure!(left.0.contains('w'), "the table is not scrolled into its words: {left:?}");
        self.on_math_rendered("s_1".into(), block_svg(12.0, 2.0), 8.0, false);
        self.redraw()?;
        self.redraw()?;
        check(at_left(self) == left, format!("a formula's reply left {:?} at the left edge, not {left:?}", at_left(self)));
        self.on_math_render_failed("s_2".into(), false, "no renderer".into());
        self.redraw()?;
        self.redraw()?;
        check(at_left(self) == left, format!("a formula's failure left {:?} at the left edge, not {left:?}", at_left(self)));
        for n in 1..4 {
            self.page_reply("files:side.md", &wide(n));
            self.redraw()?;
            self.on_math_render_failed("s_2".into(), false, "no renderer".into());
            self.redraw()?;
            self.redraw()?;
            check(at_left(self) == left, format!("rewrite {n} left {:?} at the left edge, not {left:?}", at_left(self)));
        }
        // Another file starts at its left edge.
        self.page_reply("files:other.md", &format!("| {} |\n|---|\n| b |\n", "wide text ".repeat(40)));
        self.redraw()?;
        check(self.md_media.table_scroll_px() == 0.0, format!("another file's table starts at {}", self.md_media.table_scroll_px()));

        // A failed formula is asked for again.
        let mut asked = |s: &mut State| {
            let _ = s;
            let mut n = 0;
            while let Ok(request) = rx.try_recv() {
                n += usize::from(matches!(request, OutgoingReq::MathRender { ref latex, .. } if latex == "z"));
            }
            n
        };
        let source = |s: &State| s.shaped.md().buffer.lines.iter().any(|line| line.text().contains("$z$"));
        let page = |n: usize| format!("Version {n} has $z$ in it.\n");
        self.page_reply("files:retry.md", &page(0));
        self.redraw()?;
        check(asked(self) == 1, String::from("a page's first reply did not ask for its formula once"));
        self.on_math_render_failed("z".into(), false, "no renderer".into());
        for _ in 0..5 {
            self.redraw()?;
        }
        check(source(self) && asked(self) == 0, String::from("a failed formula does not stand as its source, or was asked for with no reply for its page"));
        // Another session and back: nothing is asked, and its source stands.
        self.to_row("r2");
        self.page_reply("files:else.md", "Another page.\n");
        self.redraw()?;
        self.to_row("r1");
        self.redraw()?;
        check(source(self), String::from("on a return the failed formula's place is empty"));
        check(asked(self) == 0, String::from("a return with no reply for the page asked for its failed formula"));
        // Each reply for the page asks once, the source standing meanwhile; a second reply before the answer asks nothing.
        self.page_reply("files:retry.md", &page(1));
        self.redraw()?;
        check(source(self), String::from("a retry leaves the formula's place empty while it waits"));
        check(asked(self) == 1, String::from("a reply for the page did not ask for its failed formula once"));
        self.page_reply("files:retry.md", &page(2));
        self.redraw()?;
        check(asked(self) == 0, String::from("a formula being asked for was asked for twice"));
        self.on_math_render_failed("z".into(), false, "no renderer".into());
        self.redraw()?;
        self.page_reply("files:retry.md", &page(3));
        self.redraw()?;
        check(asked(self) == 1, String::from("a formula that failed twice was not asked for a third time"));
        // Drawn at last: the picture takes the source's place, and nothing is asked again.
        self.on_math_rendered("z".into(), block_svg(12.0, 2.0), 8.0, false);
        let begun = Instant::now();
        while source(self) && begun.elapsed() < Duration::from_secs(20) {
            self.redraw()?;
            std::thread::sleep(Duration::from_millis(2));
        }
        self.draw_formulas()?;
        let blocks = self.light_blocks()?;
        check(!source(self) && blocks.len() == 1, format!("the formula drawn at its retry shows {blocks:?}"));
        self.page_reply("files:retry.md", &page(4));
        self.redraw()?;
        check(asked(self) == 0 && !source(self), String::from("a drawn formula was asked for again"));

        // Formulas arriving one by one in one session, and the tables another session had built.
        let words = "word ".repeat(22);
        let big: String = (0..4).map(|t| format!("| {words}| {words}|\n|---|---|\n{}\n", format!("| {t} {words}| {words}|\n").repeat(150))).collect();
        self.page_reply("files:big.md", &big);
        for _ in 0..4 {
            self.redraw()?;
        }
        let built = |s: &State| s.md_media.tables().iter().flat_map(|entry| &entry.buffer.lines).filter(|line| line.layout_opt().is_some()).count();
        self.redraw()?;
        let had = built(self);
        self.to_row("r2");
        let rows: String = (0..12).map(|r| format!("| $k_{{{r}}}$ | {} |\n", "word ".repeat(170))).collect();
        self.page_reply("files:arriving.md", &format!("| h | k |\n|---|---|\n{rows}"));
        self.redraw()?;
        for r in 0..12 {
            self.on_math_rendered(format!("k_{{{r}}}"), block_svg(4.0 + r as f32, 2.0), 8.0, false);
            self.redraw()?;
        }
        self.to_row("r1");
        self.redraw()?;
        let back = built(self);
        check(had > 0 && back >= had, format!("the first session's tables came back with {back} rows built, of {had}"));
        anyhow::ensure!(failed.is_empty(), "{}", failed.join("; "));
        Ok(())
    }
}
