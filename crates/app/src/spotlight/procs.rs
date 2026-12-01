use super::*;
use super::{finish_closing, hit};

pub unsafe extern "system" fn ctl_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
  unsafe {
    match msg {
      WM_HOTKEY => {
        if wp.0 as i32 == HOTKEY_APPS {
          toggle_mode(Mode::Apps);
        } else {
          toggle();
        }
        LRESULT(0)
      }
      WM_APPS => {
        with_spot(|s| {
          s.apps = apps::snapshot();
          s.names = s.apps.iter().map(|a| a.name.clone()).collect();
          s.rebuild_rows();
          s.render();
        });
        LRESULT(0)
      }
      WM_TIMER if wp.0 == T_FINISH => {
        let _ = KillTimer(Some(hwnd), T_FINISH);
        finish_closing();
        LRESULT(0)
      }
      WM_FILES => {
        with_spot(|s| {
          if s.take_files() && matches!(s.mode, Mode::Search | Mode::Files) {
            let (sel, scroll) = (s.sel, s.scroll);
            s.rebuild_rows();
            s.sel = sel.min(s.rows.len().saturating_sub(1));
            s.scroll = scroll;
            s.render();
          }
        });
        LRESULT(0)
      }
      m if m == crate::client::WM_SEARCH_COMMAND => {
        run_command(wp.0);
        LRESULT(0)
      }
      m if m == prefs::WM_PREFS => {
        clipboard::set_enabled(prefs::get().clipboard_history);
        with_spot(|s| {
          s.update_geometry();
          s.render();
        });
        LRESULT(0)
      }
      m if m == crate::tray::WM_TRAY => crate::tray::handle_tray_message(hwnd, lp),
      _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
  }
}

