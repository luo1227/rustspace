//! Revalidate cleanup candidates, apply changes and persist the outcome.
pub mod clean;
pub mod global;
pub mod single;

use clean::{Task, apply};
use rustspace_domain::{
    model::{Config, now},
    tf,
};
use rustspace_inventory::scan::{Progress, scan};
use std::io;

pub fn execute(c: &mut Config, task: Task, progress: &Progress) -> io::Result<String> {
    let old = if matches!(task, Task::File(..)) {
        progress.check()?;
        Default::default()
    } else {
        scan(c, progress)?
    };
    let auto = matches!(task, Task::Auto);
    let result = apply(c, &old, &task);
    if auto {
        c.last_run = now()
    }
    c.record(match &result {
        Ok(s) => s.clone(),
        Err(e) => tf!("未完成 · {e}", "Incomplete · {e}"),
    });
    c.save()?;
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustspace_domain::model::Report;

    #[test]
    fn unknown_cache_id_is_rejected_before_filesystem_access() {
        let task = Task::Cache(usize::MAX, 1);
        assert!(!task.description().is_empty());
        let err = apply(&Config::default(), &Report::default(), &task).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
    }
}
