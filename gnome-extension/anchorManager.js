import Meta from 'gi://Meta';

import { getWorkAreaForWindow } from './monitors.js';

export class AnchorManager {
    constructor({ tracker, onEmitState, onScheduleStateEmit }) {
        this._tracker = tracker;
        this._onEmitState = onEmitState;
        this._onScheduleStateEmit = onScheduleStateEmit;
        this._anchoredWindow = null;
        this._anchoredWindowSignalIds = [];
        this._anchor = {
            enabled: false,
            offsetX: 0,
            offsetY: 0,
            petWidth: 0,
            petHeight: 0,
        };
    }

    get enabled() {
        return this._anchor.enabled;
    }

    get window() {
        return this._anchoredWindow;
    }

    isActiveValid() {
        return (
            this._anchor.enabled &&
            this._tracker.isWindowTrackable(this._anchoredWindow) &&
            this._tracker.isWindowOnActiveWorkspace(this._anchoredWindow)
        );
    }

    setAnchor(
        enabled,
        offsetX,
        offsetY,
        petWidth,
        petHeight,
        targetX,
        targetY,
        targetWidth,
        targetHeight,
        getTrackedDesktopWindow,
    ) {
        if (!enabled) {
            const wasEnabled = this._anchor.enabled;
            this.clear();
            if (wasEnabled) {
                this._onEmitState(false);
            }
            return true;
        }
        const pet = this._tracker.ensurePetWindow();
        if (!pet) {
            this.clear();
            return false;
        }
        // If already anchored to a valid window (e.g. pet running along its edge with yarn ball),
        // update the relative offset in place without re-probing target coordinates.
        if (this.isActiveValid()) {
            this._anchor.offsetX = offsetX;
            this._anchor.offsetY = offsetY;
            this._anchor.petWidth = Math.max(1, petWidth);
            this._anchor.petHeight = Math.max(1, petHeight);
            this.syncPetPosition();
            return true;
        }
        const target = this._findTargetWindow(
            targetX,
            targetY,
            targetWidth,
            targetHeight,
            getTrackedDesktopWindow,
        );
        if (
            !target ||
            target.get_window_type() !== Meta.WindowType.NORMAL ||
            !this._tracker.isWindowOnActiveWorkspace(target)
        ) {
            this.clear();
            return false;
        }
        this._anchor = {
            enabled: true,
            offsetX,
            offsetY,
            petWidth: Math.max(1, petWidth),
            petHeight: Math.max(1, petHeight),
        };
        this._attachWindow(target);
        this.syncPetPosition();
        this._onEmitState(false);
        return true;
    }

    clear() {
        this._anchor.enabled = false;
        this._disconnectWindow();
    }

    handleWorkspaceChanged() {
        if (
            this._anchor.enabled &&
            !this._tracker.isWindowOnActiveWorkspace(this._anchoredWindow)
        ) {
            this.clear();
        }
    }

    isOccluded() {
        if (!this._anchor.enabled || !this._tracker.isWindowTrackable(this._anchoredWindow)) {
            return false;
        }
        const perchRect = this._anchoredWindow.get_frame_rect();
        if (perchRect.width <= 0 || perchRect.height <= 0) {
            return false;
        }

        const petW = Math.max(1, this._anchor.petWidth || 80);
        const margin = Math.min(
            Math.floor(petW / 3),
            Math.max(4, Math.min(14, Math.floor(petW / 6))),
        );
        const stripLeft = perchRect.x + this._anchor.offsetX + margin;
        const stripRight = Math.max(
            stripLeft + 1,
            perchRect.x + this._anchor.offsetX + petW - margin,
        );
        const stripTop = perchRect.y;
        const stripBottom = perchRect.y + 24;
        const perchArea = perchRect.width * perchRect.height;

        const actors = global.get_window_actors();
        let seenAnchored = false;
        for (let i = 0; i < actors.length; i++) {
            const win = actors[i].get_meta_window();
            if (win === this._anchoredWindow) {
                seenAnchored = true;
                continue;
            }
            if (!seenAnchored) {
                continue;
            }
            if (
                !this._tracker.isWindowTrackable(win) ||
                !this._tracker.isWindowOnActiveWorkspace(win) ||
                win.get_window_type() !== Meta.WindowType.NORMAL
            ) {
                continue;
            }
            const cov = win.get_frame_rect();
            if (cov.width <= 0 || cov.height <= 0) {
                continue;
            }
            const covRight = cov.x + cov.width;
            const covBottom = cov.y + cov.height;
            if (
                cov.x < stripRight &&
                covRight > stripLeft &&
                cov.y < stripBottom &&
                covBottom > stripTop
            ) {
                return true;
            }
            const ix0 = Math.max(perchRect.x, cov.x);
            const iy0 = Math.max(perchRect.y, cov.y);
            const ix1 = Math.min(perchRect.x + perchRect.width, covRight);
            const iy1 = Math.min(perchRect.y + perchRect.height, covBottom);
            if (ix1 > ix0 && iy1 > iy0) {
                const interArea = (ix1 - ix0) * (iy1 - iy0);
                if (interArea * 2 >= perchArea) {
                    return true;
                }
            }
        }
        return false;
    }

