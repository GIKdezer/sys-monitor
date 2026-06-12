const { invoke } = window.__TAURI__.core;

// Храним текущий режим сортировки. По умолчанию — по памяти (mem)
let currentSortField = "mem"; 

// Функция смены режима сортировки (вызывается при клике на заголовки таблицы)
window.changeSort = function(field) {
  currentSortField = field;
  
  // Быстро обновляем стрелочки-индикаторы в заголовках
  const fields = ['pid', 'name', 'cpu', 'mem'];
  fields.forEach(f => {
    const elem = document.getElementById(`sort-${f}`);
    if (elem) {
      elem.innerText = (f === field) ? "▼" : "";
    }
  });
  
  // Сразу триггерим обновление интерфейса, чтобы не ждать таймера
  updateStats();
}

window.killProcess = async function(pid, btn) {
  if (confirm(`Вы уверены, что хотите жестко завершить процесс с PID ${pid} и все его подпроцессы?`)) {
    try {
      const success = await invoke("kill_process", { pid: pid });
      if (success) {
        btn.closest('tr').remove();
      } else {
        alert("Не удалось завершить процесс.");
      }
    } catch (err) {
      alert(`Ошибка: ${err}`);
    }
  }
}

async function updateStats() {
  try {
    const stats = await invoke("get_stats"); 

    // 1. Отрисовка виджетов (CPU, GPU, ОЗУ)
    const cpuElem = document.getElementById("cpu-value");
    const cpuBar = document.getElementById("cpu-bar");
    const cpuTempElem = document.getElementById("cpu-temp");
    if (cpuElem) cpuElem.innerText = `${stats.cpu_usage.toFixed(1)}%`;
    if (cpuBar) cpuBar.style.width = `${stats.cpu_usage}%`;
    if (cpuTempElem) cpuTempElem.innerText = `${stats.cpu_temp.toFixed(0)}°C`;

    const gpuElem = document.getElementById("gpu-value");
    const gpuBar = document.getElementById("gpu-bar");
    const gpuTempElem = document.getElementById("gpu-temp");
    const gpuNameElem = document.getElementById("gpu-name");
    if (gpuElem) gpuElem.innerText = `${stats.gpu_usage.toFixed(1)}%`;
    if (gpuBar) gpuBar.style.width = `${stats.gpu_usage}%`;
    if (gpuTempElem) gpuTempElem.innerText = `${stats.gpu_temp.toFixed(0)}°C`;
    if (gpuNameElem) gpuNameElem.innerText = stats.gpu_name;

    const memElem = document.getElementById("mem-value");
    const memBar = document.getElementById("mem-bar");
    if (stats.memory_usage) {
      const usedMemGB = stats.memory_usage / (1024 * 1024 * 1024);
      if (memElem) memElem.innerText = `${usedMemGB.toFixed(2)} GB`;
      if (memBar) memBar.style.width = `${Math.min((usedMemGB / 16) * 100, 100)}%`;
    }

    // 2. Сортировка массива процессов на стороне фронтенда
    let processedList = [...stats.processes];
    
    processedList.sort((a, b) => {
      if (currentSortField === "cpu") {
        return b.cpu_usage - a.cpu_usage; // От большего к меньшему
      } else if (currentSortField === "mem") {
        return b.memory_usage - a.memory_usage; // От большего к меньшему
      } else if (currentSortField === "pid") {
        return a.pid - b.pid; // По возрастанию PID
      } else if (currentSortField === "name") {
        return a.name.localeCompare(b.name); // По алфавиту А-Я / A-Z
      }
      return 0;
    });

    // Берем топ-30 отсортированных результатов
    const topProcesses = processedList.slice(0, 30);

    // 3. Вывод таблицы
    const tbody = document.getElementById("process-table-body");
    if (tbody) {
      let rowsHtml = "";
      topProcesses.forEach(proc => {
        const memMB = (proc.memory_usage / (1024 * 1024)).toFixed(1);
        rowsHtml += `
          <tr>
            <td style="color: var(--text-muted); font-family: monospace;">${proc.pid}</td>
            <td style="font-weight: 500;">${proc.name}</td>
            <td style="color: ${proc.cpu_usage > 15 ? '#ff9f43' : 'var(--text)'};">${proc.cpu_usage.toFixed(1)}%</td>
            <td>${memMB} MB</td>
            <td>
              <button class="btn-kill" onclick="killProcess(${proc.pid}, this)">Завершить</button>
            </td>
          </tr>
        `;
      });
      tbody.innerHTML = rowsHtml;
    }

  } catch (error) {
    console.error("Ошибка обновления дашборда:", error);
  }
}

window.addEventListener("DOMContentLoaded", () => {
  updateStats();
  setInterval(updateStats, 2000);
});