use super::*;
use std::fs;
use std::path::Path;
use Tool::*;
const SAMPLE: &[u8] = include_bytes!("../tests/sample.png");
fn rgb(i: &Image) -> Vec<u32> {
    i.data.iter().map(|c| c & 0xffffff).collect()
}
fn pin(x: i32, y: i32, s: &str) -> Mark {
    let mut m = Mark::new(Pin, pt(x, y), GOLD, 4);
    m.text = s.to_string();
    m
}
fn sample() -> Doc {
    let mut doc = Doc::new(Image::decode(SAMPLE).unwrap());
    doc.put(0, pin(982, 42, "Увеличь контраст кнопки на светлом фоне."));
    doc.put(
        1,
        pin(
            307,
            434,
            "Перенеси кнопку ближе к описанию. Оставь отступ 24 px.",
        ),
    );
    doc.put(
        2,
        pin(844, 691, "Уточни, входит ли гид в число участников."),
    );
    doc
}
fn output(name: &str) -> PathBuf {
    let dir = Path::new("artifacts/rust");
    fs::create_dir_all(dir).unwrap();
    dir.join(name)
}
fn dump(name: &str, img: &Image) {
    fs::write(output(name), img.encode("png").unwrap()).unwrap();
}
#[test]
fn pixel_boundaries() {
    let r = R::new(0, 0, 800, 480);
    assert_eq!(
        input::resized(pt(300, 330), pt(-70, 500), R::default(), 0, r),
        R::new(0, 330, 300, 150)
    );
    let old = R::new(15, 35, 45, 48);
    assert_eq!(
        input::resized(pt(22, 40), pt(790, 468), old, 16, r),
        R::new(755, 432, 45, 48)
    );
    assert_eq!(
        input::resized(pt(15, 35), pt(20, 42), old, 5, r),
        R::new(20, 42, 40, 41)
    );
    assert!(Image::new(1000000, 1000000, 0).is_err());
    assert!(Image::new(0, 0, 0).is_err());
}
#[test]
fn crop_and_export() {
    let _engine = Engine::start().unwrap();
    let doc = sample();
    let mut e = Editor::new(doc, true);
    e.resize(R::new(100, 360, 465, 170)).unwrap();
    assert_eq!(e.doc.f.marks.len(), 1);
    assert_eq!(e.doc.f.marks[0].a, pt(207, 74));
    assert!(e.doc.f.feedback().contains("1. [x=207, y=74"));
    let clean = e.doc.f.export(false).unwrap();
    assert_eq!((clean.w, clean.h), (465, 170));
    assert_eq!(
        clean.data[0] & 0xffffff,
        e.source.data[360 * 1200 + 100] & 0xffffff
    );
    let both = e.doc.f.export(true).unwrap();
    assert_eq!((both.w, both.h), (465, 170));
    assert!(rgb(&both) != rgb(&clean));
    let both = e.doc.f.export_list(true).unwrap();
    assert!(both.w > 465);
    assert_eq!(
        rgb(&both.crop(R::new(0, 0, 465, 170)).unwrap()),
        rgb(&clean)
    );
}
#[test]
fn editing() {
    let _engine = Engine::start().unwrap();
    let mut e = Editor::new(sample(), true);
    e.begin(3, pin(723, 27, "Новая точка"));
    assert_eq!(e.effective().pins().count(), 4);
    e.finish(false);
    assert_eq!(e.doc.f.marks.len(), 3);
    e.begin(1, pin(310, 407, "Новая строка\r\n第二行 📝"));
    e.finish(true);
    assert!(e.doc.f.feedback().contains("Новая строка\r\n   第二行"));
    e.doc.delete(0);
    assert_eq!(e.doc.f.badges()[1].n, 2);
    e.undo(false).unwrap();
    assert_eq!(e.doc.f.pins().count(), 3);
    e.undo(true).unwrap();
    assert_eq!(e.doc.f.pins().count(), 2);
    e.undo(false).unwrap();
    e.select(Some(1));
    e.set_style(Some(0xff4444), None);
    assert_eq!(e.doc.f.marks[1].color, 0xff4444);
    assert!(!e.doc.can(true));
    let mut line = Mark::new(Line, pt(0, 0), GOLD, 4);
    line.extend(pt(91, 3), true);
    assert_eq!(line.b.y, 0);
    assert!(line.hit(pt(50, 1), 2.));
    assert!(!line.hit(pt(52, 40), 1.));
}
#[test]
fn pins_and_zoom() {
    let mut doc = Doc::new(Image::new(1200, 780, 0).unwrap());
    for (i, p) in [(3, 3), (9, 8), (15, 16), (1199, 779)]
        .into_iter()
        .enumerate()
    {
        doc.put(i, pin(p.0, p.1, "тест"))
    }
    let b = doc.f.badges();
    assert!(b.iter().all(|v| doc.f.bounds().contains(v.c)));
    assert!(b[0].c.dist(b[1].c) > 28.);
    let mut e = Editor::new(doc, true);
    e.legend = false;
    assert_eq!(e.hit(b[1].c, 1.), Some(1));
    let layout = Layout::new(&e, 823, 522);
    let p = pt(307, 237);
    let pixel = layout.pixel(&e, p);
    e.zoom_at(2., p, &layout);
    assert!(Layout::new(&e, 823, 522).pixel(&e, p).dist(pixel) < 2.);
}
#[test]
fn codecs_and_project() {
    let _engine = Engine::start().unwrap();
    let mut doc = sample();
    doc.f.marks[1].label = Some(pt(420, 480));
    let mut mask = Mark::new(Cover, pt(50, 660), GOLD, 2);
    mask.b = pt(320, 730);
    doc.put(3, mask);
    let pic = doc.f.export(true).unwrap();
    assert_eq!(pic.data[(pic.w * 685 + 104) as usize] & 0xffffff, 0x15161b);
    let dib = files::from_dib(&files::dib(&pic)).unwrap();
    assert!(rgb(&dib) == rgb(&pic));
    for ext in ["png", "jpg", "bmp"] {
        let bytes = pic.encode(ext).unwrap();
        let back = Image::decode(&bytes).unwrap();
        assert_eq!((back.w, back.h), (pic.w, pic.h));
        if ext != "jpg" {
            assert!(rgb(&pic) == rgb(&back));
        }
    }
    let path = output("project.pinshot");
    files::save(&path, &doc.f, true, true).unwrap();
    assert!(files::save(&path, &doc.f, true, false).is_err());
    let read = files::load(&path).unwrap();
    assert_eq!(read.f.marks, doc.f.marks);
    assert!(rgb(&read.f.export(true).unwrap()) == rgb(&pic));
    let bad = output("broken.pinshot");
    fs::write(&bad, b"PINSHOT1\xff\xff\xff\xff").unwrap();
    assert!(files::load(&bad).is_err());
    assert!(Image::decode(&[1, 2, 3, 4]).is_err());
}
#[test]
fn previews() {
    let _engine = Engine::start().unwrap();
    let mut doc = sample();
    doc.f.marks[1].text = "Сдвинь кнопку к описанию, оставь отступ 24 px.".to_string();
    doc.f.marks[1].label = Some(pt(453, 396));
    doc.f.marks[2].a = pt(1052, 691);
    doc.f.marks[2].label = Some(pt(860, 488));
    dump("feedback.png", &doc.f.export(true).unwrap());
    let screen = R::new(0, 0, 1200, 774);
    let mut e = Editor::new(doc, true);
    let mut out = Image::new(1200, 774, 0x34343a).unwrap();
    e.imported = false;
    e.resize(R::new(42, 143, 1056, 378)).unwrap();
    e.doc
        .put(1, pin(660, 119, "Сдвинь заголовок на 20 px влево."));
    let l = ui::render(&mut out, &e, 0, pt(583, 338), false, screen, false).unwrap();
    assert_eq!(
        l.buttons.iter().filter(|(_, id)| *id == ui::COPY).count(),
        1
    );
    dump("overlay.png", &out);
    e.begin(0, e.doc.f.marks[0].clone());
    let note = ui::render(&mut out, &e, 0, pt(314, 430), false, screen, false).unwrap();
    assert!(note.input.any());
    out.draw()
        .unwrap()
        .text(&e.doc.f.marks[0].text, note.input, 16, WHITE, false);
    dump("note.png", &out);
    e.finish(false);
    let mut f = sample().f;
    for (i, t) in [Arrow, Line, Pen, Marker, Box, Oval, Text, Cover]
        .into_iter()
        .enumerate()
    {
        let mut m = Mark::new(t, pt(720, 94 + 72 * i as i32), COLORS[i % 6], 5);
        m.extend(m.a + pt(60, 26), false);
        m.extend(m.a + pt(165, 44), false);
        m.text = "Проверить".to_string();
        f.marks.push(m);
    }
    dump("tools.png", &f.export(true).unwrap());
    let mut tall = sample().f;
    tall.marks[0].text = "Новая строка\n".repeat(70);
    assert!(tall.export(true).unwrap().h > 1350);
}
#[test]
fn links() {
    assert!(files::valid_link("https://litter.catbox.moe/abc35.png"));
    assert!(!files::valid_link("https://unrelated.invalid/x.png"));
    assert!(!files::valid_link("https://litter.catbox.moe/../x.png"));
}
#[test]
#[ignore = "timing run, execute with --release --ignored --nocapture"]
fn frame_times() {
    let _engine = Engine::start().unwrap();
    for (w, h) in [(1920, 1080), (3840, 2160), (5760, 2160)] {
        let full = R::new(0, 0, w, h);
        let mut e = Editor::new(Doc::new(Image::new(w, h, 0xFFFFFF).unwrap()), false);
        let mut out = Image::screen(w, h).unwrap();
        for mode in 0..3 {
            let mut preview = preview::Preview::default();
            let mut times = vec![];
            if mode == 2 {
                e.resize(R::new(100, 80, w - 300, h - 300)).unwrap();
                e.doc.put(0, pin(125, 180, "Точка"))
            }
            for i in 0..72 {
                let cursor = pt(w - 300 + 3 * i, h - 300 + 2 * i);
                e.pending = match mode {
                    0 => None,
                    1 => Some(R::between(pt(100, 80), cursor)),
                    _ => Some(R::new(100, 80, cursor.x - 100, h - 300)),
                };
                let t = std::time::Instant::now();
                preview.render(&mut out, &e, cursor, full).unwrap();
                std::hint::black_box(&out.data);
                if i > 3 {
                    times.push(t.elapsed().as_micros())
                }
            }
            times.sort();
            println!(
                "{w}x{h} {} median={}us p95={}us",
                ["pointer", "drag", "edge"][mode],
                times[34],
                times[64]
            );
        }
    }
}
thread_local! { pub static MODIFIERS:RefCell<Vec<u16>>=const{RefCell::new(Vec::new())}; }

