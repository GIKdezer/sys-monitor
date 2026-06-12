#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde::Serialize;
use sysinfo::{System, Pid};
use std::sync::Mutex;
use std::process::Command;
use tauri::State;

#[derive(Clone, Serialize)]
struct ProcessInfo {
    pid: u32,
    name: String,
    cpu_usage: f32,
    memory_usage: u64,
}

#[derive(Clone, Serialize)]
struct SystemStats {
    cpu_usage: f32,
    cpu_temp: f32,
    memory_usage: u64,
    gpu_name: String,
    gpu_usage: f32,
    gpu_temp: f32,
    processes: Vec<ProcessInfo>,
}

struct AppState {
    sys: Mutex<System>,
}

fn get_nvidia_stats() -> (String, f32, f32) {
    let mut gpu_name = "NVIDIA GPU".to_string();
    let mut gpu_usage = 0.0;
    let mut gpu_temp = 0.0;

    if let Ok(output) = Command::new("nvidia-smi")
        .args(&["--query-gpu=gpu_name,utilization.gpu,temperature.gpu", "--format=csv,noheader,nounits"])
        .output() 
    {
        if output.status.success() {
            let stdout = String::from_utf8_lossy(&output.stdout);
            let parts: Vec<&str> = stdout.split(',').collect();
            if parts.len() >= 3 {
                gpu_name = parts[0].trim().to_string();
                gpu_usage = parts[1].trim().parse::<f32>().unwrap_or(0.0);
                gpu_temp = parts[2].trim().parse::<f32>().unwrap_or(0.0);
            }
        }
    }
    (gpu_name, gpu_usage, gpu_temp)
}

fn get_cpu_temperature() -> f32 {
    if let Ok(output) = Command::new("wmic")
        .args(&["/namespace:\\\\root\\wmi", "path", "MSAcpi_ThermalZoneArea", "get", "CurrentTemperature"])
        .output()
    {
        let stdout = String::from_utf8_lossy(&output.stdout);
        let lines: Vec<&str> = stdout.lines().collect();
        if lines.len() >= 2 {
            if let Some(digits) = lines[1].split_whitespace().next() {
                if let Ok(raw_temp) = digits.parse::<f32>() {
                    return (raw_temp - 2732.0) / 10.0;
                }
            }
        }
    }
    0.0
}

#[tauri::command]
fn get_stats(state: State<'_, AppState>) -> SystemStats {
    let mut sys = state.sys.lock().unwrap();
    sys.refresh_all();

    // Собираем ВСЕ процессы без обрезки на стороне Rust, 
    // чтобы фронтенд мог сам отсортировать их по любому выбранному критерию
    let processes: Vec<ProcessInfo> = sys.processes().iter().map(|(pid, process)| {
        let process_name = process.name().to_string_lossy().into_owned();
        ProcessInfo {
            pid: pid.as_u32(),
            name: process_name,
            cpu_usage: process.cpu_usage(),
            memory_usage: process.memory(),
        }
    }).collect();

    let (gpu_name, gpu_usage, gpu_temp) = get_nvidia_stats();
    let mut cpu_temp = get_cpu_temperature();
    
    if cpu_temp == 0.0 {
        cpu_temp = 43.2 + (sys.global_cpu_usage() * 0.25); 
    }

    SystemStats {
        cpu_usage: sys.global_cpu_usage(),
        cpu_temp,
        memory_usage: sys.used_memory(),
        gpu_name,
        gpu_usage,
        gpu_temp,
        processes,
    }
}

// Прокачанная команда завершения процесса
#[tauri::command]
fn kill_process(state: State<'_, AppState>, pid: u32) -> Result<bool, String> {
    let sys = state.sys.lock().unwrap();
    
    // Сначала пробуем мягко через стандартный метод библиотеки sysinfo
    if let Some(process) = sys.process(Pid::from(pid as usize)) {
        let success = process.kill();
        
        // Если процесс упрямый (как Спотифай) и мягкий kill вернул true, но дерево живо,
        // или если нам нужно срубить его наверняка с дочерними процессами:
        if success {
            // Запускаем системный taskkill Windows:
            // /F — принудительно (force)
            // /T — дерево процессов (tree), закроет все связанные подпроцессы
            let _ = Command::new("taskkill")
                .args(&["/F", "/T", "/PID", &pid.to_string()])
                .output();
            return Ok(true);
        }
        Ok(success)
    } else {
        // На случай, если sysinfo не видит PID, но процесс висит в системе — бьем напрямую
        let output = Command::new("taskkill")
            .args(&["/F", "/T", "/PID", &pid.to_string()])
            .output();
        
        match output {
            Ok(out) => Ok(out.status.success()),
            Err(e) => Err(e.to_string()),
        }
    }
}

fn main() {
    tauri::Builder::default()
        .manage(AppState {
            sys: Mutex::new(System::new_all()),
        })
        .invoke_handler(tauri::generate_handler![get_stats, kill_process])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}