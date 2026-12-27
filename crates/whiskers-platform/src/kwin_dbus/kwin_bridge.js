(function () {
    var SERVICE = "__BUS_NAME__";
    var PATH = "__OBJECT_PATH__";
    var IFACE = "__IFACE_NAME__";
    var PET_APP_ID = "__PET_APP_ID__";
    var PET_TITLE = "__PET_TITLE__";
    var MIN_MOVE_INTERVAL_MS = 14;

    var tracked = {};
    var lastEmitMs = 0;
    var lastPayload = "";

    function safeConnect(sig, fn) {
        try {
            if (sig && typeof sig.connect === "function") {
                sig.connect(fn);
            }
        } catch (_e) {}
    }

    function getWindows() {
        try {
            if (workspace.stackingOrder) return workspace.stackingOrder;
        } catch (_e) {}
        try {
            if (typeof workspace.windowList === "function") return workspace.windowList();
        } catch (_e) {}
        try {
            if (typeof workspace.clientList === "function") return workspace.clientList();
        } catch (_e) {}
        return [];
    }

    function getActiveWindow() {
        try {
            if (workspace.activeWindow !== undefined) return workspace.activeWindow;
            return workspace.activeClient;
        } catch (_e) {
            return null;
        }
    }

    function getWindowId(w) {
        try {
            if (w.internalId !== undefined && w.internalId !== null) {
                return String(w.internalId).replace(/[\t\r\n]/g, "");
            }
            if (w.windowId !== undefined && w.windowId !== null) {
                return String(w.windowId);
            }
        } catch (_e) {}
        return "";
    }

    function isOwnPet(w) {
        try {
            var cls = String(w.resourceClass || "");
            var name = String(w.resourceName || "");
            var cap = String(w.caption || "");
            return (
                cls === PET_APP_ID ||
                name === PET_APP_ID ||
                name === PET_TITLE ||
                cap === PET_TITLE
            );
        } catch (_e) {
            return false;
        }
    }

    function isOnCurrentDesktop(w) {
        try {
            if (w.onAllDesktops) return true;
            var cur = workspace.currentDesktop;
            if (w.desktops !== undefined && w.desktops !== null) {
                if (w.desktops.length === 0) return true;
                for (var i = 0; i < w.desktops.length; i++) {
                    var d = w.desktops[i];
                    if (d === cur || (d && cur && d.id !== undefined && d.id === cur.id)) {
                        return true;
                    }
                }
                return false;
            }
            if (w.desktop !== undefined && typeof cur === "number") {
                return w.desktop === -1 || w.desktop === cur;
            }
        } catch (_e) {}
        return true;
    }

    function isOnCurrentActivity(w) {
        try {
            var curAct = workspace.currentActivity;
            if (!curAct || !w.activities || w.activities.length === 0) return true;
            for (var i = 0; i < w.activities.length; i++) {
                if (w.activities[i] === curAct) return true;
            }
            return false;
        } catch (_e) {
            return true;
        }
    }

    function isTrackable(w) {
        if (!w || isOwnPet(w)) return false;
        try {
            if (w.deleted || w.hidden || w.minimized) return false;
            if (!w.normalWindow || w.specialWindow) return false;
            if (!isOnCurrentDesktop(w) || !isOnCurrentActivity(w)) return false;
            var g = w.frameGeometry;
            if (!g || g.width <= 0 || g.height <= 0) return false;
            return true;
        } catch (_e) {
            return false;
        }
    }

    function emitState(force) {
        var now = Date.now();
        if (!force && (now - lastEmitMs) < MIN_MOVE_INTERVAL_MS) {
            return;
        }
        var list = getWindows();
        var active = getActiveWindow();
        var activeId = active ? getWindowId(active) : "";
        var lines = [];

        // Walk back-to-front in reverse so topmost visible window comes first.
        for (var i = list.length - 1; i >= 0; i--) {
            var w = list[i];
            if (!isTrackable(w)) continue;
            var id = getWindowId(w);
            if (!id) continue;
            var g = w.frameGeometry;
            var isAct = (w === active || (activeId && id === activeId)) ? "1" : "0";
            var isFs = w.fullScreen ? "1" : "0";
            lines.push(
                "W\t" +
                id + "\t" +
                isAct + "\t" +
                isFs + "\t" +
                Math.round(g.x) + "\t" +
                Math.round(g.y) + "\t" +
                Math.round(g.width) + "\t" +
                Math.round(g.height)
            );
        }

        var payload = lines.join("\n");
        if (!force && payload === lastPayload) {
            return;
        }
        lastPayload = payload;
        lastEmitMs = now;
        try {
            callDBus(SERVICE, PATH, IFACE, "UpdateState", payload);
        } catch (_e) {}
    }

    function watchWindow(w) {
        if (!w || isOwnPet(w)) return;
        var id = getWindowId(w);
        if (!id || tracked[id]) return;
        tracked[id] = true;

        safeConnect(w.frameGeometryChanged, function () {
            var moving = false;
            try {
                moving = Boolean(w.move || w.resize);
            } catch (_e) {}
            emitState(!moving);
        });
        safeConnect(w.interactiveMoveResizeStepped, function () { emitState(false); });
        safeConnect(w.interactiveMoveResizeFinished, function () { emitState(true); });
        safeConnect(w.clientStepUserMovedResized, function () { emitState(false); });
        safeConnect(w.clientFinishUserMovedResized, function () { emitState(true); });
        safeConnect(w.moveResizedChanged, function () { emitState(true); });
        safeConnect(w.minimizedChanged, function () { emitState(true); });
        safeConnect(w.fullScreenChanged, function () { emitState(true); });
        safeConnect(w.desktopsChanged, function () { emitState(true); });
        safeConnect(w.desktopChanged, function () { emitState(true); });
        safeConnect(w.activitiesChanged, function () { emitState(true); });
        safeConnect(w.closed, function () {
            delete tracked[id];
            emitState(true);
        });
    }

    var initial = getWindows();
    for (var i = 0; i < initial.length; i++) {
        watchWindow(initial[i]);
    }

    safeConnect(workspace.windowAdded, function (w) { watchWindow(w); emitState(true); });
    safeConnect(workspace.clientAdded, function (w) { watchWindow(w); emitState(true); });
    safeConnect(workspace.windowRemoved, function (w) {
        var id = getWindowId(w);
        if (id) delete tracked[id];
        emitState(true);
    });
    safeConnect(workspace.clientRemoved, function (w) {
        var id = getWindowId(w);
        if (id) delete tracked[id];
        emitState(true);
    });
    safeConnect(workspace.windowActivated, function (w) { watchWindow(w); emitState(true); });
    safeConnect(workspace.clientActivated, function (w) { watchWindow(w); emitState(true); });
    safeConnect(workspace.stackingOrderChanged, function () { emitState(true); });
    safeConnect(workspace.currentDesktopChanged, function () { emitState(true); });
    safeConnect(workspace.currentActivityChanged, function () { emitState(true); });

    var lastCursorMs = 0;
    var lastCursorX = -999999;
    var lastCursorY = -999999;
    function emitCursor(force) {
        try {
            var pos = workspace.cursorPos;
            if (!pos) return;
            var cx = Math.round(pos.x);
            var cy = Math.round(pos.y);
            var now = Date.now();
            if (!force && (cx === lastCursorX && cy === lastCursorY)) return;
            if (!force && (now - lastCursorMs) < 16) return;
            lastCursorX = cx;
            lastCursorY = cy;
            lastCursorMs = now;
            callDBus(SERVICE, PATH, IFACE, "UpdateCursor", cx, cy);
        } catch (_e) {}
    }
    safeConnect(workspace.cursorPosChanged, function () { emitCursor(false); });

    emitState(true);
    emitCursor(true);
})();