    syncPetPosition() {
        if (!this._anchor.enabled) {
            return false;
        }
        const target = this._anchoredWindow;
        const pet = this._tracker.ensurePetWindow();
        if (
            !pet ||
            !this._tracker.isWindowTrackable(target) ||
            !this._tracker.isWindowOnActiveWorkspace(target) ||
            target.is_fullscreen() ||
            target.get_window_type() !== Meta.WindowType.NORMAL
        ) {
            return false;
        }

        const rect = target.get_frame_rect();
        const area = getWorkAreaForWindow(target);
        const petW = this._anchor.petWidth;
        const petH = this._anchor.petHeight;
        const perchOff = petH + this._anchor.offsetY;

        if (rect.y - area.y < petH * 0.45) {
            return false;
        }
        if (rect.y + perchOff >= area.y + area.height - 40) {
            return false;
        }

        const minWinX = rect.x + 10;
        const maxWinX = rect.x + rect.width - petW - 10;
        const minWx = Math.max(minWinX, area.x);
        const maxWx = Math.min(maxWinX, Math.max(area.x, area.x + area.width - petW));
        if (maxWx < minWx) {
            return false;
        }

        if (maxWinX >= minWinX) {
            const clampedInWin = Math.max(
                minWinX,
                Math.min(maxWinX, rect.x + this._anchor.offsetX),
            );
            this._anchor.offsetX = Math.round(clampedInWin - rect.x);
        }

        const x = Math.round(Math.max(minWx, Math.min(maxWx, rect.x + this._anchor.offsetX)));
        const y = Math.round(Math.max(area.y, rect.y + this._anchor.offsetY));

        if (!pet.is_above()) {
            pet.make_above();
        }
        if (!pet.is_on_all_workspaces()) {
            pet.stick();
        }
        pet.move_frame(false, x, y);
        return true;
    }

    _attachWindow(win) {
        if (this._anchoredWindow === win) {
            return;
        }
        this._disconnectWindow();
        this._anchoredWindow = win;
        this._anchoredWindowSignalIds = [
            win.connect('position-changed', () => this._onGeometryChanged()),
            win.connect('size-changed', () => this._onGeometryChanged()),
            win.connect('notify::fullscreen', () => {
                if (win.is_fullscreen()) {
                    this.clear();
                }
                this._onEmitState(false);
            }),
            win.connect('notify::minimized', () => {
                if (win.minimized) {
                    this.clear();
                }
                this._onEmitState(false);
            }),
            win.connect('workspace-changed', () => {
                if (!this._tracker.isWindowOnActiveWorkspace(win)) {
                    this.clear();
                }
                this._onEmitState(false);
            }),
            win.connect('unmanaged', () => {
                this.clear();
                this._onEmitState(false);
            }),
        ];
    }

    _disconnectWindow() {
        if (this._anchoredWindow) {
            for (const id of this._anchoredWindowSignalIds) {
                try {
                    this._anchoredWindow.disconnect(id);
                } catch (_e) {
                    // Window may already be disposed.
                }
            }
        }
        this._anchoredWindow = null;
        this._anchoredWindowSignalIds = [];
    }

    _onGeometryChanged() {
        if (!this._anchor.enabled) {
            return;
        }
        const moved = this.syncPetPosition();
        if (!moved) {
            // Window lost headroom or became invalid; notify whiskers-pet immediately.
            this._onEmitState(false);
            return;
        }
        this._onScheduleStateEmit();
    }

    _rectMatches(win, tx, ty, tw, th) {
        if (
            !this._tracker.isWindowTrackable(win) ||
            !this._tracker.isWindowOnActiveWorkspace(win)
        ) {
            return false;
        }
        const r = win.get_frame_rect();
        return (
            Math.abs(r.x - tx) <= 4 &&
            Math.abs(r.y - ty) <= 4 &&
            Math.abs(r.width - tw) <= 4 &&
            Math.abs(r.height - th) <= 4
        );
    }

    _findTargetWindow(tx, ty, tw, th, getTrackedDesktopWindow) {
        if (tw > 0 && th > 0) {
            if (this._rectMatches(this._anchoredWindow, tx, ty, tw, th)) {
                return this._anchoredWindow;
            }
            if (this._rectMatches(this._tracker.candidateWindow, tx, ty, tw, th)) {
                return this._tracker.candidateWindow;
            }
            if (this._rectMatches(this._tracker.focusedWindow, tx, ty, tw, th)) {
                return this._tracker.focusedWindow;
            }
            const actors = global.get_window_actors();
            for (let i = actors.length - 1; i >= 0; i--) {
                const win = actors[i].get_meta_window();
                if (
                    win.get_window_type() === Meta.WindowType.NORMAL &&
                    this._rectMatches(win, tx, ty, tw, th)
                ) {
                    return win;
                }
            }
        }
        return getTrackedDesktopWindow();
    }
}
