import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Meta from 'gi://Meta';
import { Extension } from 'resource:///org/gnome/shell/extensions/extension.js';

import { AnchorManager } from './anchorManager.js';
import {
    BUS_NAME,
    DBUS_IFACE_XML,
    HELPER_VERSION,
    OBJECT_PATH,
    STATE_EMIT_INTERVAL_MS,
} from './dbusInterface.js';
import { LaserOverlay } from './laserOverlay.js';
import { getMonitors, getPrimaryWorkArea } from './monitors.js';
import { WindowTracker } from './windowTracker.js';

export default class WhiskersHelperExtension extends Extension {
    enable() {
        this._emitTimeoutId = 0;
        this._lastEmitTimeUs = 0;
        this._lastEmittedState = null;
        this._dbusImpl = null;
        this._busOwnerId = 0;
        this._suppressFocusedOnce = false;

        this._laserOverlay = new LaserOverlay();
        this._tracker = new WindowTracker({
            onEmitState: force => this._emitDesktopState(force),
            onScheduleStateEmit: () => this._scheduleDesktopStateEmit(),
            onFocusGeometryChanged: focused => {
                if (this._anchor.enabled && this._anchor.window !== focused) {
                    this._checkAnchoredOcclusion();
                    return true;
                }
                return false;
            },
            onFocusChanged: focused => {
                if (this._anchor.enabled && focused !== this._anchor.window) {
                    this._checkAnchoredOcclusion();
                }
            },
        });
        this._anchor = new AnchorManager({
            tracker: this._tracker,
            onEmitState: force => this._emitDesktopState(force),
            onScheduleStateEmit: () => this._scheduleDesktopStateEmit(),
        });

        this._windowCreatedId = global.display.connect('window-created', (_display, win) => {
            if (this._tracker.matchesPetWindow(win)) {
                this._tracker.attachPetWindow(win);
            }
        });
        this._focusWindowChangedId = global.display.connect('notify::focus-window', () => {
            this._tracker.onFocusWindowChanged();
        });
        this._fullscreenChangedId = global.display.connect('in-fullscreen-changed', () => {
            this._emitDesktopState(false);
        });
        this._restackedId = global.display.connect('restacked', () => {
            this._checkAnchoredOcclusion();
        });
        this._workspaceChangedId = global.workspace_manager.connect(
            'active-workspace-changed',
            () => {
                this._anchor.handleWorkspaceChanged();
                this._emitDesktopState(false);
            },
        );

        this._dbusImpl = Gio.DBusExportedObject.wrapJSObject(DBUS_IFACE_XML, this);
        this._dbusImpl.export(Gio.DBus.session, OBJECT_PATH);

        this._busOwnerId = Gio.DBus.own_name(
            Gio.BusType.SESSION,
            BUS_NAME,
            Gio.BusNameOwnerFlags.NONE,
            null,
            null,
            null,
        );

        this._tracker.onFocusWindowChanged();
    }

    disable() {
        if (this._emitTimeoutId) {
            GLib.Source.remove(this._emitTimeoutId);
            this._emitTimeoutId = 0;
        }
        this._anchor?.clear();
        this._laserOverlay?.destroy();
        this._tracker?.dispose();
        if (this._workspaceChangedId) {
            global.workspace_manager.disconnect(this._workspaceChangedId);
            this._workspaceChangedId = 0;
        }
        if (this._focusWindowChangedId) {
            global.display.disconnect(this._focusWindowChangedId);
            this._focusWindowChangedId = 0;
        }
        if (this._fullscreenChangedId) {
            global.display.disconnect(this._fullscreenChangedId);
            this._fullscreenChangedId = 0;
        }
        if (this._restackedId) {
            global.display.disconnect(this._restackedId);
            this._restackedId = 0;
        }
        if (this._windowCreatedId) {
            global.display.disconnect(this._windowCreatedId);
            this._windowCreatedId = 0;
        }
        if (this._dbusImpl) {
            this._dbusImpl.unexport();
            this._dbusImpl = null;
        }
        if (this._busOwnerId) {
            Gio.DBus.unown_name(this._busOwnerId);
            this._busOwnerId = 0;
        }
        this._anchor = null;
        this._laserOverlay = null;
        this._tracker = null;
        this._lastEmittedState = null;
    }

    Ping() {
        return HELPER_VERSION;
    }

    SetLaserOverlay(visible, x, y) {
        return this._laserOverlay.setPosition(visible, x, y);
    }

    RegisterWindow(appId, title) {
        return this._tracker.registerWindow(appId, title);
    }