#[test]
fn private_desktop() {
    // No physical input, switching desktops or access to the user's clipboard.
    // A separate process owns a fresh, non-interactive Win32 window station.
    const CHILD: &str = "PINSHOT_PRIVATE_TEST";
    if std::env::var_os(CHILD).is_none() {
        let result = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "tests::private_desktop",
                "--nocapture",
                "--test-threads=1",
            ])
            .env(CHILD, "1")
            .status()
            .unwrap();
        assert!(result.success(), "Win32 child process failed: {result}");
        return;
    }
    use windows_sys::Win32::System::{StationsAndDesktops::*, Threading::GetCurrentThreadId};
    unsafe {
        let station = CreateWindowStationW(
            null(),
            CWF_CREATE_ONLY,
            (WINSTA_CREATEDESKTOP
                | WINSTA_READATTRIBUTES
                | WINSTA_ACCESSCLIPBOARD
                | WINSTA_ACCESSGLOBALATOMS
                | WINSTA_ENUMDESKTOPS) as u32,
            null(),
        );
        assert!(!station.is_null(), "create private station: {}", os_error());
        assert_ne!(
            SetProcessWindowStation(station),
            0,
            "associate station: {}",
            os_error()
        );
        let desk = CreateDesktopW(
            wide("Test").as_ptr(),
            null(),
            null(),
            0,
            DESKTOP_CREATEWINDOW | DESKTOP_CREATEMENU | DESKTOP_WRITEOBJECTS | DESKTOP_READOBJECTS,
            null(),
        );
        assert!(!desk.is_null(), "create private desktop: {}", os_error());
        assert_ne!(
            SetThreadDesktop(desk),
            0,
            "associate desktop: {}",
            os_error()
        );
        assert_eq!(GetProcessWindowStation(), station);
        assert_eq!(GetThreadDesktop(GetCurrentThreadId()), desk);
        let mut flags = USEROBJECTFLAGS::default();
        assert_ne!(
            GetUserObjectInformationW(
                station,
                UOI_FLAGS,
                (&mut flags as *mut USEROBJECTFLAGS).cast(),
                size_of::<USEROBJECTFLAGS>() as u32,
                null_mut()
            ),
            0
        );
        assert_eq!(
            flags.dwFlags & WSF_VISIBLE as u32,
            0,
            "refuse to use a visible station"
        );
        let mut app = App::new().unwrap();
        settings::check_dialog_resource(app.hwnd);
        let custom_keys = hotkeys::check_resource(app.hwnd);
        app.folder = output("actions");
        app.ensure_engine().unwrap();
        let area = R::new(0, 0, 1200, 774);
        app.show(Doc::new(Image::decode(SAMPLE).unwrap()), area, false)
            .unwrap();
        assert!(app.editor.is_some());
        let down = |a: &mut App, p: P| a.event(&mouse_msg(a.hwnd, WM_LBUTTONDOWN, p)).unwrap();
        let drag = |a: &mut App, p: P| a.event(&mouse_msg(a.hwnd, WM_MOUSEMOVE, p)).unwrap();
        let up = |a: &mut App, p: P| a.event(&mouse_msg(a.hwnd, WM_LBUTTONUP, p)).unwrap();
        let click = |a: &mut App, p: P| {
            down(a, p);
            up(a, p);
        };
        let region = |a: &App| a.editor.as_ref().unwrap().region;
        down(&mut app, pt(70, 90));
        assert_eq!(GetCapture(), app.hwnd);
        // A private station has no visible desktop compositor. Verify the
        // actual GDI copy on an isolated memory DC, including pixel readback.
        let display = Image::screen(1200, 774).unwrap();
        let mut durations = vec![];
        for i in 1..=128 {
            let p = pt(70 + 7 * i, 90 + 4 * i);
            let t = std::time::Instant::now();
            drag(&mut app, p);
            BACK.with_borrow(|b| b.as_ref().unwrap().present(display.test_dc(), area));
            durations.push(t.elapsed().as_micros());
            assert_eq!(
                app.layout.frame(app.editor.as_ref().unwrap()),
                R::new(70, 90, 7 * i, 4 * i)
            );
            assert_eq!(display.data[(p.y * area.w + p.x) as usize] & 0xffffff, GOLD);
        }
        let readback = Image::from_dc(display.test_dc(), 90, 111, 840, 433).unwrap();
        let expected = Image::decode(SAMPLE)
            .unwrap()
            .crop(R::new(90, 111, 840, 433))
            .unwrap();
        assert!(rgb(&readback) == rgb(&expected));
        durations.sort_unstable();
        println!(
            "128 frames plus full GDI blit to memory: median {} us, p95 {} us",
            durations[64], durations[121]
        );
        up(&mut app, pt(1000, 610));
        assert_eq!(region(&app), R::new(70, 90, 930, 520));
        down(&mut app, pt(266, 280));
        drag(&mut app, pt(306, 310));
        drag(&mut app, pt(266, 280));
        up(&mut app, pt(266, 280));
        assert_eq!(region(&app), R::new(70, 90, 930, 520));
        assert!(app.editor.as_ref().unwrap().draft.is_none());
        assert!(!app.editor.as_ref().unwrap().doc.can(false));
        for tool in [Select, Pin] {
            app.editor.as_mut().unwrap().tool = tool;
            for start in [pt(533, 250), pt(73, 195), pt(58, 321)] {
                down(&mut app, start);
                drag(&mut app, pt(1120, 622));
                assert!(app.editor.as_ref().unwrap().pending.is_none());
                up(&mut app, pt(1120, 622));
                assert_eq!(region(&app), R::new(70, 90, 930, 520));
            }
        }
        let label = app.layout.size_tag.mid();
        down(&mut app, label);
        drag(&mut app, label + pt(40, 30));
        up(&mut app, label + pt(40, 30));
        assert_eq!(region(&app), R::new(110, 120, 930, 520));
        let key = |a: &mut App, vk: u16, mods: &[u16]| {
            MODIFIERS.set(mods.to_vec());
            let hwnd = if a.editor.as_ref().unwrap().draft.is_some() {
                a.edit
            } else {
                a.hwnd
            };
            assert!(a
                .event(&MSG {
                    message: WM_KEYDOWN,
                    hwnd,
                    wParam: vk as usize,
                    ..Default::default()
                })
                .unwrap());
            MODIFIERS.set(vec![]);
        };
        let button = |a: &mut App, id: u32| {
            let loc = a
                .layout
                .buttons
                .iter()
                .find(|(_, b)| *b == id)
                .unwrap_or_else(|| panic!("missing button {id}"))
                .0
                .mid();
            assert_eq!(a.layout.hit(loc), id);
            click(a, loc)
        };
        // Holding just inside the border should preserve the grab offset.
        down(&mut app, pt(1036, 380));
        drag(&mut app, pt(1006, 380));
        up(&mut app, pt(1006, 380));
        assert_eq!(region(&app), R::new(110, 120, 900, 520));
        key(&mut app, b'Z' as u16, &[VK_CONTROL]);
        assert_eq!(region(&app), R::new(110, 120, 930, 520));
        key(&mut app, b'Y' as u16, &[VK_CONTROL]);
        assert_eq!(region(&app).w, 900);
        key(&mut app, VK_RIGHT, &[VK_SHIFT]);
        assert_eq!(region(&app).w, 901);
        key(&mut app, VK_LEFT, &[VK_CONTROL]);
        assert_eq!(region(&app).x, 100);
        button(&mut app, ui::UNDO);
        button(&mut app, ui::UNDO);
        button(&mut app, ui::UNDO);
        assert_eq!(region(&app), R::new(110, 120, 930, 520));
        key(&mut app, b'C' as u16, &[]);
        down(&mut app, pt(100, 98));
        drag(&mut app, pt(160, 170));
        key(&mut app, VK_ESCAPE, &[]);
        assert_eq!(region(&app), R::new(110, 120, 930, 520));
        assert!(app.drag.is_none());
        app.prefs.keys = custom_keys;
        key(&mut app, VK_V, &[]);
        assert!(!app
            .event(&MSG {
                message: WM_KEYDOWN,
                hwnd: app.hwnd,
                wParam: VK_P as usize,
                ..Default::default()
            })
            .unwrap());
        assert_eq!(app.editor.as_ref().unwrap().tool, Tool::Select);
        key(&mut app, VK_Q, &[]);
        assert_eq!(app.editor.as_ref().unwrap().tool, Tool::Pin);
        click(&mut app, pt(308, 433));
        assert_eq!(GetFocus(), app.edit);
        assert_ne!(
            SetWindowTextW(app.edit, wide("Изменить отступ").as_ptr()),
            0
        );
        for (k, mods) in [
            (VK_Q, vec![]),
            (VK_C, vec![VK_CONTROL]),
            (VK_V, vec![VK_CONTROL]),
            (VK_RETURN, vec![VK_SHIFT]),
        ] {
            SendMessageW(app.edit, EM_SETSEL, 0, -1);
            MODIFIERS.set(mods);
            assert!(!app
                .event(&MSG {
                    message: WM_KEYDOWN,
                    hwnd: app.edit,
                    wParam: k as usize,
                    ..Default::default()
                })
                .unwrap());
        }
        MODIFIERS.set(vec![]);
        app.prefs.keys = hotkeys::Bindings::default();
        let handle = app.layout.note.origin() + pt(21, 21);
        let pos = app.layout.cards[0].rect.origin();
        down(&mut app, handle);
        drag(&mut app, handle + pt(20, -28));
        up(&mut app, handle + pt(20, -28));
        assert_eq!(GetFocus(), app.edit);
        assert_eq!(app.layout.cards[0].rect.origin(), pos + pt(20, -28));
        assert_eq!(
            GetWindowTextLengthW(app.edit),
            "Изменить отступ".encode_utf16().count() as i32
        );
        down(&mut app, pt(308, 433));
        drag(&mut app, pt(330, 414));
        assert_eq!(
            app.editor.as_ref().unwrap().effective().marks[0].a,
            pt(220, 294)
        );
        key(&mut app, VK_ESCAPE, &[]);
        assert_eq!(
            app.editor.as_ref().unwrap().effective().marks[0].a,
            pt(198, 313)
        );
        app.event(&MSG {
            message: WM_KEYDOWN,
            hwnd: app.edit,
            wParam: VK_RETURN as usize,
            ..Default::default()
        })
        .unwrap();
        assert_eq!(app.editor.as_ref().unwrap().doc.f.marks[0].a, pt(198, 313));
        let field = app.layout.cards[0].rect.mid() + region(&app).origin();
        let last = app.layout.cards[0].rect;
        down(&mut app, field);
        drag(&mut app, field + pt(17, -34));
        up(&mut app, field + pt(17, -34));
        assert_eq!(
            app.layout.cards[0].rect.origin(),
            last.origin() + pt(17, -34)
        );
        assert_eq!(app.editor.as_ref().unwrap().doc.f.marks[0].a, pt(198, 313));
        key(&mut app, b'Z' as u16, &[VK_CONTROL]);
        assert_eq!(app.layout.cards[0].rect, last);
        key(&mut app, b'Y' as u16, &[VK_CONTROL]);
        let pinned = app.layout.cards[0].rect;
        click(&mut app, field + pt(17, -34));
        assert_eq!(GetFocus(), app.edit);
        SetWindowTextW(app.edit, wide("Отменить изменение").as_ptr());
        key(&mut app, VK_ESCAPE, &[]);
        assert_eq!(
            app.editor.as_ref().unwrap().doc.f.marks[0].text,
            "Изменить отступ"
        );
        down(&mut app, pt(308, 433));
        drag(&mut app, pt(324, 409));
        up(&mut app, pt(324, 409));
        assert_eq!(app.editor.as_ref().unwrap().doc.f.marks[0].a, pt(214, 289));
        assert_eq!(app.layout.cards[0].rect, pinned);
        key(&mut app, VK_DELETE, &[]);
        assert!(app.editor.as_ref().unwrap().doc.f.marks.is_empty());
        button(&mut app, ui::UNDO);
        click(&mut app, pt(751, 312));
        SetWindowTextW(app.edit, wide("Комментарий 2\r\nВторая строка").as_ptr());
        button(&mut app, ui::COMMIT);
        assert_eq!(app.editor.as_ref().unwrap().doc.f.pins().count(), 2);
        let comments = app.editor.as_ref().unwrap().doc.f.feedback();
        assert!(comments.contains("2. [x=641, y=192"));
        for (i, (tool, _, _)) in TOOLS.iter().enumerate().take(10).skip(2) {
            button(&mut app, ui::TOOLS_START + i as u32);
            let a = pt(382, 170 + 50 * i as i32);
            if *tool == Text {
                click(&mut app, a);
                SetWindowTextW(app.edit, wide("Надпись").as_ptr());
                key(&mut app, VK_RETURN, &[]);
            } else {
                down(&mut app, a);
                drag(&mut app, a + pt(40, 27));
                up(&mut app, a + pt(144, 32));
            }
            assert_eq!(
                app.editor
                    .as_ref()
                    .unwrap()
                    .doc
                    .f
                    .marks
                    .last()
                    .unwrap()
                    .kind,
                *tool
            );
        }
        button(&mut app, ui::TOOLS_START);
        down(&mut app, pt(402, 632));
        drag(&mut app, pt(424, 605));
        up(&mut app, pt(424, 605));
        let edit = app.editor.as_ref().unwrap();
        assert_eq!(edit.doc.f.marks.last().unwrap().a, pt(294, 473));
        app.command(ui::COLOR0 + 1).unwrap();
        app.command(ui::WEIGHT0 + 3).unwrap();
        let edit = app.editor.as_ref().unwrap();
        let last = edit.doc.f.marks.last().unwrap();
        assert_eq!((last.color, last.width), (COLORS[1], 9));
        key(&mut app, b'1' as u16, &[VK_CONTROL]);
        app.event(&MSG {
            hwnd: app.hwnd,
            message: WM_MOUSEWHEEL,
            wParam: 120 << 16,
            ..Default::default()
        })
        .unwrap();
        assert!(app.motion.is_some());
        app.zoom_tick(std::time::Instant::now() + std::time::Duration::from_millis(150))
            .unwrap();
        assert!((app.editor.as_ref().unwrap().zoom - 1.07).abs() < 1e-8);
        assert!(app.motion.is_none());
        app.scroll(120, pt(430, 320)).unwrap();
        let before = app.layout.picture;
        app.event(&mouse_msg(app.hwnd, WM_MBUTTONDOWN, pt(251, 222)))
            .unwrap();
        assert!(app.motion.is_none());
        app.event(&MSG {
            hwnd: app.hwnd,
            message: WM_TIMER,
            wParam: ZOOM_TIMER,
            ..Default::default()
        })
        .unwrap();
        assert_eq!(app.layout.picture, before);
        let pan = app.editor.as_ref().unwrap().pan;
        drag(&mut app, pt(301, 234));
        app.event(&mouse_msg(app.hwnd, WM_MBUTTONUP, pt(301, 234)))
            .unwrap();
        assert_eq!(app.editor.as_ref().unwrap().pan, pan + pt(50, 12));
        key(&mut app, b'0' as u16, &[VK_CONTROL]);
        assert_eq!(app.layout.picture, area);
        for tool in [Arrow, Line] {
            let e = app.editor.as_mut().unwrap();
            e.tool = tool;
            e.zoom = 2.;
            app.monitor = area;
            app.paint().unwrap();
            let start = pt(570, 335);
            let edge = pt(1199, 773);
            down(&mut app, start);
            drag(&mut app, edge);
            let original = app
                .editor
                .as_ref()
                .unwrap()
                .dragging
                .as_ref()
                .unwrap()
                .1
                .clone();
            assert!(app.edge.is_some());
            std::thread::sleep(std::time::Duration::from_millis(18));
            app.event(&MSG {
                hwnd: app.hwnd,
                message: WM_TIMER,
                wParam: EDGE_TIMER,
                ..Default::default()
            })
            .unwrap();
            let e = app.editor.as_ref().unwrap();
            let line = &e.dragging.as_ref().unwrap().1;
            assert_eq!(line.a, original.a);
            assert!(line.b.x > original.b.x && line.b.y > original.b.y);
            assert_eq!(line.b, app.layout.pixel(e, edge));
            drag(&mut app, pt(760, 420));
            assert!(app.edge.is_none());
            drag(&mut app, pt(0, 0));
            assert!(app.edge.is_some());
            if tool == Arrow {
                up(&mut app, pt(0, 0));
                assert_eq!(
                    app.editor
                        .as_ref()
                        .unwrap()
                        .doc
                        .f
                        .marks
                        .last()
                        .unwrap()
                        .kind,
                    tool
                );
                key(&mut app, b'Z' as u16, &[VK_CONTROL]);
            } else {
                key(&mut app, VK_ESCAPE, &[]);
            }
            assert!(app.edge.is_none());
            key(&mut app, b'0' as u16, &[VK_CONTROL]);
        }
        let project = output("native.pinshot");
        files::save(&project, &app.editor.as_ref().unwrap().doc.f, true, true).unwrap();
        let expected = app.editor.as_ref().unwrap().doc.f.export(true).unwrap();
        button(&mut app, ui::COPY);
        assert!(app.editor.is_none());
        assert_ne!(OpenClipboard(app.hwnd), 0);
        let bmp = GetClipboardData(8);
        assert!(!bmp.is_null());
        let ptr = GlobalLock(bmp).cast::<u8>();
        assert!(!ptr.is_null());
        let raw = std::slice::from_raw_parts(ptr, GlobalSize(bmp));
        let expected_dib = files::dib(&expected);
        assert!(raw.starts_with(&expected_dib));
        GlobalUnlock(bmp);
        CloseClipboard();
        let pasted = files::paste(app.hwnd).unwrap();
        assert!(rgb(&expected) == rgb(&pasted.f.image));
        app.command(ui::PASTE).unwrap();
        assert_eq!(region(&app).w, expected.w);
        app.command(ui::CANCEL).unwrap();
        app.show(files::load(&project).unwrap(), area, true)
            .unwrap();
        key(&mut app, b'C' as u16, &[VK_CONTROL, VK_SHIFT]);
        assert!(app.editor.is_none());
        use windows_sys::Win32::System::{DataExchange::*, Memory::*};
        assert_ne!(OpenClipboard(app.hwnd), 0);
        let mem = GetClipboardData(13);
        assert!(!mem.is_null());
        let ptr = GlobalLock(mem).cast::<u16>();
        assert!(!ptr.is_null());
        let text = std::slice::from_raw_parts(ptr, GlobalSize(mem) / 2);
        assert_eq!(
            String::from_utf16_lossy(&text[..text.iter().position(|&v| v == 0).unwrap()]),
            comments
        );
        GlobalUnlock(mem);
        CloseClipboard();
        app.show(files::load(&project).unwrap(), area, true)
            .unwrap();
        app.command(ui::PAIR).unwrap();
        let index = fs::read_dir(&app.folder)
            .unwrap()
            .flatten()
            .map(|f| f.path())
            .filter(|p| p.extension().is_some_and(|s| s == "md"))
            .max()
            .unwrap();
        assert_eq!(fs::read_to_string(&index).unwrap(), comments);
        let pair = files::load(&index.with_extension("png")).unwrap();
        assert_eq!(pair.f.image.w, 930);
        app.show(Doc::new(Image::decode(SAMPLE).unwrap()), area, false)
            .unwrap();
        MODIFIERS.set(vec![VK_CONTROL]);
        down(&mut app, pt(445, 552));
        MODIFIERS.set(vec![]);
        up(&mut app, pt(111, 143));
        assert!(app.editor.is_none());
        let quick = files::paste(app.hwnd).unwrap();
        assert_eq!((quick.f.image.w, quick.f.image.h), (334, 409));
        app.show(Doc::new(Image::decode(SAMPLE).unwrap()), area, false)
            .unwrap();
        key(&mut app, b'A' as u16, &[VK_CONTROL]);
        assert_eq!(region(&app), area);
        key(&mut app, b'S' as u16, &[VK_CONTROL]);
        assert!(app.editor.is_none());
        use windows_sys::Win32::System::Threading::{
            GetCurrentProcess, GetGuiResources, GR_GDIOBJECTS,
        };
        let resources = || GetGuiResources(GetCurrentProcess(), GR_GDIOBJECTS);
        let base = resources();
        for _ in 0..32 {
            app.show(
                Doc::new(Image::new(640, 480, 0x865432).unwrap()),
                R::new(0, 0, 640, 480),
                false,
            )
            .unwrap();
            down(&mut app, pt(51, 32));
            up(&mut app, pt(470, 399));
            key(&mut app, VK_ESCAPE, &[]);
            assert!(app.editor.is_none());
            assert!(BACK.with_borrow(|b| b.is_none()));
        }
        println!("GDI handles after 32 cycles: {} -> {}", base, resources());
        assert!(resources() <= base + 1);
        println!("Private station: 128 live frames, selection, move, pin, native edit, clipboard round trip passed.");
    }
}
fn mouse_msg(hwnd: HWND, message: u32, p: P) -> MSG {
    MSG {
        hwnd,
        message,
        lParam: ((p.y as u16 as isize) << 16) | p.x as u16 as isize,
        ..Default::default()
    }
}
#[test]
fn delta_frames_match_complete_redraws() {
    let _engine = Engine::start().unwrap();
    let bounds = R::new(0, 0, 1200, 774);
    let mut e = Editor::new(Doc::new(Image::decode(SAMPLE).unwrap()), false);
    let mut out = Image::screen(1200, 774).unwrap();
    let shown = Image::screen(1200, 774).unwrap();
    let mut reference = Image::new(1200, 774, 0).unwrap();
    for phase in 0..3 {
        if phase == 1 {
            e.resize(R::new(111, 111, 780, 490)).unwrap();
            e.doc.put(0, pin(48, 51, "Замечание"));
        }
        if phase == 2 {
            e.zoom = 1.25;
            e.pan = pt(-51, 20);
        }
        let mut cache = preview::Preview::default();
        for (n, r) in [
            R::default(),
            R::default(),
            R::new(299, 294, 1, 2),
            R::new(300, 200, 750, 399),
            R::new(300, 200, 751, 398),
            R::new(111, 111, 780, 490),
            R::new(114, 109, 780, 490),
            R::new(0, 0, 110, 109),
            R::new(0, 0, 1200, 774),
            R::new(363, 441, 302, 57),
            R::new(900, 501, 240, 271),
            R::default(),
        ]
        .into_iter()
        .enumerate()
        {
            e.pending = Some(r);
            let cursor = pt(1155 - 101 * n as i32, 13 + (n as i32 * 67) % 770);
            let (_, dirty) = cache.render(&mut out, &e, cursor, bounds).unwrap();
            for part in dirty {
                out.present(shown.test_dc(), part);
            }
            preview::Preview::default()
                .render(&mut reference, &e, cursor, bounds)
                .unwrap();
            let mismatch = shown
                .data
                .iter()
                .zip(reference.data.iter())
                .position(|(a, b)| a & 0xffffff != b & 0xffffff);
            assert_eq!(
                mismatch, None,
                "phase {phase}, step {n}, residue at {mismatch:?}"
            );
        }
    }
}

