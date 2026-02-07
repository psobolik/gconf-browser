use cursive::direction::Direction;
use cursive::event::{Event, Key};
use cursive::reexports::log::LevelFilter;
use cursive::style::{BaseColor, ColorStyle, Style};
use cursive::traits::{Nameable, Resizable, Scrollable};
use cursive::utils::markup::StyledString;
use cursive::views::{Button, LinearLayout, ListView, OnEventView, Panel, SelectView, TextView};
use cursive::{Cursive, CursiveRunnable, View, With};
use log::debug;
use std::process::Command;

mod theme;

const DEFAULT_STATUS_TEXT: &str = "";
const STATUS_TEXT_VIEW_NAME: &str = "STATUS_TEXT_VIEW";
const SELECT_VIEW_NAME: &str = "SELECT_VIEW";
const LIST_VIEW_NAME: &str = "LIST_VIEW";
const PATH_SEPARATOR: &str = "/";

#[derive(Default)]
struct UserData {
    current_path: String,
}

#[tokio::main]
async fn main() {
    let level_filter = if let Ok(profile) = std::env::var("PROFILE")
        && profile == "debug"
    {
        LevelFilter::Debug
    } else {
        LevelFilter::Warn
    };
    cursive::logger::init();
    cursive::logger::set_internal_filter_level(level_filter);

    // Set up and run cursive
    let mut siv = cursive::default();
    siv.set_user_data(UserData::default());
    siv.set_theme(theme::theme());
    add_global_callbacks(&mut siv);
    siv.add_layer(main_view());
    set_path(&mut siv, PATH_SEPARATOR, None);
    siv.run();
}
fn add_global_callbacks(siv: &mut CursiveRunnable) {
    siv.add_global_callback('~', Cursive::toggle_debug_console);
    siv.add_global_callback(Event::CtrlChar('q'), |s| s.quit());
    siv.add_global_callback(Event::CtrlChar('c'), |s| s.quit());
    siv.add_global_callback(Event::Key(Key::Backspace), go_back);
}
fn main_view() -> impl View {
    let status_text_view = TextView::new(DEFAULT_STATUS_TEXT).with_name(STATUS_TEXT_VIEW_NAME);

    let back_button = Button::new_raw(" 🠘 ", go_back);
    let directory_select_view = SelectView::<String>::new()
        .autojump()
        .on_select(|siv, item| handle_select(siv, item))
        .on_submit(handle_submit)
        .with_name(SELECT_VIEW_NAME)
        .wrap_with(OnEventView::new)
        .on_pre_event_inner(Event::CtrlChar('p'), |view, _event| {
            Some(view.on_event(Event::Key(Key::Up)))
        })
        .on_pre_event_inner(Event::CtrlChar('n'), |view, _event| {
            Some(view.on_event(Event::Key(Key::Down)))
        });
    let directory_panel = LinearLayout::vertical()
        .child(back_button)
        .child(directory_select_view)
        .scrollable()
        .full_width();

    let keys_list_view = ListView::new()
        .with_name(LIST_VIEW_NAME)
        .scrollable()
        .full_width();
    let main_panel = LinearLayout::horizontal()
        .child(Panel::new(directory_panel))
        .child(Panel::new(keys_list_view))
        .full_screen();

    LinearLayout::vertical()
        .child(status_text_view)
        .child(main_panel)
}
fn handle_submit(siv: &mut Cursive, item: &str) {
    if item.ends_with(PATH_SEPARATOR) {
        set_path(siv, item, None);
    }
}
fn handle_select(siv: &mut Cursive, item: &str) {
    debug!("handle_select: {item}");
    let list = if item.ends_with(PATH_SEPARATOR) {
        dconf_list(item)
    } else {
        vec![dconf_read(item)]
    };
    siv.call_on_name(LIST_VIEW_NAME, |view: &mut ListView| {
        view.clear();
        list.iter()
            .for_each(|item| view.add_child("", TextView::new(item)));
    });
}
fn dconf_list(path: &str) -> Vec<String> {
    let output = Command::new("dconf")
        .arg("list")
        .arg(path)
        .output()
        .expect("Failed to execute `dconf list`");
    let dirs = String::from_utf8_lossy(&output.stdout).to_string();
    dirs.split("\n")
        .filter_map(|s| {
            if !s.is_empty() {
                Some(s.to_string())
            } else {
                None
            }
        })
        .collect()
}
fn dconf_read(key: &str) -> String {
    let output = Command::new("dconf")
        .arg("read")
        .arg(key)
        .output()
        .expect("Failed to execute `dconf read`");
    String::from_utf8_lossy(&output.stdout).to_string()
}
fn set_path(siv: &mut Cursive, path: &str, selected: Option<String>) {
    // Store the new path
    siv.set_user_data(UserData {
        current_path: path.to_owned(),
    });
    // Get the directories in the new path
    let dirs = dconf_list(path);
    // Find the offset of the item to select, if there is one
    // Select a specific item or the first one
    let item = if let Some(item) = selected {
        Some(&item.to_string())
    } else {
        dirs.first()
    };
    let offset = if let Some(selected) = item {
        dirs.iter().position(|item| item == selected)
    } else {
        None
    };
    // Show the directories in the new path, with
    siv.call_on_name(SELECT_VIEW_NAME, |view: &mut SelectView| {
        view.clear();
        view.add_all(dirs.iter().map(|item| (item, format!("{}{}", path, item))));
        if let Some(offset) = offset {
            view.set_selection(offset);
        }
        let _ = view.take_focus(Direction::none());
    });
    // Show the new path
    let status = StyledString::single_span(
        format!("[{path}]"),
        Style::from(ColorStyle::new(BaseColor::Yellow.light(), BaseColor::Black)),
    );
    siv.call_on_name(STATUS_TEXT_VIEW_NAME, |view: &mut TextView| {
        view.set_content(status)
    });
    // Give the directory list focus
    siv.focus_name(SELECT_VIEW_NAME).unwrap();
    // Call handle_select to display the selected item's contents in the right panel
    if let Some(item) = item {
        handle_select(siv, &format!("{}{}", path, item))
    }
}
fn go_back(siv: &mut Cursive) {
    let (path, selected) = if let Some(user_data) = siv.take_user_data::<UserData>() {
        let items: Vec<_> = user_data
            .current_path
            .split(PATH_SEPARATOR)
            .map(|s| s.to_string())
            .collect();
        let items_len = items.len();
        let path = items
            .iter()
            .take(items_len - 2)
            .cloned()
            .collect::<Vec<_>>()
            .join(PATH_SEPARATOR)
            + PATH_SEPARATOR;
        let selected = if items_len > 2 {
            Some(format!("{}{}", items[items_len - 2], PATH_SEPARATOR))
        } else {
            None
        };
        (path, selected)
    } else {
        (String::from(PATH_SEPARATOR), None)
    };
    set_path(siv, path.as_str(), selected);
}
