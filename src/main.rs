mod tasks;
mod theme;

slint::include_modules!();

use slint::{DataTransfer, ModelRc, VecModel};
use std::{cell::RefCell, rc::Rc, time::Duration};
use tasks::{Event, Repository, Task};

const STATUSES: [&str; 7] = ["inbox", "do", "next", "waiting", "later", "done", "dropped"];
const PRIORITIES: [&str; 3] = ["H", "M", "L"];

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let repo = Rc::new(Repository::open()?);
    let ui = MainWindow::new()?;
    slint::set_xdg_app_id("taskboard")?;
    let weak = ui.as_weak();
    let current_query = Rc::new(RefCell::new(String::new()));
    theme::apply(&ui);
    let _theme_watcher = theme::watch(weak.clone());

    ui.global::<Api>().on_make_transfer(|id| {
        let mut payload = DataTransfer::default();
        payload.set_plain_text(id);
        payload
    });
    ui.global::<Api>().on_read_transfer(|payload| {
        payload
            .plain_text()
            .map(|text| text.to_string().into())
            .unwrap_or_default()
    });

    let move_repo = repo.clone();
    let move_ui = ui.as_weak();
    let move_query = current_query.clone();
    ui.global::<Api>().on_move_task(move |id, status| {
        if let Err(error) = move_repo.move_to(&id, &status) {
            if let Some(window) = move_ui.upgrade() {
                show_toast(&window, &error.to_string());
            }
        } else if let Some(ui) = move_ui.upgrade() {
            let query = move_query.borrow().clone();
            if let Err(error) = refresh(&ui, &move_repo, &query, ui.get_history_filter()) {
                show_toast(&ui, &error.to_string());
            }
        }
    });

    let new_ui = ui.as_weak();
    ui.global::<Api>().on_new_task(move |status| {
        if let Some(ui) = new_ui.upgrade() {
            ui.set_edit_id("".into());
            ui.set_edit_title("".into());
            ui.set_edit_details("".into());
            ui.set_edit_priority(1);
            ui.set_edit_status(status_index(&status) as i32);
            ui.set_edit_project("".into());
            ui.set_edit_due_date("".into());
            ui.set_dialog_error("".into());
            ui.set_dialog_open(true);
        }
    });

    let select_repo = repo.clone();
    let select_ui = ui.as_weak();
    ui.global::<Api>().on_select_task(move |id| {
        if let Some(ui) = select_ui.upgrade() {
            match select_repo.get(&id) {
                Ok(task) => {
                    set_edit(&ui, task);
                    ui.set_dialog_open(true);
                }
                Err(error) => ui.set_toast(error.to_string().into()),
            }
        }
    });

    let save_repo = repo.clone();
    let save_ui = ui.as_weak();
    let save_query = current_query.clone();
    ui.on_save_task(move |id, title, details, priority, status, project, due| {
        let priority = PRIORITIES.get(priority as usize).copied().unwrap_or("M");
        let status = STATUSES.get(status as usize).copied().unwrap_or("inbox");
        let result = if id.is_empty() {
            save_repo.create(&title, &details, priority, status, &project, &due)
        } else {
            save_repo.update(&id, &title, &details, priority, status, &project, &due)
        };
        if let Some(ui) = save_ui.upgrade() {
            match result {
                Ok(()) => {
                    ui.set_dialog_error("".into());
                    ui.invoke_close_dialog();
                    let query = save_query.borrow().clone();
                    if let Err(error) = refresh(&ui, &save_repo, &query, ui.get_history_filter()) {
                        show_toast(&ui, &error.to_string());
                    }
                    show_toast(&ui, "Task saved");
                }
                Err(error) => ui.set_dialog_error(error.to_string().into()),
            }
        }
    });

    let history_repo = repo.clone();
    let history_ui = ui.as_weak();
    let history_query = current_query.clone();
    ui.on_history_filter_changed(move |filter| {
        if let Some(ui) = history_ui.upgrade() {
            let query = history_query.borrow().clone();
            if let Err(error) = refresh(&ui, &history_repo, &query, filter) {
                show_toast(&ui, &error.to_string());
            }
        }
    });

    let search_repo = repo.clone();
    let search_ui = ui.as_weak();
    let search_query = current_query.clone();
    ui.on_search_changed(move |query| {
        *search_query.borrow_mut() = query.to_string();
        if let Some(ui) = search_ui.upgrade() {
            if let Err(error) = refresh(&ui, &search_repo, &query, ui.get_history_filter()) {
                show_toast(&ui, &error.to_string());
            }
        }
    });

    refresh(&ui, &repo, "", 0)?;
    ui.invoke_focus_keys();
    ui.run()?;
    Ok(())
}