#[test]
fn crop_undo_restores_pins_and_source_pixels() {
    let _engine = Engine::start().unwrap();
    let mut e = Editor::new(sample(), true);
    let original = e.doc.f.feedback();
    e.resize(R::new(260, 300, 340, 245)).unwrap();
    let cropped = e.doc.f.feedback();
    assert_eq!(e.doc.f.pins().count(), 1);
    e.doc.put(1, pin(34, 68, "После обрезки"));
    e.resize(R::new(0, 0, 35, 35)).unwrap();
    assert_eq!(e.doc.f.pins().count(), 0);
    e.undo(false).unwrap();
    assert_eq!(e.doc.f.pins().count(), 2);
    e.undo(false).unwrap();
    assert_eq!(e.doc.f.feedback(), cropped);
    e.undo(false).unwrap();
    assert_eq!(e.doc.f.feedback(), original);
    assert!(rgb(&e.doc.f.image) == rgb(&e.source));
    e.undo(true).unwrap();
    assert_eq!(e.doc.f.feedback(), cropped);
    e.undo(true).unwrap();
    assert_eq!(e.doc.f.pins().count(), 2);
    e.undo(true).unwrap();
    assert_eq!(e.region, R::new(0, 0, 35, 35));
    assert!(!e.doc.can(true));
}

