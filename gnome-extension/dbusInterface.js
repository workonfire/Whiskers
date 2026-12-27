export const BUS_NAME = 'eu.wzium.Whiskers.GnomeHelper';
export const OBJECT_PATH = '/eu/wzium/Whiskers/GnomeHelper';
export const HELPER_VERSION = 'whiskers-gnome-helper-5';
export const STATE_EMIT_INTERVAL_MS = 16;

export const DBUS_IFACE_XML = `
<node>
  <interface name="eu.wzium.Whiskers.GnomeHelper">
    <method name="Ping">
      <arg type="s" direction="out" name="version"/>
    </method>
    <method name="RegisterWindow">
      <arg type="s" direction="in" name="app_id"/>
      <arg type="s" direction="in" name="title"/>
      <arg type="b" direction="out" name="ok"/>
    </method>
    <method name="MoveWindow">
      <arg type="i" direction="in" name="x"/>
      <arg type="i" direction="in" name="y"/>
      <arg type="b" direction="out" name="ok"/>
    </method>
    <method name="FindPerchWindowAt">
      <arg type="i" direction="in" name="x"/>
      <arg type="i" direction="in" name="y"/>
      <arg type="i" direction="in" name="pet_width"/>
      <arg type="i" direction="in" name="pet_height"/>
      <arg type="b" direction="out" name="found"/>
      <arg type="i" direction="out" name="win_x"/>
      <arg type="i" direction="out" name="win_y"/>
      <arg type="i" direction="out" name="win_width"/>
      <arg type="i" direction="out" name="win_height"/>
    </method>
    <method name="SetWindowAnchor">
      <arg type="b" direction="in" name="enabled"/>
      <arg type="i" direction="in" name="offset_x"/>
      <arg type="i" direction="in" name="offset_y"/>
      <arg type="i" direction="in" name="pet_width"/>
      <arg type="i" direction="in" name="pet_height"/>
      <arg type="i" direction="in" name="target_x"/>
      <arg type="i" direction="in" name="target_y"/>
      <arg type="i" direction="in" name="target_width"/>
      <arg type="i" direction="in" name="target_height"/>
      <arg type="b" direction="out" name="ok"/>
    </method>
    <method name="GetWorkArea">
      <arg type="i" direction="out" name="x"/>
      <arg type="i" direction="out" name="y"/>
      <arg type="i" direction="out" name="width"/>
      <arg type="i" direction="out" name="height"/>
    </method>
    <method name="GetMonitors">
      <arg type="a(ssiiiib)" direction="out" name="monitors"/>
    </method>
    <method name="GetCursorPosition">
      <arg type="i" direction="out" name="x"/>
      <arg type="i" direction="out" name="y"/>
    </method>
    <method name="SetLaserOverlay">
      <arg type="b" direction="in" name="visible"/>
      <arg type="i" direction="in" name="x"/>
      <arg type="i" direction="in" name="y"/>
      <arg type="b" direction="out" name="ok"/>
    </method>
    <method name="GetActiveWindowRect">
      <arg type="b" direction="out" name="found"/>
      <arg type="i" direction="out" name="x"/>
      <arg type="i" direction="out" name="y"/>
      <arg type="i" direction="out" name="width"/>
      <arg type="i" direction="out" name="height"/>
    </method>
    <method name="IsFullscreenActive">
      <arg type="b" direction="out" name="fullscreen"/>
    </method>
    <method name="GetDesktopState">
      <arg type="b" direction="out" name="fullscreen"/>
      <arg type="b" direction="out" name="found"/>
      <arg type="i" direction="out" name="x"/>
      <arg type="i" direction="out" name="y"/>
      <arg type="i" direction="out" name="width"/>
      <arg type="i" direction="out" name="height"/>
    </method>
    <signal name="DesktopStateChanged">
      <arg type="b" name="fullscreen"/>
      <arg type="b" name="found"/>
      <arg type="i" name="x"/>
      <arg type="i" name="y"/>
      <arg type="i" name="width"/>
      <arg type="i" name="height"/>
    </signal>
  </interface>
</node>`;