fn refresh(
    ui: &MainWindow,
    repo: &Repository,
    query: &str,
    history_filter: i32,
) -> Result<(), tasks::Error> {
    let tasks = repo.list(query)?;
    let model = |status: &str| -> ModelRc<TaskCard> {
        ModelRc::new(VecModel::from(
            tasks
                .iter()
                .filter(|task| task.status == status)
                .map(TaskCard::from)
                .collect::<Vec<_>>(),
        ))
    };
    ui.set_inbox_tasks(model("inbox"));
    ui.set_do_tasks(model("do"));
    ui.set_next_tasks(model("next"));
    ui.set_waiting_tasks(model("waiting"));
    ui.set_later_tasks(model("later"));
    ui.set_done_tasks(model("done"));
    ui.set_dropped_tasks(model("dropped"));

    let summary = repo.summary()?;
    ui.set_open_count(summary.open as i32);
    ui.set_due_soon(summary.due_soon as i32);
    ui.set_overdue(summary.overdue as i32);
    ui.set_done_month(summary.done_month as i32);
    ui.set_today_label(
        chrono::Local::now()
            .format("%A, %B %-d")
            .to_string()
            .to_uppercase()
            .into(),
    );

    let filter = match history_filter {
        1 => "status",
        2 => "updated",
        3 => "created",
        _ => "all",
    };
    let events = repo.history(filter)?;
    let rows = events.iter().map(HistoryRow::from).collect::<Vec<_>>();
    ui.set_history_rows(ModelRc::new(VecModel::from(rows)));
    ui.set_activity_rows(ModelRc::new(VecModel::from(
        events
            .iter()
            .take(5)
            .map(HistoryRow::from)
            .collect::<Vec<_>>(),
    )));
    Ok(())
}

fn set_edit(ui: &MainWindow, task: Task) {
    ui.set_edit_id(task.id.into());
    ui.set_edit_title(task.title.into());
    ui.set_edit_details(task.details.into());
    ui.set_edit_priority(priority_index(&task.priority) as i32);
    ui.set_edit_status(status_index(&task.status) as i32);
    ui.set_edit_project(task.project.into());
    ui.set_edit_due_date(task.due_date.unwrap_or_default().into());
    ui.set_dialog_error("".into());
}

fn priority_index(priority: &str) -> usize {
    PRIORITIES
        .iter()
        .position(|value| *value == priority)
        .unwrap_or(1)
}

fn status_index(status: &str) -> usize {
    STATUSES
        .iter()
        .position(|value| *value == status)
        .unwrap_or(0)
}

fn show_toast(ui: &MainWindow, message: &str) {
    ui.set_toast(message.into());
    let weak = ui.as_weak();
    slint::Timer::single_shot(Duration::from_secs(4), move || {
        if let Some(ui) = weak.upgrade() {
            ui.set_toast("".into());
        }
    });
}

impl From<&Task> for TaskCard {
    fn from(task: &Task) -> Self {
        Self {
            id: task.id.clone().into(),
            title: task.title.clone().into(),
            details: task.details.clone().into(),
            status: task.status.clone().into(),
            priority: task.priority.clone().into(),
            project: task.project.clone().into(),
            due_date: task.due_date.clone().unwrap_or_default().into(),
        }
    }
}

impl From<&Event> for HistoryRow {
    fn from(event: &Event) -> Self {
        Self {
            kind: event.kind.clone().into(),
            task_title: event.task_title.clone().into(),
            summary: event.summary.clone().into(),
            date: event.date.clone().into(),
            time: event.time.clone().into(),
            relative: event.relative.clone().into(),
        }
    }
}
