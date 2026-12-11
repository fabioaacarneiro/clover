-- clover configuration file: ~/.config/clover/config.lua
--
-- This is a Lua script that must RETURN A TABLE. Anything you leave out uses the
-- built-in default, so you can delete every line you do not want to change.
-- Changes are applied when you save the file or press Mod4+Shift+c.
--
-- Colors: "#RRGGBB" or "#RRGGBBAA".
-- Key combinations: modifiers joined with "+": Mod4 (Super/Windows key), Mod1 (Alt),
-- Ctrl, Shift. "Mod" means general.mod. Keys use xkb names: Return, Tab, Left,
-- semicolon, F4, a, b, 1...
-- Set a key to false to remove a default binding.

local mod = "Mod4"

local keys_tiling = {
  ["Mod+Return"] = "exec $terminal",
  ["Mod+Shift+q"] = "kill",
  ["Mod+d"] = "start_menu",

  -- Focus and move (i3 defaults: j k l ; and the arrow keys).
  ["Mod+j"] = "focus left",
  ["Mod+k"] = "focus down",
  ["Mod+l"] = "focus up",
  ["Mod+semicolon"] = "focus right",
  ["Mod+Left"] = "focus left",
  ["Mod+Down"] = "focus down",
  ["Mod+Up"] = "focus up",
  ["Mod+Right"] = "focus right",
  ["Mod+Shift+j"] = "move left",
  ["Mod+Shift+k"] = "move down",
  ["Mod+Shift+l"] = "move up",
  ["Mod+Shift+semicolon"] = "move right",
  ["Mod+Shift+Left"] = "move left",
  ["Mod+Shift+Down"] = "move down",
  ["Mod+Shift+Up"] = "move up",
  ["Mod+Shift+Right"] = "move right",

  -- Containers.
  ["Mod+h"] = "split h",
  ["Mod+v"] = "split v",
  ["Mod+f"] = "fullscreen toggle",
  ["Mod+s"] = "layout stacking",
  ["Mod+w"] = "layout tabbed",
  ["Mod+e"] = "layout toggle split",
  ["Mod+Shift+space"] = "floating toggle",
  ["Mod+space"] = "focus mode_toggle",
  ["Mod+a"] = "focus parent",

  ["Mod+Shift+r"] = "restart",
  ["Mod+r"] = "mode resize",
}

-- Workspaces 1 to 10 (key 0 is workspace 10).
for n = 1, 10 do
  local key = tostring(n % 10)
  keys_tiling["Mod+" .. key] = "workspace number " .. n
  keys_tiling["Mod+Shift+" .. key] = "move container to workspace number " .. n
end