#[test]
fn all_resize_grips_preserve_pointer_offset() {
    let mut e = Editor::new(Doc::new(Image::new(800, 550, 0).unwrap()), false);
    let old = R::new(100, 100, 465, 260);
    e.resize(old).unwrap();
    for zoom in [0.5, 1., 1.75] {
        e.zoom = zoom;
        let l = Layout::new(&e, 800, 550);
        let r = l.frame(&e);
        for edge in [1u8, 2, 4, 8, 5, 6, 9, 10] {
            let p = pt(
                if edge & 1 != 0 {
                    r.x + 3
                } else if edge & 2 != 0 {
                    r.right() - 2
                } else {
                    r.mid().x
                },
                if edge & 4 != 0 {
                    r.y - 2
                } else if edge & 8 != 0 {
                    r.bottom() + 4
                } else {
                    r.mid().y
                },
            );
            assert_eq!(l.grip(&e, p), edge);
            let origin = l.to_src(&e, p);
            let bounds = R::new(0, 0, 800, 550);
            assert_eq!(input::resized(origin, origin, old, edge, bounds), old);
            let new = input::resized(origin, origin + pt(17, 11), old, edge, bounds);
            assert_eq!(new.x, old.x + if edge & 1 > 0 { 17 } else { 0 });
            assert_eq!(new.right(), old.right() + if edge & 2 > 0 { 17 } else { 0 });
            assert_eq!(new.y, old.y + if edge & 4 > 0 { 11 } else { 0 });
            assert_eq!(
                new.bottom(),
                old.bottom() + if edge & 8 > 0 { 11 } else { 0 }
            );
        }
    }
}
#[test]
fn smallest_regions_and_invalid_projects() {
    let _engine = Engine::start().unwrap();
    for (w, h) in [(1, 1), (1, 55), (322, 2), (5, 7), (16, 20)] {
        let mut doc = Doc::new(Image::new(w, h, 0xcdefff).unwrap());
        doc.put(0, pin(w - 1, h - 1, "Последний пиксель"));
        assert_eq!(doc.f.export(false).unwrap().w, w);
        assert!(doc.f.export(true).unwrap().h > h);
    }
    assert!(files::from_dib(&[255; 39]).is_err());
    let path = output("out-of-range.pinshot");
    let mut doc = sample();
    doc.f.marks[0].a = pt(1500, 34);
    files::save(&path, &doc.f, false, true).unwrap();
    assert!(files::load(&path).is_err());
    doc.f.marks[0].a = pt(20, 20);
    doc.f.marks[0].label = Some(pt(i32::MAX, 0));
    files::save(&path, &doc.f, false, true).unwrap();
    assert!(files::load(&path).is_err());
}
#[test]
fn print_and_upload_stay_inside_selection() {
    let _engine = Engine::start().unwrap();
    let mut editor = Editor::new(sample(), true);
    editor.resize(R::new(250, 300, 440, 204)).unwrap();
    let img = editor.doc.f.export(true).unwrap();
    let mut paper = Image::screen(640, 840).unwrap();
    let page = files::print_bounds(&img, 640, 840);
    assert_eq!(page.w, 640);
    assert!((page.mid().y - 420).abs() <= 1);
    assert!(page.y > 0 && page.bottom() < 840);
    paper.data.fill(0xffffff);
    img.blit(paper.test_dc(), page);
    unsafe {
        GdiFlush();
    }
    assert_eq!(paper.data[0], 0xffffff);
    assert_ne!(paper.data[(420 * 640 + 314) as usize] & 0xffffff, 0xffffff);
    let png = img.encode("png").unwrap();
    let (header, body) = files::upload_request(&png);
    assert!(String::from_utf16_lossy(&header).contains("multipart/form-data; boundary="));
    let begin = body
        .windows(8)
        .position(|b| b == b"\x89PNG\r\n\x1a\n")
        .unwrap();
    let fields = String::from_utf8_lossy(&body[..begin]);
    assert!(
        fields.contains("fileupload")
            && fields.contains("fileToUpload")
            && fields.contains("\r\n1h\r\n")
    );
    assert_eq!(&body[begin..begin + png.len()], png.as_slice());
    let decoded = Image::decode(&body[begin..begin + png.len()]).unwrap();
    assert_eq!((decoded.w, decoded.h), (img.w, img.h));
    assert!(rgb(&decoded) == rgb(&img));
}

