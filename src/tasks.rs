use chrono::{Local, Utc};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use std::{env, error::Error as StdError, fmt, fs, path::PathBuf};
use uuid::Uuid;

const STATUSES: [&str; 7] = ["inbox", "do", "next", "waiting", "later", "done", "dropped"];
const DEFAULT_DATA_DIR: &str =
    "/home/aaditya/Documents/Codex/2026-12-14/and-the-next-one/outputs/local-task-dashboard/data";

#[derive(Debug)]
pub enum Error {
    Sql(rusqlite::Error),
    Io(std::io::Error),
    Invalid(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Sql(error) => write!(f, "Database error: {error}"),
            Self::Io(error) => write!(f, "File error: {error}"),
            Self::Invalid(message) => f.write_str(message),
        }
    }
}

impl StdError for Error {}
impl From<rusqlite::Error> for Error {
    fn from(error: rusqlite::Error) -> Self {
        Self::Sql(error)
    }
}
impl From<std::io::Error> for Error {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

#[derive(Clone, Debug)]
pub struct Task {
    pub id: String,
    pub title: String,
    pub details: String,
    pub status: String,
    pub priority: String,
    pub project: String,
    pub due_date: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Event {
    pub task_title: String,
    pub summary: String,
    pub occurred_at: String,
}

pub struct Repository {
    conn: Connection,
    data_dir: PathBuf,
}

impl Repository {
    pub fn open() -> Result<Self, Error> {
        let data_dir = env::var_os("TASKBOARD_DATA_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(DEFAULT_DATA_DIR));
        fs::create_dir_all(&data_dir)?;
        let conn = Connection::open(data_dir.join("tasks.sqlite3"))?;
        conn.busy_timeout(std::time::Duration::from_secs(10))?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        conn.execute_batch("PRAGMA journal_mode=WAL;")?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS tasks (
                id TEXT PRIMARY KEY, title TEXT NOT NULL, details TEXT NOT NULL DEFAULT '',
                status TEXT NOT NULL DEFAULT 'inbox' CHECK(status IN ('inbox','do','next','waiting','later','done','dropped')),
                priority TEXT NOT NULL DEFAULT 'M' CHECK(priority IN ('H','M','L')),
                project TEXT NOT NULL DEFAULT '', due_date TEXT, created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL, completed_at TEXT
            );
            CREATE TABLE IF NOT EXISTS task_events (
                id INTEGER PRIMARY KEY AUTOINCREMENT, task_id TEXT NOT NULL, task_title TEXT NOT NULL,
                kind TEXT NOT NULL, summary TEXT NOT NULL, from_status TEXT, to_status TEXT,
                occurred_at TEXT NOT NULL, FOREIGN KEY(task_id) REFERENCES tasks(id) ON DELETE CASCADE
            );
            CREATE INDEX IF NOT EXISTS idx_tasks_status_due ON tasks(status, due_date);
            CREATE INDEX IF NOT EXISTS idx_events_occurred ON task_events(occurred_at DESC);
            CREATE INDEX IF NOT EXISTS idx_events_task ON task_events(task_id, occurred_at DESC);"
        )?;
        Ok(Self { conn, data_dir })
    }