return {
  general = {
    -- Layout mode at startup: "float" (Windows 10 style) or "tiling" (i3 style).
    -- Switch at any time with Mod4+Shift+t.
    mode = "float",
    -- Main modifier, used as "Mod" in key bindings.
    mod = mod,
    -- Terminal used by "$terminal" ("auto" picks the first one installed,
    -- clover-terminal first; its own settings are in terminal.lua).
    terminal = "auto",
    file_manager = "clover-files",
    -- Run X11 apps through xwayland-satellite (when it is installed).
    xwayland = true,
    -- Paste the selected text with the middle mouse button (the Linux "primary
    -- selection"). Turning it off applies to other apps after restarting clover.
    primary_selection = true,
    -- Let apps capture the screen (grim, OBS, screen sharing in the browser).
    -- The clover print keys always work.
    screen_capture = true,
  },

  theme = {
    font = "sans-serif",
    -- Icon theme for apps, folders and files. "Win11-dark" is installed by
    -- tools/install.sh; others: "Adwaita", "breeze"... Empty: only "hicolor".
    icon_theme = "Win11-dark",
    font_size = 12,
    title_height = 30,
    button_width = 46,
    border_width = 1,
    -- Invisible band around windows where you can grab to resize.
    resize_margin = 6,
    colors = {
      accent = "#0078D7",
      desktop = "#0063B1",
      titlebar_active = "#000000",
      titlebar_inactive = "#2B2B2B",
      title_text_active = "#FFFFFF",
      title_text_inactive = "#999999",
      button_hover = "#1A1A1A",
      button_pressed = "#333333",
      close_hover = "#E81123",
      close_pressed = "#F1707A",
      border_active = "#474747",
      border_inactive = "#2B2B2B",
      tiling_focused = "#0078D7",
      tiling_unfocused = "#2B2B2B",
      panel = "#101010",
      panel_text = "#FFFFFF",
      panel_hover = "#2B2B2B",
      menu = "#1F1F1F",
      menu_text = "#FFFFFF",
      menu_hover = "#3D3D3D",
      -- clover apps (Settings, Files...).
      window = "#000000",
      window_text = "#FFFFFF",
      text_dim = "#999999",
      control = "#333333",
      control_hover = "#454545",
      control_pressed = "#666666",
      control_border = "#999999",
      -- Taskbar button of a window that asks for attention.
      attention = "#CA5010",
    },
  },

  float = {
    focus_follows_mouse = false,
    -- Drag a window to a screen edge or corner to snap it.
    snap = true,
  },

  tiling = {
    -- Layout of new containers: "splith", "splitv", "stacking" or "tabbed".
    default_layout = "splith",
    border_width = 2,
    gaps_inner = 0,
    gaps_outer = 0,
    focus_follows_mouse = true,
    -- Title bars on tiled windows (false: border only, like i3 "border pixel").
    titlebars = true,
    -- Height of tiled title bars and tabs.
    title_height = 24,
  },

  input = {
    keyboard = {
      layout = "us",
      variant = "",
      model = "",
      options = "",
      repeat_delay = 500,
      repeat_rate = 30,
      numlock = true,
    },
    mouse = {
      speed = 0.0,
      natural_scroll = false,
      left_handed = false,
    },
    touchpad = {
      speed = 0.0,
      natural_scroll = true,
      tap_to_click = true,
      disable_while_typing = true,
    },
  },

  -- Monitors by connector name. Example:
  -- outputs = {
  --   ["eDP-1"] = { mode = "1920x1080@60", scale = 1.0, position = { 0, 0 }, primary = true },
  --   ["HDMI-A-1"] = { enabled = true },
  -- },
  outputs = {},

  wallpaper = {
    -- "same": one image on every monitor; "per_output": one image per monitor
    -- (see outputs below); "span": a single image across all monitors.
    mode = "same",
    -- Empty path: plain theme.colors.desktop.
    path = "",
    -- "fill", "fit", "stretch" or "center".
    fit = "fill",
    -- outputs = { ["HDMI-A-1"] = { path = "/path/image.jpg", fit = "center" } },
    outputs = {},
  },

  panel = {
    enabled = true,
    -- "bottom", "top", "left" or "right".
    position = "bottom",
    height = 40,
    -- Items: start, search, tasks, tray, network, bluetooth, volume, battery,
    -- clock, notifications, show_desktop, spacer.
    left = { "start", "search", "tasks" },
    center = {},
    right = { "tray", "network", "bluetooth", "volume", "battery", "clock", "notifications", "show_desktop" },
    clock_format = "%H:%M",
    date_format = "%d/%m/%Y",
    -- First day of the week in the clock's calendar: "sunday" or "monday".
    calendar_week_start = "sunday",
    -- App icons (tray) hide behind the "^" button, except the pinned ones.
    -- false: every icon stays on the panel.
    tray_overflow = true,
    -- Ids of the tray icons that stay on the panel (the clover log prints the id
    -- of each new icon: "tray: new icon <id>").
    tray_pinned = {},
  },

  desktop = {
    -- Desktop icons from the Desktop folder (one clover-desktop per monitor).
    -- false: the desktop is just the wallpaper.
    icons = true,
    -- View > Show desktop icons.
    show_icons = true,
    -- "large", "medium" or "small".
    icon_size = "medium",
    -- Keep the icons sorted (sort_by), with no free positions.
    auto_arrange = false,
    -- A dropped icon goes to the nearest grid cell.
    align_to_grid = true,
    -- "name", "size", "type" or "modified".
    sort_by = "name",
    -- Show the Trash icon first.
    show_trash = true,
  },

  -- Power & sleep: minutes without using the keyboard or the mouse before the
  -- screens turn off and before the PC goes to sleep (it locks first). 0 = never.
  power = {
    plugged_in = { screen_off = 10, sleep = 30 },
    on_battery = { screen_off = 5, sleep = 15 },
  },

  notifications = {
    -- Seconds a notification stays on screen (when the app doesn't say).
    timeout = 5,
    -- Focus assist: notifications go straight to the Action Center, no pop-up.
    focus_assist = false,
  },

  start_menu = {
    -- Apps pinned as tiles (by .desktop file name); missing ones are skipped.
    pinned = { "clover-terminal", "firefox-esr", "firefox", "clover-files", "clover-settings" },
    -- Maximum height (never taller than the screen above the panel).
    height = 640,
  },

  files = {
    -- Where the file manager opens: "this_pc" (the drives) or "home".
    start = "this_pc",
    -- Show hidden files (names starting with a dot).
    show_hidden = false,
    -- Open with the tabs from last time (when no folder is given).
    restore_tabs = true,
    -- Parts of the window (also in View; the file manager remembers changes).
    toolbar = true,
    address_bar = true,
    folders = true,
    display_window = true,
    status_bar = true,
    -- Extra toolbars under the address bar (also in View > Toolbars).
    bookmarks_bar = false,
    drives_bar = false,
    application_bar = false,
    -- Name colors (Tools > Customize Colors): "patterns [attribute] = #RRGGBB".
    -- Patterns use * and ?, separated by ";". Attributes: folder, file, hidden,
    -- executable, read-only, link. The first rule that matches wins.
    -- Example: { "*.rs;*.toml = #DEA584", "[executable] = #6BCB77" }
    color_rules = {},
  },

  -- Commands started with the session.
  autostart = {},

  keys = {
    -- false: start from an empty set instead of the defaults below.
    inherit_defaults = true,

    -- Both modes.
    global = {
      ["Mod4"] = "start_menu", -- tap the Windows key alone
      ["Mod+Shift+t"] = "layout_mode toggle",
      ["Mod+Shift+c"] = "reload",
      ["Mod+Shift+e"] = "exit", -- leave the session
      -- Sound, media and brightness keys (they also work on the lock screen).
      ["XF86AudioRaiseVolume"] = "volume up",
      ["XF86AudioLowerVolume"] = "volume down",
      ["XF86AudioMute"] = "volume mute",
      ["XF86AudioMicMute"] = "mic mute",
      ["XF86AudioPlay"] = "media play_pause",
      ["XF86AudioPause"] = "media pause",
      ["XF86AudioNext"] = "media next",
      ["XF86AudioPrev"] = "media prev",
      ["XF86AudioStop"] = "media stop",
      ["XF86MonBrightnessUp"] = "brightness up",
      ["XF86MonBrightnessDown"] = "brightness down",
      -- Screenshots, as in Windows 10: the whole screen to the clipboard, saved to
      -- ~/Pictures/Screenshots, the active window to the clipboard, and the snip.
      ["Print"] = "screenshot screen",
      ["Mod+Print"] = "screenshot save",
      ["Alt+Print"] = "screenshot window",
      ["Mod+Shift+s"] = "screenshot snip",
    },

    -- Float mode: Windows 10 shortcuts.
    float = {
      ["Alt+F4"] = "kill",
      ["Alt+Tab"] = "switch_window next",
      ["Alt+Shift+Tab"] = "switch_window prev",
      ["Mod+Up"] = "maximize toggle",
      ["Mod+Down"] = "minimize_or_restore",
      ["Mod+Left"] = "snap left",
      ["Mod+Right"] = "snap right",
      ["Mod+d"] = "show_desktop",
      ["Mod+e"] = "exec $file_manager",
      ["Mod+l"] = "lock",
      ["Mod+Return"] = "exec $terminal",
    },

    -- Tiling mode: i3 shortcuts.
    tiling = keys_tiling,

    -- Inside "mode resize" (tiling).
    resize = {
      ["j"] = "resize shrink width 10",
      ["k"] = "resize grow height 10",
      ["l"] = "resize shrink height 10",
      ["semicolon"] = "resize grow width 10",
      ["Left"] = "resize shrink width 10",
      ["Down"] = "resize grow height 10",
      ["Up"] = "resize shrink height 10",
      ["Right"] = "resize grow width 10",
      ["Return"] = "mode default",
      ["Escape"] = "mode default",
      ["Mod+r"] = "mode default",
    },
  },
}