#[test]
fn toolbar_targets_and_small_screens() {
    let _engine = Engine::start().unwrap();
    for (w, h) in [(800, 500), (1366, 768), (1920, 1080)] {
        let screen = R::new(0, 0, w, h);
        let mut out = Image::new(w, h, 0).unwrap();
        for rect in [screen, R::new(0, 0, 15, 20), R::new(w - 45, h - 50, 45, 50)] {
            let mut e = Editor::new(Doc::new(Image::new(w, h, 0x112233).unwrap()), false);
            e.resize(rect).unwrap();
            let l = ui::render(&mut out, &e, 0, pt(10, 20), false, screen, false).unwrap();
            for &(a, id) in &l.buttons {
                assert_eq!(a, a.intersect(screen));
                if id != ui::TOOLBAR {
                    assert_eq!(l.hit(a.mid()), id, "hit target {id} in {w}x{h} at {rect:?}");
                }
            }
        }
    }
}
#[test]
#[ignore = "timing run with --release"]
fn zoom_frames() {
    let _engine = Engine::start().unwrap();
    for (w, h) in [(1920, 1080), (2560, 1440), (3840, 2160)] {
        let area = R::new(0, 0, w, h);
        let p = pt(w * 2 / 3, h / 2);
        let mut e = Editor::new(Doc::new(Image::new(w, h, 0x486fa2).unwrap()), false);
        let mut out = Image::screen(w, h).unwrap();
        let mut preview = preview::Preview::default();
        for selected in [false, true] {
            if selected {
                e.resize(R::new(250, 120, w / 2, h * 2 / 3)).unwrap();
                e.doc.put(0, pin(200, 70, "Точка"));
            }
            let mut t = vec![];
            e.fit();
            for i in 1..=18 {
                let l = Layout::new(&e, w, h);
                e.zoom_at(1. + 0.006 * i as f64, p, &l);
                let start = std::time::Instant::now();
                if selected {
                    ui::render(&mut out, &e, 0, p, false, area, false).unwrap();
                } else {
                    preview.render(&mut out, &e, p, area).unwrap();
                }
                t.push(start.elapsed().as_micros());
            }
            t.sort();
            println!(
                "zoom {w}x{h} selected={selected} median={}us p95={}us",
                t[9], t[16]
            );
        }
    }
}
#[test]
fn zoom_is_anchored_smooth_and_reversible() {
    use std::time::{Duration, Instant};
    let mut e = Editor::new(Doc::new(Image::new(2560, 1440, 0xffcafe).unwrap()), false);
    let at = pt(2161, 287);
    let now = Instant::now();
    let mut layout = Layout::new(&e, 2560, 1440);
    let mut m = zoom::Motion::new(&e, &layout, at, now);
    m.wheel(&layout, at, 120);
    let mut prev = 1.;
    for ms in (15..=120).step_by(15) {
        let done = m.advance(&mut e, &layout, now + Duration::from_millis(ms));
        assert_eq!(done, ms == 120);
        assert!(e.zoom > prev && e.zoom - prev < 0.018);
        prev = e.zoom;
        layout = Layout::new(&e, 2560, 1440);
        assert!(layout.to_src(&e, at).dist(at) <= 1.);
    }
    assert_eq!(e.zoom, 1.07);
    let mut m = zoom::Motion::new(&e, &layout, at, now);
    m.wheel(&layout, at, -120);
    assert!(m.advance(&mut e, &layout, now + Duration::from_millis(220)));
    let restored = Layout::new(&e, 2560, 1440);
    assert_eq!(restored.picture, restored.area);
}

