mod tasks;
mod theme;

slint::include_modules!();

use slint::{DataTransfer, ModelRc, VecModel};
use std::rc::Rc;
use tasks::{Event, Repository, Task};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let repo = Rc::new(Repository::open()?);
    let ui = MainWindow::new()?;
    let weak = ui.as_weak();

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
    ui.global::<Api>().on_move_task(move |id, status| {
        if let Err(error) = move_repo.move_to(&id, &status) {
            if let Some(ui) = move_ui.upgrade() {
                ui.set_error_message(error.to_string().into());
            }
            return;
        }
        if let Some(ui) = move_ui.upgrade() {
            ui.set_error_message("".into());
            if let Err(error) = refresh(&ui, &move_repo) {
                ui.set_error_message(error.to_string().into());
            }
        }
    });

    let select_repo = repo.clone();
    let select_ui = ui.as_weak();
    ui.global::<Api>().on_select_task(move |id| {
        if let Some(ui) = select_ui.upgrade() {
            match select_repo.get(&id) {
                Ok(task) => {
                    ui.set_edit_id(task.id.into());
                    ui.set_edit_title(task.title.into());
                    ui.set_edit_details(task.details.into());
                    ui.set_edit_priority(task.priority.into());
                    ui.set_edit_project(task.project.into());
                    ui.set_edit_due_date(task.due_date.unwrap_or_default().into());
                    ui.set_error_message("".into());
                }
                Err(error) => ui.set_error_message(error.to_string().into()),
            }
        }
    });

    refresh(&ui, &repo)?;

    let add_repo = repo.clone();
    let add_ui = ui.as_weak();
    ui.on_add_task(move |title| {
        let result = add_repo.add(&title);
        if let Some(ui) = add_ui.upgrade() {
            match result {
                Ok(()) => {
                    ui.set_error_message("".into());
                    if let Err(error) = refresh(&ui, &add_repo) {
                        ui.set_error_message(error.to_string().into());
                    }
                }
                Err(error) => ui.set_error_message(error.to_string().into()),
            }
        }
    });

    let save_repo = repo.clone();
    let save_ui = ui.as_weak();
    ui.on_save_task(move |id, title, details, priority, project, due| {
        let result = save_repo.update(&id, &title, &details, &priority, &project, &due);
        if let Some(ui) = save_ui.upgrade() {
            match result {
                Ok(()) => {
                    ui.set_edit_id("".into());
                    ui.set_error_message("".into());
                    if let Err(error) = refresh(&ui, &save_repo) {
                        ui.set_error_message(error.to_string().into());
                    }
                }
                Err(error) => ui.set_error_message(error.to_string().into()),
            }
        }
    });

    let cancel_ui = ui.as_weak();
    ui.on_cancel_edit(move || {
        if let Some(ui) = cancel_ui.upgrade() {
            ui.set_edit_id("".into());
            ui.set_error_message("".into());
        }
    });

    let history_repo = repo.clone();
    let history_ui = ui.as_weak();
    ui.on_open_history(move || {
        if let Some(ui) = history_ui.upgrade() {
            match history_repo.history() {
                Ok(events) => {
                    ui.set_history_rows(
                        VecModel::from(events.iter().map(HistoryRow::from).collect::<Vec<_>>())
                            .into(),
                    );
                    ui.set_history_visible(true);
                    ui.set_edit_id("".into());
                }
                Err(error) => ui.set_error_message(error.to_string().into()),
            }
        }
    });

    let board_ui = ui.as_weak();
    ui.on_open_board(move || {
        if let Some(ui) = board_ui.upgrade() {
            ui.set_history_visible(false);
        }
    });

    let search_repo = repo.clone();
    let search_ui = ui.as_weak();
    ui.on_search_changed(move |query| {
        if let Some(ui) = search_ui.upgrade() {
            if let Err(error) = refresh_query(&ui, &search_repo, &query) {
                ui.set_error_message(error.to_string().into());
            }
        }
    });

    let backup_repo = repo;
    ui.on_backup(move || {
        if let Some(ui) = weak.upgrade() {
            match backup_repo.backup() {
                Ok(path) => {
                    ui.set_error_message(format!("Backup saved: {}", path.display()).into())
                }
                Err(error) => ui.set_error_message(error.to_string().into()),
            }
        }
    });

    ui.run()?;
    Ok(())
}

fn refresh(ui: &MainWindow, repo: &Repository) -> Result<(), tasks::Error> {
    refresh_query(ui, repo, "")
}

fn refresh_query(ui: &MainWindow, repo: &Repository, query: &str) -> Result<(), tasks::Error> {
    let tasks = repo.list(query)?;
    let model = |status: &str| -> ModelRc<TaskCard> {
        VecModel::from(
            tasks
                .iter()
                .filter(|task| task.status == status)
                .map(TaskCard::from)
                .collect::<Vec<_>>(),
        )
        .into()
    };
    ui.set_inbox_tasks(model("inbox"));
    ui.set_do_tasks(model("do"));
    ui.set_next_tasks(model("next"));
    ui.set_waiting_tasks(model("waiting"));
    ui.set_later_tasks(model("later"));
    ui.set_done_tasks(model("done"));
    ui.set_dropped_tasks(model("dropped"));
    ui.set_summary_label(repo.summary()?.into());
    Ok(())
}

impl From<&Task> for TaskCard {
    fn from(task: &Task) -> Self {
        Self {
            id: task.id.clone().into(),
            title: task.title.clone().into(),
            details: task.details.clone().into(),
            priority: task.priority.clone().into(),
            project: task.project.clone().into(),
            due_date: task.due_date.clone().unwrap_or_default().into(),
        }
    }
}

impl From<&Event> for HistoryRow {
    fn from(event: &Event) -> Self {
        Self {
            task_title: event.task_title.clone().into(),
            summary: event.summary.clone().into(),
            occurred_at: event.occurred_at.clone().into(),
        }
    }
}
