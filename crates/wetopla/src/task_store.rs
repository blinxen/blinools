use std::collections::BTreeMap;
use std::env;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};
use chrono::Utc;
use config::lock::FileLock;
use taskchampion::storage::AccessMode;
use taskchampion::{Operation, Operations, Replica, SqliteStorage, Status, Task, Uuid};

use crate::project::Project;

pub struct TaskStore {
    replica: Replica<SqliteStorage>,
    _lock: FileLock,
    pub another_session_open: bool,
}

impl TaskStore {
    pub async fn open(state_dir: &Path) -> Result<Self> {
        let data_dir = env::var_os("TASKDATA")
            .filter(|path| !path.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| state_dir.join(".task"));
        config::create_dir(&data_dir)
            .with_context(|| format!("creating the task directory {}", data_dir.display()))?;
        let (lock, another_session_open) =
            FileLock::acquire_shared(&data_dir.join("wetopla.lock"))?;
        let storage = SqliteStorage::new(&data_dir, AccessMode::ReadWrite, true)
            .await
            .with_context(|| {
                format!(
                    "opening the TaskChampion database in {}",
                    data_dir.display()
                )
            })?;
        Ok(Self {
            replica: Replica::new(storage),
            _lock: lock,
            another_session_open,
        })
    }

    pub async fn projects(&mut self) -> Result<Vec<Project>> {
        let mut groups = BTreeMap::<Option<String>, Vec<Task>>::new();
        for task in self.replica.all_tasks().await?.into_values() {
            // TODO: Support recurring
            if !matches!(task.get_status(), Status::Pending | Status::Completed) {
                continue;
            }
            let name = task
                .get_value("project")
                .filter(|name| !name.is_empty())
                .map(str::to_owned);
            groups.entry(name).or_default().push(task);
        }
        Ok(groups
            .into_iter()
            .map(|(name, mut tasks)| {
                tasks.sort_by_key(|task| (task.get_entry(), task.get_uuid()));
                Project { name, tasks }
            })
            .collect())
    }

    pub async fn add(&mut self, title: &str, project: Option<&str>) -> Result<Uuid> {
        let mut ops = vec![Operation::UndoPoint];
        let uuid = Uuid::new_v4();
        let mut task = self.replica.create_task(uuid, &mut ops).await?;
        task.set_status(Status::Pending, &mut ops)?;
        task.set_entry(Some(Utc::now()), &mut ops)?;
        task.set_description(title.to_owned(), &mut ops)?;
        if let Some(project) = project {
            task.set_value("project", Some(project.to_owned()), &mut ops)?;
        }
        self.replica.commit_operations(ops).await?;
        Ok(uuid)
    }

    pub async fn rename_task(&mut self, task: &Task, title: &str) -> Result<()> {
        self.change_tasks(std::slice::from_ref(task), |task, ops| {
            let description = match task.get_description().split_once('\n') {
                Some((_, body)) => format!("{title}\n{body}"),
                None => title.to_owned(),
            };
            task.set_description(description, ops)?;
            Ok(())
        })
        .await
    }

    pub async fn set_description(&mut self, task: &Task, description: &str) -> Result<()> {
        ensure!(
            !description
                .lines()
                .next()
                .unwrap_or_default()
                .trim()
                .is_empty(),
            "Enter a title on the first line"
        );
        self.change_tasks(std::slice::from_ref(task), |task, ops| {
            task.set_description(description.to_owned(), ops)?;
            Ok(())
        })
        .await
    }

    pub async fn toggle_done(&mut self, task: &Task) -> Result<()> {
        self.change_tasks(std::slice::from_ref(task), |task, ops| {
            if task.get_status() == Status::Completed {
                task.set_status(Status::Pending, ops)?;
            } else {
                task.stop(ops)?;
                task.done(ops)?;
            }
            Ok(())
        })
        .await
    }

    pub async fn rename_project(&mut self, project: &Project, title: &str) -> Result<()> {
        self.change_tasks(&project.tasks, |task, ops| {
            task.set_value("project", Some(title.to_owned()), ops)?;
            Ok(())
        })
        .await
    }

    pub async fn delete(&mut self, tasks: &[Task]) -> Result<()> {
        self.change_tasks(tasks, |task, ops| {
            task.stop(ops)?;
            task.set_status(Status::Deleted, ops)?;
            Ok(())
        })
        .await
    }

    async fn change_tasks(
        &mut self,
        tasks: &[Task],
        mut change: impl FnMut(&mut Task, &mut Operations) -> Result<()>,
    ) -> Result<()> {
        let mut ops = vec![Operation::UndoPoint];
        for t in tasks {
            let uuid = t.get_uuid();
            let mut task = self
                .replica
                .get_task(uuid)
                .await?
                .with_context(|| format!("task {uuid} no longer exists"))?;
            change(&mut task, &mut ops)?;
        }
        self.replica.commit_operations(ops).await?;
        Ok(())
    }
}