#[test]
fn zoom_handles_partial_steps_and_bursts() {
    use std::time::{Duration, Instant};
    let mut e = Editor::new(Doc::new(Image::new(1441, 897, 0).unwrap()), true);
    let now = Instant::now();
    let at = pt(307, 430);
    let mut l = Layout::new(&e, 1000, 750);
    let start = l.z(&e);
    let anchor = l.to_src(&e, at);
    let mut motion = zoom::Motion::new(&e, &l, at, now);
    for i in 1..=8 {
        motion.wheel(&l, at, 15);
        assert!(!motion.advance(&mut e, &l, now + Duration::from_millis(i * 10)));
        l = Layout::new(&e, 1000, 750);
        assert!(l.to_src(&e, at).dist(anchor) < 2.);
    }
    assert!(motion.advance(&mut e, &l, now + Duration::from_millis(220)));
    assert!((e.zoom / start - 1.07).abs() < 0.000001);
    let mut motion = zoom::Motion::new(&e, &l, at, now);
    motion.wheel(&l, at, 240);
    motion.advance(&mut e, &l, now + Duration::from_millis(45));
    let peaked = e.zoom;
    motion.wheel(&l, at, -240);
    motion.advance(&mut e, &l, now + Duration::from_millis(65));
    assert!(e.zoom < peaked);
}