    MoveWindow(x, y) {
        const win = this._tracker.ensurePetWindow();
        if (!win) {
            return false;
        }
        // While compositor-synchronized anchoring is active, avoid snapping the pet back
        // to an older coordinate arriving over D-Bus from the previous frame.
        if (this._anchor.isActiveValid()) {
            return true;
        }
        if (!win.is_above()) {
            win.make_above();
        }
        if (!win.is_on_all_workspaces()) {
            win.stick();
        }
        win.move_frame(false, x, y);
        return true;
    }

    FindPerchWindowAt(x, y, petWidth, petHeight) {
        return this._tracker.findPerchWindowAt(x, y, petWidth, petHeight);
    }

    SetWindowAnchor(
        enabled,
        offsetX,
        offsetY,
        petWidth,
        petHeight,
        targetX,
        targetY,
        targetWidth,
        targetHeight,
    ) {
        return this._anchor.setAnchor(
            enabled,
            offsetX,
            offsetY,
            petWidth,
            petHeight,
            targetX,
            targetY,
            targetWidth,
            targetHeight,
            () => this._getTrackedDesktopWindow(),
        );
    }

    GetWorkArea() {
        const area = getPrimaryWorkArea();
        return [area.x, area.y, area.width, area.height];
    }

    GetMonitors() {
        return getMonitors();
    }

    GetCursorPosition() {
        const [x, y] = global.get_pointer();
        return [Math.round(x), Math.round(y)];
    }

    GetActiveWindowRect() {
        const win = this._getTrackedDesktopWindow();
        if (!win || win.get_window_type() !== Meta.WindowType.NORMAL) {
            return [false, 0, 0, 0, 0];
        }
        const rect = win.get_frame_rect();
        return [true, rect.x, rect.y, rect.width, rect.height];
    }

    IsFullscreenActive() {
        return this._tracker.isAnyFullscreenActive();
    }

    GetDesktopState() {
        return this._computeDesktopState();
    }

    _getTrackedDesktopWindow() {
        if (this._anchor.isActiveValid()) {
            return this._anchor.window;
        }
        return this._tracker.getFocusedDesktopWindow();
    }

    _checkAnchoredOcclusion() {
        if (!this._anchor.isOccluded()) {
            return false;
        }
        this._anchor.clear();
        this._suppressFocusedOnce = true;
        this._emitDesktopState(false);
        return true;
    }

    _computeDesktopState() {
        const fullscreen = this._tracker.isAnyFullscreenActive();
        if (this._suppressFocusedOnce) {
            this._suppressFocusedOnce = false;
            return [fullscreen, false, 0, 0, 0, 0];
        }
        if (this._anchor.isOccluded()) {
            this._anchor.clear();
            return [fullscreen, false, 0, 0, 0, 0];
        }
        const win = this._getTrackedDesktopWindow();
        if (!win) {
            return [fullscreen, false, 0, 0, 0, 0];
        }
        if (
            win.get_window_type() !== Meta.WindowType.NORMAL ||
            !this._tracker.isWindowOnActiveWorkspace(win)
        ) {
            return [fullscreen, false, 0, 0, 0, 0];
        }
        const rect = win.get_frame_rect();
        return [fullscreen, true, rect.x, rect.y, rect.width, rect.height];
    }

    _scheduleDesktopStateEmit() {
        const nowUs = GLib.get_monotonic_time();
        const elapsedMs = (nowUs - this._lastEmitTimeUs) / 1000;
        if (!this._emitTimeoutId && elapsedMs >= STATE_EMIT_INTERVAL_MS) {
            this._emitDesktopState(false);
            return;
        }
        if (this._emitTimeoutId) {
            return;
        }
        const delayMs = Math.max(1, Math.ceil(STATE_EMIT_INTERVAL_MS - elapsedMs));
        this._emitTimeoutId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, delayMs, () => {
            this._emitTimeoutId = 0;
            this._emitDesktopState(false);
            return GLib.SOURCE_REMOVE;
        });
    }

    _emitDesktopState(force) {
        if (!this._dbusImpl) {
            return;
        }
        const state = this._computeDesktopState();
        if (
            !force &&
            this._lastEmittedState &&
            state.length === this._lastEmittedState.length &&
            state.every((v, i) => v === this._lastEmittedState[i])
        ) {
            return;
        }
        this._lastEmittedState = state;
        this._lastEmitTimeUs = GLib.get_monotonic_time();
        this._dbusImpl.emit_signal(
            'DesktopStateChanged',
            new GLib.Variant('(bbiiii)', state),
        );
    }
}