pub unsafe extern "system" fn spot_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
  unsafe {
    match msg {
      WM_CHAR => {
        let c = wp.0 as u32;
        if c >= 32
          && c != 127
          && !ctrl_down()
          && let Some(ch) = char::from_u32(c)
        {
          with_spot(|s| {
            s.menu = None;
            if s.editing.is_some() {
              if ch.is_ascii_alphanumeric() && s.edit_buf.len() < 6 {
                s.edit_buf.push(ch.to_ascii_lowercase());
                s.render();
              }
              return;
            }
            s.edit.insert(&mut s.query, ch.encode_utf8(&mut [0u8; 4]));
            s.query_changed();
          });
        }
        LRESULT(0)
      }
      WM_KEYDOWN => {
        let vk = wp.0 as u16;
        if ctrl_down() && (0x31..=0x34).contains(&vk) {
          if let Some(m) = Mode::from_digit((vk - 0x30) as u32) {
            with_spot(|s| s.set_mode(m));
          }
          return LRESULT(0);
        }
        if ctrl_down() && matches!(vk, 0x41 | 0x43 | 0x56 | 0x58) {
          // Ctrl+A / C / V / X act on the input line.
          with_spot(|s| s.shortcut(vk));
          return LRESULT(0);
        }
        if vk == VK_ESCAPE.0 {
          let handled = with_spot(|s| {
            if s.menu.is_some() {
              s.menu = None;
              s.render();
              return true;
            }
            if s.icon_edit.is_some() {
              // First Esc clears what was typed, the second leaves the icon picker.
              if s.query.is_empty() {
                s.end_icon_edit();
              } else {
                s.query.clear();
                s.edit = LineEdit::default();
                s.rebuild_rows();
                s.render();
              }
              return true;
            }
            if s.editing.is_some() {
              s.finish_edit_key(false);
              return true;
            }
            if !s.query.is_empty() {
              s.query.clear();
              s.edit = LineEdit::default();
              s.files.clear();
              s.rebuild_rows();
              s.render();
              return true;
            }
            if s.mode != Mode::Search {
              s.set_mode(Mode::Search);
              return true;
            }
            false
          })
          .unwrap_or(false);
          if !handled {
            close();
          }
        } else if vk == VK_BACK.0 {
          with_spot(|s| {
            s.menu = None;
            if s.editing.is_some() {
              s.edit_buf.pop();
              s.render();
              return;
            }
            s.edit.backspace(&mut s.query, ctrl_down());
            s.query_changed();
          });
        } else if vk == VK_DELETE.0 {
          with_spot(|s| {
            if s.editing.is_some() {
              return;
            }
            s.edit.delete(&mut s.query, ctrl_down());
            s.query_changed();
          });
        } else if vk == VK_HOME.0 || vk == VK_END.0 {
          with_spot(|s| {
            if s.editing.is_some() {
              return;
            }
            s.edit.clamp(&s.query);
            if vk == VK_HOME.0 {
              s.edit.home(shift_down());
            } else {
              s.edit.end(&s.query, shift_down());
            }
            s.render();
          });
        } else if vk == VK_F2.0 {
          with_spot(|s| {
            s.menu = None;
            s.start_icon_edit();
          });
        } else if vk == VK_TAB.0 {
          with_spot(|s| {
            if s.mode == Mode::Actions || s.mode == Mode::Search {
              s.start_edit_key();
            }
          });
        } else if vk == VK_DOWN.0 || vk == VK_UP.0 || vk == VK_LEFT.0 || vk == VK_RIGHT.0 {
          with_spot(|s| {
            let (dx, dy) = match vk {
              v if v == VK_DOWN.0 => (0, 1),
              v if v == VK_UP.0 => (0, -1),
              v if v == VK_LEFT.0 => (-1, 0),
              _ => (1, 0),
            };
            if s.menu.is_some() {
              if dy != 0 {
                s.menu_move(dy);
              }
              return;
            }
            if s.editing.is_some() {
              return;
            }
            // Left / Right move the caret, except in the app grid while nothing is typed.
            if dx != 0 && !(s.mode == Mode::Apps && s.query.is_empty()) {
              s.edit.clamp(&s.query);
              if dx < 0 {
                s.edit.left(&s.query, shift_down(), ctrl_down());
              } else {
                s.edit.right(&s.query, shift_down(), ctrl_down());
              }
              s.render();
              return;
            }
            s.move_sel(dx, dy);
          });
        } else if vk == VK_RETURN.0 {
          let run = with_spot(|s| {
            if s.menu.is_some() {
              return s.menu_enter();
            }
            if s.editing.is_some() {
              s.finish_edit_key(true);
              return Run::Nothing;
            }
            s.take_run()
          })
          .unwrap_or(Run::Nothing);
          if !matches!(run, Run::Nothing) {
            close();
            perform(run);
          }
        }
        LRESULT(0)
      }
      WM_MOUSEWHEEL => {
        let delta = (wp.0 >> 16) as i16;
        with_spot(|s| {
          s.menu = None;
          if matches!(s.mode, Mode::Apps | Mode::Files) && s.query.trim().is_empty() {
            let max = (s.content_h - (s.view.1 - s.view.0)).max(0.0);
            s.pscroll = (s.pscroll + if delta < 0 { 72.0 } else { -72.0 } * s.dpi).clamp(0.0, max);
            s.render();
            return;
          }
          let step = if s.mode == Mode::Apps { 1 } else { 2 };
          let per = if s.mode == Mode::Apps { COLS } else { 1 };
          let max_scroll = if s.mode == Mode::Apps {
            s.rows.len().div_ceil(per).saturating_sub(GRID_ROWS)
          } else {
            s.rows.len().saturating_sub(8)
          };
          s.scroll = if delta < 0 {
            (s.scroll + step).min(max_scroll)
          } else {
            s.scroll.saturating_sub(step)
          };
          s.render();
        });
        LRESULT(0)
      }
      WM_MOUSEMOVE => {
        let (x, y) = ((lp.0 as i16) as f32, ((lp.0 >> 16) as i16) as f32);
        with_spot(|s| {
          if !s.tracking {
            let mut t = TRACKMOUSEEVENT {
              cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
              dwFlags: TME_LEAVE,
              hwndTrack: hwnd,
              dwHoverTime: 0,
            };
            if TrackMouseEvent(&mut t).is_ok() {
              s.tracking = true;
            }
          }
          if s.morphing {
            return;
          }
          if s.menu.is_some() {
            let over = s.hits.iter().find(|(r, _)| hit(*r, x, y)).and_then(|(_, k)| match k {
              HitKind::Menu(i) => Some(*i),
              _ => None,
            });
            if let Some(m) = s.menu.as_mut()
              && over != m.sel
              && over.is_some()
            {
              m.sel = over;
              s.render();
            }
            return;
          }
          if s.compact() {
            if !s.buttons {
              s.buttons = true;
              s.buttons_intro = true;
              s.hover_mode = None;
              s.render();
              return;
            }
            let hm = s
              .hits
              .iter()
              .find(|(r, k)| hit(*r, x, y) && matches!(k, HitKind::Mode(_)))
              .and_then(|(_, k)| match k {
                HitKind::Mode(m) => Some(*m),
                _ => None,
              });
            if hm != s.hover_mode {
              s.hover_mode = hm;
              s.render();
            }
            return;
          }
          let h = s
            .hits
            .iter()
            .find(|(r, k)| hit(*r, x, y) && matches!(k, HitKind::Row(_) | HitKind::Cell(_)))
            .map(|(_, k)| *k);
          let idx = match h {
            Some(HitKind::Row(i)) | Some(HitKind::Cell(i)) => Some(i),
            _ => None,
          };
          if let Some(i) = idx
            && i != s.sel
          {
            s.sel = i;
            s.render();
          }
        });
        LRESULT(0)
      }
      WM_MOUSELEAVE_SPOT => {
        with_spot(|s| {
          s.tracking = false;
          if s.compact() && s.buttons && !s.morphing {
            s.buttons = false;
            s.hover_mode = None;
            s.render();
          }
        });
        LRESULT(0)
      }
      WM_TIMER => {
        let id = wp.0;
        if id == T_MORPH {
          with_spot(|s| s.finish_morph());
        } else if id == T_REGION {
          let _ = KillTimer(Some(hwnd), T_REGION);
          with_spot(|s| s.set_region(s.cur));
        }
        LRESULT(0)
      }
      WM_LBUTTONUP => {
        let (x, y) = ((lp.0 as i16) as f32, ((lp.0 >> 16) as i16) as f32);
        let run = with_spot(|s| {
          let k = s.hits.iter().find(|(r, _)| hit(*r, x, y)).map(|(_, k)| *k);
          if s.menu.is_some() {
            // A click inside the menu picks an entry; a click anywhere else only closes the menu.
            return match k {
              Some(HitKind::Menu(i)) => s.menu_pick(i),
              Some(HitKind::MenuBg) => Run::Nothing,
              _ => {
                s.menu = None;
                s.render();
                Run::Nothing
              }
            };
          }
          let Some(k) = k else {
            return Run::Nothing;
          };
          match k {
            HitKind::Mode(m) => {
              s.set_mode(m);
              Run::Nothing
            }
            HitKind::Filter(f) => {
              s.filter = if s.filter == Some(f) { None } else { Some(f) };
              s.rebuild_rows();
              s.render();
              Run::Nothing
            }
            HitKind::Cat(c) => {
              s.cat = c;
              s.rebuild_rows();
              s.render();
              Run::Nothing
            }
            HitKind::Row(i) | HitKind::Cell(i) => {
              s.sel = i;
              s.take_run()
            }
            HitKind::ShowMore(si) => {
              if let Some(e) = s.expanded.get_mut(si) {
                *e = !*e;
              }
              s.render();
              Run::Nothing
            }
            HitKind::More => {
              s.more_open = !s.more_open;
              s.render();
              Run::Nothing
            }
            HitKind::MoreItem => {
              s.more_open = false;
              match s.mode {
                Mode::Clipboard => {
                  clipboard::clear();
                  s.rebuild_rows();
                  s.render();
                  Run::Nothing
                }
                Mode::Apps => {
                  let all = s.expanded.iter().all(|e| *e);
                  for e in s.expanded.iter_mut() {
                    *e = !all;
                  }
                  s.render();
                  Run::Nothing
                }
                _ => Run::Nothing,
              }
            }
            HitKind::FType(i) => {
              s.ftype = if s.ftype == Some(i) { None } else { Some(i) };
              s.rebuild_rows();
              s.render();
              Run::Nothing
            }
            HitKind::CopyRow(i) => s.rows.get(i).map(|r| Run::Copy(r.path.clone())).unwrap_or(Run::Nothing),
            HitKind::Menu(_) | HitKind::MenuBg => Run::Nothing,
          }
        })
        .unwrap_or(Run::Nothing);
        if !matches!(run, Run::Nothing) {
          close();
          perform(run);
        }
        LRESULT(0)
      }
      WM_RBUTTONUP => {
        let (x, y) = ((lp.0 as i16) as f32, ((lp.0 >> 16) as i16) as f32);
        with_spot(|s| {
          // A right click on the open menu itself does nothing.
          if s.menu.is_some()
            && matches!(
              s.hits.iter().find(|(r, _)| hit(*r, x, y)).map(|(_, k)| *k),
              Some(HitKind::Menu(_) | HitKind::MenuBg)
            )
          {
            return;
          }
          let row = s
            .hits
            .iter()
            .find_map(|(r, k)| match k {
              HitKind::Row(i) | HitKind::Cell(i) if hit(*r, x, y) => Some(*i),
              _ => None,
            });
          // Right click on an app or file opens its menu; anywhere else closes a menu that is open.
          let was_open = s.menu.is_some();
          let opened = row.is_some_and(|i| s.open_menu(i, x, y));
          if !opened {
            s.menu = None;
          }
          if opened || was_open {
            s.render();
          }
        });
        LRESULT(0)
      }
      WM_ACTIVATE => {
        // The right-click menu and the file dialog opened from it take focus; that must not close the panel.
        if (wp.0 & 0xFFFF) == 0 && !super::ctxmenu::busy() {
          let _ = PostMessageW(Some(hwnd), WM_CLOSE_SPOT, WPARAM(0), LPARAM(0));
        }
        LRESULT(0)
      }
      m if m == WM_CLOSE_SPOT => {
        close();
        LRESULT(0)
      }
      _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
  }
}