#[test]
fn resample_preserves_pixels_and_weighted_colors() {
    let mut src = Image::new(2, 2, 0).unwrap();
    src.data
        .copy_from_slice(&[0xffff0000, 0x00ff00, 0x0000ff, 0xffffff]);
    let mut out = Image::new(3, 3, 0).unwrap();
    let bounds = R::new(0, 0, 3, 3);
    scale::draw(&mut out, &src, bounds, bounds);
    assert_eq!(
        &out.data[..],
        &[
            0xff0000, 0x808000, 0x00ff00, 0x800080, 0x808080, 0x80ff80, 0x0000ff, 0x8080ff,
            0xffffff
        ]
    );
    scale::draw(&mut out, &src, R::new(-1, -1, 3, 3), bounds);
    assert_eq!(out.data[0], 0x808080);
    assert_eq!(out.data[8], 0x121318);
    let one = Image::new(1, 1, 0xaaff55).unwrap();
    scale::draw(&mut out, &one, bounds, bounds);
    assert!(out.data.iter().all(|&pix| pix == 0xaaff55));
}
#[test]
#[ignore = "release frame timings with comments and moving viewport"]
fn annotated_frames() {
    let _engine = Engine::start().unwrap();
    for (w, h) in [(1920, 1080), (3840, 2160)] {
        let area = R::new(0, 0, w, h);
        let mut e = Editor::new(Doc::new(Image::new(w, h, 0x486fa2).unwrap()), false);
        e.resize(area).unwrap();
        for i in 0..8 {
            let mut m = pin(
                w / 3 + (i % 4) * w / 10,
                h / 3 + (i / 4) * h / 4,
                "Подвинь заголовок на 24 пикселя",
            );
            m.label = Some(m.a + pt(45, 40));
            e.doc.put(i as usize, m);
        }
        let mut out = Image::screen(w, h).unwrap();
        let p = area.mid();
        for mode in ["callout", "edge", "zoom"] {
            let mut times = vec![];
            e.zoom = 1.55;
            e.pan = P::default();
            for i in 0..55 {
                match mode {
                    "callout" => e.dragging = Some((0, e.doc.f.marks[0].moved(pt(i, i)))),
                    "edge" => {
                        let mut m = Mark::new(Arrow, p, GOLD, 4);
                        m.extend(pt(w * 3 / 4 + i * 3, h / 3), false);
                        e.dragging = Some((8, m));
                        e.pan = pt(-i * 5, -i);
                    }
                    _ => {
                        e.dragging = None;
                        e.zoom = 1.05 + 0.005 * i as f64;
                    }
                }
                let start = std::time::Instant::now();
                ui::render(&mut out, &e, 0, p, mode != "zoom", area, false).unwrap();
                if i >= 5 {
                    times.push(start.elapsed().as_micros());
                }
            }
            times.sort();
            println!(
                "{mode} {w}x{h} 8 pins median={}us p95={}us",
                times[25], times[47]
            );
        }
    }
}
#[test]
fn scrolling_pixels_match_full_render() {
    let mut src = Image::new(283, 185, 0).unwrap();
    for (i, c) in src.data.iter_mut().enumerate() {
        *c = (i as u32).wrapping_mul(0x983abc1) & 0xffffff;
    }
    let mut out = Image::new(193, 141, 0).unwrap();
    let mut reference = Image::new(out.w, out.h, 0).unwrap();
    let mut cache = None;
    for (w, h) in [(524, 342), (582, 380), (235, 154)] {
        for step in 0..110 {
            let x = (step * 11) % 378 - 230;
            let y = (step * 7) % 195 - 133;
            let pic = R::new(x, y, w, h);
            let frame = R::new(x + 60, y + 26, w - 119, h - 64);
            out.data.fill(0x45ccaa);
            scale::Viewport::render(&mut cache, &mut out, &src, pic, frame);
            scale::draw(&mut reference, &src, pic, frame);
            assert!(
                out.data[..] == reference.data[..],
                "first difference at {:?} for {pic:?}",
                out.data
                    .iter()
                    .zip(reference.data.iter())
                    .position(|(a, b)| a != b)
            );
        }
    }
}

#[test]
fn callout_coordinates_and_zoom() {
    let _engine = Engine::start().unwrap();
    let mut e = Editor::new(sample(), true);
    e.doc.f.marks[0].label = Some(pt(570, 135));
    let mut out = Image::new(1200, 774, 0).unwrap();
    let area = e.region;
    for z in [0.6, 1., 1.82] {
        e.zoom = z;
        e.pan = pt(10, 50);
        let l = ui::render(&mut out, &e, 0, P::default(), false, area, false).unwrap();
        let c = l.cards[0];
        assert_eq!(c.rect.origin(), pt(570, 135));
        let (card, field) = l.pin_at(&e, l.project(&e, c.rect.mid())).unwrap();
        assert!(field && card.i == 0);
        let (card, field) = l.pin_at(&e, l.project(&e, e.doc.f.marks[0].a)).unwrap();
        assert!(!field && card.i == 0);
    }
    e.resize(R::new(70, 20, 960, 470)).unwrap();
    assert_eq!(e.doc.f.marks[0].label, Some(pt(500, 115)));
    e.undo(false).unwrap();
    assert_eq!(e.doc.f.marks[0].label, Some(pt(570, 135)));
    let next = callout::initial(
        &e.doc.f,
        e.doc.f.marks[0].a,
        &e.doc.f.cards(&out.draw().unwrap()),
    );
    assert!(!R::new(next.x, next.y, 292, 90)
        .intersect(R::new(570, 135, 284, 64))
        .any());
}

