use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use sysinfo::{Pid, ProcessesToUpdate, System};

#[derive(Debug, Clone)]
pub struct ManagedProcess {
    pub pid: u32,
    pub name: String,
    pub parent_plugin: String,
    pub cpu_usage: f32,
    pub memory_kb: u64,
    pub status: String,
}

#[derive(Clone)]
pub struct ProcessRegistry {
    processes: Arc<Mutex<HashMap<u32, ManagedProcess>>>,
    sys: Arc<Mutex<System>>,
}

impl ProcessRegistry {
    pub fn new() -> Self {
        Self {
            processes: Arc::new(Mutex::new(HashMap::new())),
            sys: Arc::new(Mutex::new(System::new_all())),
        }
    }

    pub fn register(&self, pid: u32, name: String, parent_plugin: String) {
        tracing::info!(pid = pid, name = %name, parent = %parent_plugin, "Process: registered");
        let mut map = self.processes.lock().unwrap();
        map.insert(
            pid,
            ManagedProcess {
                pid,
                name,
                parent_plugin,
                cpu_usage: 0.0,
                memory_kb: 0,
                status: "Running".to_string(),
            },
        );
    }

    pub fn unregister(&self, pid: u32) {
        if self.processes.lock().unwrap().remove(&pid).is_some() {
            tracing::info!(pid = pid, "Process: unregistered");
        } else {
            tracing::debug!(pid = pid, "Process: unregister called for unknown pid");
        }
    }

    pub fn refresh_metrics(&self) {
        let start = std::time::Instant::now();
        let mut sys = self.sys.lock().unwrap();
        sys.refresh_processes(ProcessesToUpdate::All, true);

        let mut map = self.processes.lock().unwrap();
        for (pid, entry) in map.iter_mut() {
            if let Some(proc_info) = sys.process(Pid::from_u32(*pid)) {
                entry.cpu_usage = proc_info.cpu_usage();
                entry.memory_kb = proc_info.memory() / 1024;
                entry.status = format!("{:?}", proc_info.status());
            } else {
                if entry.status != "Exited" {
                    tracing::info!(pid = *pid, name = %entry.name, "Process: detected exit (pid no longer alive)");
                }
                entry.status = "Exited".to_string();
            }
        }
        drop(map);
        drop(sys);
        let elapsed = start.elapsed();
        if elapsed.as_millis() > 300 {
            tracing::warn!(
                elapsed_ms = elapsed.as_millis() as u64,
                "Process metrics refresh was slow - possible system-level slowdown (AV scan, high load)"
            );
        }
        tracing::trace!(elapsed_ms = elapsed.as_millis() as u64, "Process metrics refreshed");
    }

    pub fn list(&self) -> Vec<ManagedProcess> {
        let map = self.processes.lock().unwrap();
        let mut list: Vec<_> = map.values().cloned().collect();
        list.sort_by_key(|p| p.pid);
        list
    }

    pub fn kill_process(&self, pid: u32) -> bool {
        tracing::info!(pid = pid, "Process: kill requested");
        let mut sys = self.sys.lock().unwrap();
        // A process started a moment ago may not be in the periodic snapshot yet.
        sys.refresh_processes(ProcessesToUpdate::Some(&[Pid::from_u32(pid)]), true);
        if let Some(proc_info) = sys.process(Pid::from_u32(pid)) {
            let killed = proc_info.kill();
            if killed {
                drop(sys);
                self.unregister(pid);
                tracing::info!(pid = pid, "Process: kill succeeded");
            } else {
                tracing::warn!(pid = pid, "Process: kill call returned false");
            }
            return killed;
        }
        tracing::warn!(pid = pid, "Process: kill requested but pid not found in system snapshot");
        false
    }
}
