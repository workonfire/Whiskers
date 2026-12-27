import Meta from 'gi://Meta';

import { getWorkAreaForWindow } from './monitors.js';

export class WindowTracker {
    constructor({ onEmitState, onScheduleStateEmit, onFocusGeometryChanged, onFocusChanged }) {
        this._targetAppId = 'eu.wzium.Whiskers.Pet';
        this._targetTitle = 'whiskers-pet';
        this._petWindow = null;
        this._focusedWindow = null;
        this._focusedWindowSignalIds = [];
        this._candidateWindow = null;

        this._onEmitState = onEmitState;
        this._onScheduleStateEmit = onScheduleStateEmit;
        this._onFocusGeometryChanged = onFocusGeometryChanged;
        this._onFocusChanged = onFocusChanged;
    }

    get focusedWindow() {
        return this._focusedWindow;
    }

    get candidateWindow() {
        return this._candidateWindow;
    }

    registerWindow(appId, title) {
        if (appId) this._targetAppId = appId;
        if (title) this._targetTitle = title;

        const win = this.findPetWindow();
        if (!win) {
            return false;
        }
        this.attachPetWindow(win);
        return true;
    }

    matchesPetWindow(win) {
        if (!win) return false;
        const wmClass = win.get_wm_class() || '';
        const wmInstance = win.get_wm_class_instance() || '';
        const title = win.get_title() || '';
        return (
            wmClass === this._targetAppId ||
            wmInstance === this._targetAppId ||
            title === this._targetTitle
        );
    }

    findPetWindow() {
        for (const actor of global.get_window_actors()) {
            const win = actor.get_meta_window();
            if (this.matchesPetWindow(win)) {
                return win;
            }
        }
        return null;
    }

    ensurePetWindow() {
        if (this._petWindow) {
            try {
                // Verify the Meta.Window is still alive and managed.
                if (this._petWindow.get_compositor_private()) {
                    return this._petWindow;
                }
            } catch (_e) {
                this._petWindow = null;
            }
        }
        const found = this.findPetWindow();
        if (found) {
            this.attachPetWindow(found);
        }
        return this._petWindow;
    }

    attachPetWindow(win) {
        this._petWindow = win;
        win.make_above();
        win.stick();
    }

    isWindowTrackable(win) {
        if (!win || win === this._petWindow || this.matchesPetWindow(win)) {
            return false;
        }
        try {
            if (!win.get_compositor_private()) {
                return false;
            }
            if (win.minimized) {
                return false;
            }
            return true;
        } catch (_e) {
            return false;
        }
    }

    isWindowOnActiveWorkspace(win) {
        if (!win) {
            return false;
        }
        try {
            if (win.is_on_all_workspaces()) {
                return true;
            }
            const activeWs = global.workspace_manager.get_active_workspace();
            return !activeWs || win.located_on_workspace(activeWs);
        } catch (_e) {
            return false;
        }
    }

    isAnyFullscreenActive() {
        const focused = global.display.get_focus_window();
        if (focused && focused !== this._petWindow && !this.matchesPetWindow(focused)) {
            if (focused.is_fullscreen()) {
                return true;
            }
        }
        if (this.isWindowTrackable(this._focusedWindow) && this._focusedWindow.is_fullscreen()) {
            return true;
        }
        return false;
    }

    getFocusedDesktopWindow() {
        const focused = global.display.get_focus_window();
        if (focused && (focused === this._petWindow || this.matchesPetWindow(focused))) {
            // Clicking the pet itself (e.g. right-click quick menu) should not drop the
            // underlying desktop window the pet was perched on.
            return this.isWindowTrackable(this._focusedWindow) ? this._focusedWindow : null;
        }
        if (this.isWindowTrackable(focused)) {
            return focused;
        }
        return null;
    }

