use super::*;
use std::fs;
use ui::*;

impl App {
    pub fn command(&mut self, id: u32) -> Res {
        if id == 0 {
            return Ok(());
        }
        if id == QUIT {
            unsafe { PostQuitMessage(0) }
            return Ok(());
        }
        if id == SETTINGS {
            return self.settings();
        }
        if id == HELP {
            let msg=format!("Снимок — {} или левый клик в трее.\nCtrl + выделение — сразу скопировать, Alt — сохранить.\nCtrl + A — все экраны. Стрелки — сдвиг, Shift — размер.\n\nP — выноска, V — перемещение, A — стрелка, L — линия\nC — новое выделение. За плашку с размерами можно двигать рамку.\nB — карандаш, H — маркер, R — рамка, O — эллипс\nT — надпись, X — скрыть область. Колесо — масштаб.\nСредняя кнопка — сдвиг. Ctrl + 0 — исходный вид.\n\nТочка и поле двигаются отдельно. Клик по полю — правка.\nEnter — готово, Shift + Enter — новая строка.\nCtrl + C — снимок, Ctrl + Shift + C — текст с координатами.\nCtrl + S — PNG, Ctrl + Shift + S — сохранить как…\nCtrl + Z / Y — отменить / повторить, Del — удалить.\nEsc — отменить. Правый клик на отметке — меню.",self.hot);
            unsafe {
                MessageBoxW(
                    self.hwnd,
                    wide(&msg).as_ptr(),
                    wide("Pinshot  ·  Клавиши").as_ptr(),
                    MB_OK | MB_TOPMOST,
                );
            }
            return Ok(());
        }
        if id == FOLDER {
            fs::create_dir_all(&self.folder).map_err(|e| e.to_string())?;
            return files::open_external(&self.folder.to_string_lossy());
        }
        if id == NEW || id == DELAY {
            if self.editor.is_none() {
                unsafe {
                    SetTimer(
                        self.hwnd,
                        if id == NEW { SNAP } else { COUNTDOWN },
                        if id == NEW { 115 } else { 3000 },
                        None,
                    );
                }
            }
            return Ok(());
        }
        if id == OPEN || id == PASTE {
            if self.editor.is_some()
                && !confirm(
                    self.hwnd,
                    "Закрыть текущую разметку и открыть другое изображение?",
                )
            {
                return Ok(());
            }
            self.ensure_engine()?;
            let doc = if id == OPEN {
                let Some(path) = files::pick(self.hwnd, &self.folder, false, false)? else {
                    return Ok(());
                };
                files::load(&path)?
            } else {
                files::paste(self.hwnd)?
            };
            self.hide();
            return self.import(doc);
        }
        if id == CANCEL {
            self.stop_edge();
            if let Some(e) = &mut self.editor {
                if self.drag.take().is_some() {
                    e.pending = None;
                    e.dragging = None;
                    unsafe {
                        ReleaseCapture();
                    }
                } else if e.draft.is_some() {
                    self.finish(false)
                } else {
                    self.hide();
                }
            }
            return self.paint();
        }
        let Some(e) = &self.editor else { return Ok(()) };
        if !e.region.any() && !matches!(id, FIT | SCALE) {
            return Ok(());
        }
        if id == MORE {
            let legend = if e.legend {
                "✓  Текст в выносках"
            } else {
                "     Текст в выносках"
            };
            let chosen = self.menu(&[
                (LEGEND, legend),
                (WITH_NOTES, "Копировать со списком справа"),
                (ONLY_PINS, "Копировать только с метками"),
                (PAIR, "Сохранить PNG и Markdown"),
                (PROJECT, "Сохранить проект с исходником…"),
                (0, ""),
                (SAVE, "Быстро сохранить PNG\tCtrl+S"),
                (PRINT, "Печать…\tCtrl+P"),
                (UPLOAD, "Ссылка на час…\tCtrl+D"),
                (PHOTOPEA, "Открыть Photopea…\tCtrl+E"),
                (SEARCH, "Поиск похожих в Google…"),
                (0, ""),
                (FIT, "Сбросить масштаб\tCtrl+0"),
                (HELP, "Клавиши\tF1"),
            ]);
            return self.command(chosen);
        }
        if id == PALETTE {
            let pick = self.menu(&[
                (50, "Янтарный"),
                (51, "Красный"),
                (52, "Зелёный"),
                (53, "Синий"),
                (54, "Сиреневый"),
                (55, "Белый"),
                (56, "Чёрный"),
                (CUSTOM_COLOR, "Другой цвет…"),
            ]);
            return self.command(pick);
        }
        if id == WIDTH {
            return self.command(self.menu(&[
                (60, "2 px"),
                (61, "4 px"),
                (62, "6 px"),
                (63, "9 px"),
                (64, "12 px"),
                (65, "16 px"),
            ]));
        }
        if id == CUSTOM_COLOR
            || (COLOR0..COLOR0 + 7).contains(&id)
            || (WEIGHT0..WEIGHT0 + 6).contains(&id)
        {
            let e = self.editor.as_mut().unwrap();
            if id == CUSTOM_COLOR {
                use windows_sys::Win32::UI::Controls::Dialogs::*;
                let mut colors = [0xffffff; 16];
                let mut picker = CHOOSECOLORW {
                    lStructSize: size_of::<CHOOSECOLORW>() as u32,
                    hwndOwner: self.hwnd,
                    rgbResult: e.color.swap_bytes() >> 8,
                    lpCustColors: colors.as_mut_ptr(),
                    Flags: CC_FULLOPEN | CC_RGBINIT,
                    ..Default::default()
                };
                if unsafe { ChooseColorW(&mut picker) } != 0 {
                    e.set_style(Some(picker.rgbResult.swap_bytes() >> 8), None)
                }
            } else if id < WEIGHT0 {
                e.set_style(Some(COLORS[(id - COLOR0) as usize]), None)
            } else {
                e.set_style(None, Some(THICK[(id - WEIGHT0) as usize]))
            }
            return self.paint();
        }
        self.finish(id != REMOVE);
        let e = self.editor.as_mut().unwrap();
        let f = &e.doc.f;
        match id {
            COMMIT => (),
            LEGEND => e.legend = !e.legend,
            FIT => e.fit(),
            SCALE => e.zoom_at(1., self.cursor, &self.layout),
            REMOVE => {
                if let Some(i) = e.selected {
                    e.doc.delete(i);
                    e.select(None)
                }
            }
            TEXT_EDIT => {
                if let Some((i, m)) = e
                    .selected
                    .and_then(|i| f.marks.get(i).map(|m| (i, m.clone())))
                {
                    if matches!(m.kind, Tool::Pin | Tool::Text) {
                        return self.begin(i, m);
                    }
                }
            }
            UNDO | REDO => {
                e.undo(id == REDO)?;
            }
            COPY | WITH_NOTES | ONLY_PINS => {
                let image = if id == WITH_NOTES {
                    std::rc::Rc::new(f.export_list(true)?)
                } else {
                    f.export(id == COPY && e.legend)?
                };
                files::copy(self.hwnd, &image)?;
                self.hide();
            }
            NOTES => {
                if f.pins().next().is_none() {
                    return Err("Добавьте комментарий к точке.".into());
                }
                files::text(self.hwnd, &f.feedback())?;
                self.hide();
            }
            SAVE_AS | PROJECT | SAVE | PAIR => {
                let project = id == PROJECT;
                if project
                    && f.marks.iter().any(|m| m.kind == Tool::Cover)
                    && !confirm(
                        self.hwnd,
                        "В проекте остаётся исходное изображение. Маски можно снять. Сохранить?",
                    )
                {
                    return self.paint();
                }
                if id == PAIR && f.pins().next().is_none() {
                    return Err("Сначала добавьте комментарий.".into());
                }
                fs::create_dir_all(&self.folder).map_err(|e| e.to_string())?;
                let interactive = id == SAVE_AS || project;
                let path = if interactive {
                    let Some(path) = files::pick(self.hwnd, &self.folder, true, project)? else {
                        return self.paint();
                    };
                    path
                } else {
                    self.folder.join(files::stamp() + ".png")
                };
                files::save(&path, f, e.legend && id != PAIR, interactive)?;
                if id == PAIR {
                    files::save_bytes(&path.with_extension("md"), f.feedback().as_bytes(), false)?
                }
                if let Some(parent) = path.parent().filter(|_| self.prefs.folder.is_none()) {
                    self.folder = parent.into();
                }
                if !project {
                    self.hide();
                }
                if !interactive {
                    self.notify(&format!("Сохранено в {}", self.folder.display()));
                }
            }
            PRINT => files::print(self.hwnd, f.export(e.legend)?.as_ref())?,
            PHOTOPEA | SEARCH => {
                let (msg, url) = if id == PHOTOPEA {
                    (
                        "Скопировать снимок и открыть Photopea? В окне редактора нажмите Ctrl + V.",
                        "https://www.photopea.com/",
                    )
                } else {
                    ("Скопировать снимок и открыть Google Картинки? Нажмите значок камеры и вставьте снимок через Ctrl + V.","https://images.google.com/")
                };
                if confirm(self.hwnd, msg) {
                    files::copy(self.hwnd, f.export(e.legend)?.as_ref())?;
                    files::open_external(url)?;
                    self.hide();
                }
            }
            UPLOAD => {
                if self.share.is_some() {
                    return Err("Загрузка ещё не завершилась.".into());
                }
                if confirm(self.hwnd,"Опубликовать PNG на Litterbox (catbox.moe) на 1 час? Любой со ссылкой сможет скачать снимок. Не отправляйте личные данные."){
                let bytes=f.export(e.legend)?.encode("png")?;
                let (send,receive)=std::sync::mpsc::channel();
                let win=self.hwnd as usize;
                std::thread::spawn(move||{
                    let _=send.send(files::share(bytes));
                    unsafe{PostMessageW(win as HWND,SHARE_DONE,0,0);}
                });
                self.share=Some(receive);self.hide();self.notify("Загружаю снимок…");
            }
            }
            _ => {
                if let Some((t, _, _)) = id
                    .checked_sub(TOOLS_START)
                    .and_then(|i| TOOLS.get(i as usize))
                {
                    e.tool = *t;
                    e.select(None);
                }
            }
        }
        self.paint()
    }
}