#[test]
fn dragging_matches_full_paint() {
    let _engine = Engine::start().unwrap();
    let screen = R::new(0, 0, 1200, 774);
    let mut a = Image::screen(screen.w, screen.h).unwrap();
    let mut b = Image::new(screen.w, screen.h, 0).unwrap();
    let mut e = Editor::new(sample(), true);
    e.imported = false;
    for (i, m) in e.doc.f.marks.iter_mut().enumerate() {
        m.label = Some([pt(410, 130), pt(482, 349), pt(767, 460)][i]);
    }
    let mut fixed = Mark::new(Line, pt(370, 50), 0xff0088, 3);
    fixed.b = pt(805, 711);
    e.doc.put(3, fixed);
    let mut reference = Editor::new(Doc::new(Image::decode(SAMPLE).unwrap()), true);
    reference.imported = false;
    for zoom in [1., 1.42, 2.3] {
        e.zoom = zoom;
        for kind in [Pin, Arrow, Line, Marker, Pen, Box, Oval, Cover] {
            let index = if kind == Pin { 1 } else { 4 };
            e.selected = Some(index);
            let mut original = if kind == Pin {
                e.doc.f.marks[1].clone()
            } else {
                Mark::new(kind, pt(495, 345), GOLD, 6)
            };
            for i in 0..7 {
                let target = pt(565 + i * 20, 480 - i * 24);
                if kind == Pin {
                    if i < 3 {
                        original.label = Some(target)
                    } else {
                        original.a = target;
                    }
                } else {
                    original.extend(target, false);
                }
                e.dragging = Some((index, original.clone()));
                if i == 4 {
                    e.pan = pt(-19, 22);
                }
                let layout = ui::render(&mut a, &e, 0, target, true, screen, false).unwrap();
                if i > 0 && i != 4 {
                    assert!(layout.damage.is_some());
                }

                reference.doc.f = e.effective();
                reference.zoom = zoom;
                reference.pan = e.pan;
                reference.selected = e.selected;
                ui::render(&mut b, &reference, 0, target, true, screen, false).unwrap();
                let first = a
                    .data
                    .iter()
                    .zip(b.data.iter())
                    .position(|(x, y)| (x ^ y) & 0xffffff != 0);
                assert!(
                    first.is_none(),
                    "{kind:?} zoom {zoom} frame {i} damage {:?} pixel {:?}",
                    layout.damage,
                    first.map(|p| (p % 1200, p / 1200))
                );
            }
            e.pan = P::default();
            e.dragging = None;
            ui::render(&mut a, &e, 0, pt(0, 0), false, screen, false).unwrap();
        }
    }
}

#[test]
#[ignore = "rendering cost by stage"]
fn stage_costs() {
    let _engine = Engine::start().unwrap();
    let (w, h) = (3840, 2160);
    let mut out = Image::screen(w, h).unwrap();
    let area = R::new(0, 0, w, h);
    let src = Image::new(w, h, 0x123456).unwrap();
    let mut viewport = None;
    let mut times = [vec![], vec![], vec![], vec![]];
    for i in 0..32 {
        let pic = R::new(-500 - 4 * i, -450 - i, 6200, 3450);
        let start = std::time::Instant::now();
        scale::Viewport::render(&mut viewport, &mut out, &src, pic, pic);
        let draw = std::time::Instant::now();
        {
            let d = out.draw().unwrap();
            d.line(pt(350, 1100), pt(787, 1320), 3, GOLD);
        }
        let blit = std::time::Instant::now();
        out.data.copy_from_slice(&src.data);
        let copied = std::time::Instant::now();
        preview::restore(&mut out, &src, area, area.inset(130));
        if i > 3 {
            times[0].push((draw - start).as_micros());
            times[1].push((blit - draw).as_micros());
            times[2].push((copied - blit).as_micros());
            times[3].push(copied.elapsed().as_micros());
        }
    }
    for (label, t) in ["viewport", "line", "copy", "restore"]
        .into_iter()
        .zip(&mut times)
    {
        t.sort();
        println!("{label} median={}us", t[t.len() / 2]);
    }
}

#[test]
#[ignore = "copy preparation on a synthetic 4K capture"]
fn copy_costs() {
    let _engine = Engine::start().unwrap();
    let mut doc = Doc::new(Image::new(3840, 2160, 0x857261).unwrap());
    for marked in [false, true] {
        if marked {
            doc.put(0, pin(1200, 760, "Сместить вправо"));
        }
        let mut times = [vec![], vec![], vec![]];
        for _ in 0..9 {
            let start = std::time::Instant::now();
            let img = doc.f.export(true).unwrap();
            let export = std::time::Instant::now();
            let bmp = files::dib(&img);
            let dib = std::time::Instant::now();
            let png = img.encode("png").unwrap();
            times[0].push((export - start).as_micros());
            times[1].push((dib - export).as_micros());
            times[2].push(dib.elapsed().as_micros());
            std::hint::black_box((bmp, png));
        }
        for (label, t) in ["export", "DIB", "PNG"].into_iter().zip(&mut times) {
            t.sort();
            println!("marked={marked} {label} median={}us", t[t.len() / 2]);
        }
    }
}

#[test]
#[ignore = "PNG speed and size vs built-in PNG encoder"]
fn png_comparison() {
    let _engine = Engine::start().unwrap();
    let mut img = Image::new(3840, 2160, 0).unwrap();
    scale::draw(
        &mut img,
        &Image::decode(SAMPLE).unwrap(),
        R::new(0, 0, 3840, 2160),
        R::new(0, 0, 3840, 2160),
    );
    for native in [true, false] {
        let mut times = vec![];
        let mut bytes = vec![];
        for _ in 0..7 {
            let start = std::time::Instant::now();
            bytes = if native {
                img.encode_native("png")
            } else {
                img.encode("png")
            }
            .unwrap();
            times.push(start.elapsed().as_micros());
        }
        times.sort();
        println!(
            "4k PNG native={native} median={}us size={}",
            times[3],
            bytes.len()
        );
        assert!(rgb(&img) == rgb(&Image::decode(&bytes).unwrap()));
    }
}

#[test]
fn unmarked_export_reuses_exact_selection() {
    use std::rc::Rc;
    let _engine = Engine::start().unwrap();
    let mut editor = Editor::new(Doc::new(Image::decode(SAMPLE).unwrap()), false);
    let full = editor.doc.f.bounds();
    editor.resize(full).unwrap();
    assert!(Rc::ptr_eq(
        &editor.source,
        &editor.doc.f.export(true).unwrap()
    ));
    let crop = R::new(39, 72, 403, 261);
    editor.resize(crop).unwrap();
    let part = editor.doc.f.export(false).unwrap();
    assert!(!Rc::ptr_eq(&part, &editor.source));
    assert!(Rc::ptr_eq(&part, &editor.doc.f.image));
    let decoded = Image::decode(&part.encode("png").unwrap()).unwrap();
    assert!(rgb(&decoded) == rgb(&editor.source.crop(crop).unwrap()));
    editor.undo(false).unwrap();
    assert!(Rc::ptr_eq(&editor.source, &editor.doc.f.image));
    editor.doc.put(0, pin(208, 204, "Проверка"));
    let marked = editor.doc.f.export(true).unwrap();
    assert!(!Rc::ptr_eq(&marked, &editor.source));
    assert!(rgb(&editor.source) == rgb(&Image::decode(SAMPLE).unwrap()));
}