    findPerchWindowAt(x, y, petWidth, petHeight) {
        const petH = Math.max(1, petHeight);
        const aboveMargin = Math.max(32, Math.min(72, petH * 0.30));
        const belowMargin = Math.max(44, Math.min(96, petH * 0.42));
        const actors = global.get_window_actors();

        let fallbackBelow = null;
        let fallbackBelowDist = Infinity;

        // Walk front-to-back so the topmost visible window wins.
        for (let i = actors.length - 1; i >= 0; i--) {
            const win = actors[i].get_meta_window();
            if (
                !this.isWindowTrackable(win) ||
                !this.isWindowOnActiveWorkspace(win) ||
                win.get_window_type() !== Meta.WindowType.NORMAL ||
                win.is_fullscreen()
            ) {
                continue;
            }
            const rect = win.get_frame_rect();
            if (rect.width < 180 || rect.height < 120) {
                continue;
            }
            const area = getWorkAreaForWindow(win);
            if (rect.y - area.y < petH * 0.45 || rect.y >= area.y + area.height - 40) {
                continue;
            }
            if (x < rect.x + 16 || x > rect.x + rect.width - 16) {
                continue;
            }

            // Direct top-edge / titlebar latch band.
            if (y >= rect.y - aboveMargin && y <= rect.y + belowMargin) {
                this._candidateWindow = win;
                return [true, rect.x, rect.y, rect.width, rect.height];
            }

            // Secondary match: closest perchable window below the pet for drop-landing.
            if (rect.y >= y - 16) {
                const dist = rect.y - y;
                if (dist < fallbackBelowDist) {
                    fallbackBelowDist = dist;
                    fallbackBelow = { win, rect };
                }
            }
        }

        if (fallbackBelow) {
            this._candidateWindow = fallbackBelow.win;
            const r = fallbackBelow.rect;
            return [true, r.x, r.y, r.width, r.height];
        }

        this._candidateWindow = null;
        const tracked = this.getFocusedDesktopWindow();
        if (
            tracked &&
            tracked.get_window_type() === Meta.WindowType.NORMAL &&
            !tracked.is_fullscreen() &&
            this.isWindowOnActiveWorkspace(tracked)
        ) {
            const r = tracked.get_frame_rect();
            return [true, r.x, r.y, r.width, r.height];
        }
        return [false, 0, 0, 0, 0];
    }

    onFocusWindowChanged() {
        const focused = global.display.get_focus_window();
        if (focused && (focused === this._petWindow || this.matchesPetWindow(focused))) {
            // Preserve the previously tracked desktop window while the pet window has focus.
            if (!this.isWindowTrackable(this._focusedWindow)) {
                this.disconnectFocusedWindow();
                this._onEmitState(false);
            }
            return;
        }

        this._onFocusChanged(focused);

        this.disconnectFocusedWindow();
        if (this.isWindowTrackable(focused)) {
            this._focusedWindow = focused;
            this._focusedWindowSignalIds = [
                focused.connect('position-changed', () => this._handleFocusedGeometryChanged()),
                focused.connect('size-changed', () => this._handleFocusedGeometryChanged()),
                focused.connect('notify::fullscreen', () => this._onEmitState(false)),
                focused.connect('notify::minimized', () => this._onEmitState(false)),
                focused.connect('unmanaged', () => {
                    this.disconnectFocusedWindow();
                    this._onEmitState(false);
                }),
            ];
        }
        this._onEmitState(false);
    }

    _handleFocusedGeometryChanged() {
        if (this._onFocusGeometryChanged(this._focusedWindow)) {
            return;
        }
        this._onScheduleStateEmit();
    }

    disconnectFocusedWindow() {
        if (this._focusedWindow) {
            for (const id of this._focusedWindowSignalIds) {
                try {
                    this._focusedWindow.disconnect(id);
                } catch (_e) {
                    // Window may already be disposed.
                }
            }
        }
        this._focusedWindow = null;
        this._focusedWindowSignalIds = [];
    }

    dispose() {
        this.disconnectFocusedWindow();
        this._petWindow = null;
        this._candidateWindow = null;
    }
}