    pub fn list(&self, query: &str) -> Result<Vec<Task>, Error> {
        let needle = format!("%{}%", query.trim());
        let mut statement = self.conn.prepare(
            "SELECT id,title,details,status,priority,project,due_date FROM tasks
             WHERE ?1 = '' OR title LIKE ?2 OR details LIKE ?2 OR project LIKE ?2
             ORDER BY CASE status WHEN 'do' THEN 0 WHEN 'inbox' THEN 1 WHEN 'next' THEN 2
                WHEN 'waiting' THEN 3 WHEN 'later' THEN 4 WHEN 'done' THEN 5 ELSE 6 END,
                CASE priority WHEN 'H' THEN 0 WHEN 'M' THEN 1 ELSE 2 END, due_date IS NULL, due_date, updated_at DESC"
        )?;
        let rows = statement.query_map(params![query.trim(), needle], |row| {
            Ok(Task {
                id: row.get(0)?,
                title: row.get(1)?,
                details: row.get(2)?,
                status: row.get(3)?,
                priority: row.get(4)?,
                project: row.get(5)?,
                due_date: row.get(6)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Error::from)
    }

    pub fn get(&self, id: &str) -> Result<Task, Error> {
        self.conn
            .query_row(
                "SELECT id,title,details,status,priority,project,due_date FROM tasks WHERE id=?1",
                [id],
                |row| {
                    Ok(Task {
                        id: row.get(0)?,
                        title: row.get(1)?,
                        details: row.get(2)?,
                        status: row.get(3)?,
                        priority: row.get(4)?,
                        project: row.get(5)?,
                        due_date: row.get(6)?,
                    })
                },
            )
            .map_err(Error::from)
    }

    pub fn history(&self) -> Result<Vec<Event>, Error> {
        let mut statement = self.conn.prepare(
            "SELECT task_title,summary,occurred_at FROM task_events ORDER BY occurred_at DESC,id DESC",
        )?;
        let rows = statement.query_map([], |row| {
            Ok(Event {
                task_title: row.get(0)?,
                summary: row.get(1)?,
                occurred_at: row.get(2)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Error::from)
    }

    pub fn summary(&self) -> Result<String, Error> {
        let today_date = Local::now().date_naive();
        let today = today_date.format("%Y-%m-%d").to_string();
        let week = (today_date + chrono::Duration::days(7))
            .format("%Y-%m-%d")
            .to_string();
        let month = today_date.format("%Y-%m-01").to_string();
        let values = self.conn.query_row(
            "SELECT
                SUM(status NOT IN ('done','dropped')),
                SUM(status NOT IN ('done','dropped') AND due_date >= ?1 AND due_date <= ?2),
                SUM(status NOT IN ('done','dropped') AND due_date < ?1),
                SUM(completed_at >= ?3)
             FROM tasks",
            params![today, week, month],
            |row| {
                Ok((
                    row.get::<_, Option<i64>>(0)?.unwrap_or(0),
                    row.get::<_, Option<i64>>(1)?.unwrap_or(0),
                    row.get::<_, Option<i64>>(2)?.unwrap_or(0),
                    row.get::<_, Option<i64>>(3)?.unwrap_or(0),
                ))
            },
        )?;
        Ok(format!(
            "Open {}   ·   Due soon {}   ·   Overdue {}   ·   Done this month {}",
            values.0, values.1, values.2, values.3
        ))
    }

    pub fn add(&self, title: &str) -> Result<(), Error> {
        let title = title.trim();
        if title.is_empty() || title.chars().count() > 240 {
            return Err(Error::Invalid("Enter a title of 1–240 characters.".into()));
        }
        let id = Uuid::new_v4().to_string();
        let stamp = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
        let tx = self.conn.unchecked_transaction()?;
        tx.execute("INSERT INTO tasks (id,title,status,priority,created_at,updated_at) VALUES (?1,?2,'inbox','M',?3,?3)", params![id, title, stamp])?;
        tx.execute("INSERT INTO task_events (task_id,task_title,kind,summary,to_status,occurred_at) VALUES (?1,?2,'created','Added to Inbox','inbox',?3)", params![id, title, stamp])?;
        tx.commit()?;
        Ok(())
    }

    pub fn move_to(&self, id: &str, status: &str) -> Result<(), Error> {
        if !STATUSES.contains(&status) {
            return Err(Error::Invalid("Invalid task status.".into()));
        }
        let tx = self
            .conn
            .unchecked_transaction_with_behavior(TransactionBehavior::Immediate)?;
        let row = tx
            .query_row("SELECT title,status FROM tasks WHERE id=?1", [id], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .optional()?;
        let Some((title, old_status)) = row else {
            return Err(Error::Invalid("Task no longer exists.".into()));
        };
        if old_status == status {
            tx.commit()?;
            return Ok(());
        }
        let stamp = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
        let completed_at = if status == "done" {
            Some(stamp.as_str())
        } else {
            None
        };
        tx.execute(
            "UPDATE tasks SET status=?1, updated_at=?2, completed_at=?3 WHERE id=?4",
            params![status, stamp, completed_at, id],
        )?;
        tx.execute("INSERT INTO task_events (task_id,task_title,kind,summary,from_status,to_status,occurred_at) VALUES (?1,?2,'status',?3,?4,?5,?6)", params![id, title, format!("Moved from {} to {}", label(&old_status), label(status)), old_status, status, stamp])?;
        tx.commit()?;
        Ok(())
    }

    pub fn update(
        &self,
        id: &str,
        title: &str,
        details: &str,
        priority: &str,
        project: &str,
        due: &str,
    ) -> Result<(), Error> {
        let title = title.trim();
        if title.is_empty() || title.chars().count() > 240 {
            return Err(Error::Invalid("Enter a title of 1–240 characters.".into()));
        }
        if details.chars().count() > 5000 || project.chars().count() > 100 {
            return Err(Error::Invalid(
                "Details are limited to 5,000 characters and area to 100.".into(),
            ));
        }
        if !["H", "M", "L"].contains(&priority) {
            return Err(Error::Invalid("Choose H, M, or L importance.".into()));
        }
        let due = if due.trim().is_empty() {
            None
        } else {
            chrono::NaiveDate::parse_from_str(due.trim(), "%Y-%m-%d")
                .map_err(|_| Error::Invalid("Use a valid due date in YYYY-MM-DD format.".into()))?;
            Some(due.trim())
        };
        let tx = self
            .conn
            .unchecked_transaction_with_behavior(TransactionBehavior::Immediate)?;
        let old = tx
            .query_row(
                "SELECT title,details,priority,project,due_date,status FROM tasks WHERE id=?1",
                [id],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, String>(3)?,
                        row.get::<_, Option<String>>(4)?,
                        row.get::<_, String>(5)?,
                    ))
                },
            )
            .optional()?
            .ok_or_else(|| Error::Invalid("Task no longer exists.".into()))?;
        let changes = [
            ("title", old.0 != title),
            ("details", old.1 != details),
            ("priority", old.2 != priority),
            ("project", old.3 != project),
            ("due date", old.4.as_deref() != due),
        ];
        if !changes.iter().any(|(_, changed)| *changed) {
            tx.commit()?;
            return Ok(());
        }
        let stamp = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
        tx.execute(
            "UPDATE tasks SET title=?1,details=?2,priority=?3,project=?4,due_date=?5,updated_at=?6 WHERE id=?7",
            params![title, details, priority, project, due, stamp, id],
        )?;
        let fields = changes
            .iter()
            .filter(|(_, changed)| *changed)
            .map(|(name, _)| *name)
            .collect::<Vec<_>>()
            .join(", ");
        tx.execute(
            "INSERT INTO task_events (task_id,task_title,kind,summary,from_status,to_status,occurred_at) VALUES (?1,?2,'updated',?3,?4,?4,?5)",
            params![id, title, format!("Updated {fields}"), old.5, stamp],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn backup(&self) -> Result<PathBuf, Error> {
        let timestamp = Local::now().format("%Y-%m-%d-%H%M%S-%3f");
        let path = self
            .data_dir
            .join(format!("tasks-backup-{timestamp}.sqlite3"));
        let mut target = Connection::open(&path)?;
        let backup = rusqlite::backup::Backup::new(&self.conn, &mut target)?;
        backup.run_to_completion(16, std::time::Duration::from_millis(100), None)?;
        Ok(path)
    }
}

fn label(status: &str) -> &str {
    match status {
        "inbox" => "Inbox",
        "do" => "Do",
        "next" => "Next",
        "waiting" => "Waiting",
        "later" => "Later",
        "done" => "Done",
        "dropped" => "Dropped",
        _ => status,
    }
}
