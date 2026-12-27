import St from 'gi://St';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

const LASER_DOT_SIZE = 20;

export class LaserOverlay {
    constructor() {
        this._actor = null;
    }

    setPosition(visible, x, y) {
        if (!visible) {
            this.destroy();
            return true;
        }
        const half = Math.floor(LASER_DOT_SIZE / 2);
        if (!this._actor) {
            this._actor = new St.Widget({
                reactive: false,
                can_focus: false,
                width: LASER_DOT_SIZE,
                height: LASER_DOT_SIZE,
                style:
                    'background-color: rgba(255, 48, 72, 0.95); ' +
                    'border-radius: 999px; ' +
                    'border: 2px solid rgba(255, 196, 204, 0.95); ' +
                    'box-shadow: 0 0 10px 3px rgba(255, 36, 64, 0.75);',
            });
            Main.layoutManager.uiGroup.add_child(this._actor);
        }
        this._actor.set_position(x - half, y - half);
        this._actor.show();
        Main.layoutManager.uiGroup.set_child_above_sibling(this._actor, null);
        return true;
    }

    destroy() {
        if (this._actor) {
            this._actor.destroy();
            this._actor = null;
        }
    }
}
