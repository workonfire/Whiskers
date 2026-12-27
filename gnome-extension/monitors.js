import * as Main from 'resource:///org/gnome/shell/ui/main.js';

export function getPrimaryWorkArea() {
    const monitorIndex = Main.layoutManager.primaryIndex;
    return Main.layoutManager.getWorkAreaForMonitor(monitorIndex);
}

export function getWorkAreaForWindow(win) {
    try {
        const monIdx = win.get_monitor();
        if (monIdx >= 0 && monIdx < (Main.layoutManager.monitors?.length || 0)) {
            return Main.layoutManager.getWorkAreaForMonitor(monIdx);
        }
    } catch (_e) {
        // Fall back to primary monitor work area.
    }
    return getPrimaryWorkArea();
}

export function getMonitors() {
    const monitors = Main.layoutManager.monitors || [];
    const primaryIndex = Main.layoutManager.primaryIndex;
    const result = [];
    for (let i = 0; i < monitors.length; i++) {
        const area = Main.layoutManager.getWorkAreaForMonitor(i);
        if (!area || area.width <= 0 || area.height <= 0) {
            continue;
        }
        let connector = '';
        try {
            const monitorManager = global.backend?.get_monitor_manager?.();
            if (
                monitorManager &&
                typeof monitorManager.get_connector_from_index === 'function'
            ) {
                connector = monitorManager.get_connector_from_index(i) || '';
            }
        } catch (_e) {
            // Fallback to index-based monitor identifier if API differs.
        }
        const id = connector || `monitor-${i + 1}`;
        const name = connector
            ? `${connector} (${area.width}×${area.height})`
            : `Monitor ${i + 1} (${area.width}×${area.height})`;
        result.push([id, name, area.x, area.y, area.width, area.height, i === primaryIndex]);
    }
    return result;
}
