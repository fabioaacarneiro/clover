-- clover-terminal configuration.
--
-- This file returns a table. Anything left out uses the default shown in the
-- comments: remove the "--" in front of a line to change it. The terminal reads
-- this file when it starts.

return {
  -- Font family ("monospace" = the system monospace font). Icons from an
  -- installed Nerd Font show up with any font; to use one as the main font:
  -- font = "JetBrainsMono Nerd Font Mono" (tools/install.sh installs it).
  -- font = "monospace",
  -- font_size = 15,             -- in pixels at scale 1
  -- line_height = 1.2,          -- line height relative to the font size
  -- padding = 4,                -- space around the text, in points

  -- columns = 100,              -- initial window size, in characters
  -- rows = 30,
  -- history = 10000,            -- lines kept in the scrollback
  -- scroll_lines = 3,           -- lines per mouse wheel step

  -- shell = "",                 -- program to run ("" = your $SHELL)
  -- cursor = "block",           -- "block", "bar" or "underline"
  -- bold_is_bright = false,     -- bold text uses the bright colors
  -- ligatures = false,          -- join -> != === into one symbol (fonts that have them)

  colors = {
    -- foreground = "#CCCCCC",
    -- background = "#0C0C0C",
    -- cursor = "#CCCCCC",
    -- selection = "#264F78",
    -- The 16 basic colors: black, red, green, yellow, blue, magenta, cyan, white,
    -- then the bright versions. Missing entries use the defaults.
    -- palette = {
    --   "#1E1E1E", "#D73A3A", "#3FB950", "#D9A441", "#3B82D6", "#B05CC9", "#2EB0B8", "#C8C8C8",
    --   "#6E6E6E", "#F05D5D", "#6BD978", "#F2CD5C", "#6CA8F0", "#D086E6", "#5ED8DE", "#F2F2F2",
    -- },
  },

  keys = {
    -- copy = "ctrl+shift+c",
    -- paste = "ctrl+shift+v",
    -- font_bigger = "ctrl+plus",
    -- font_smaller = "ctrl+minus",
    -- font_reset = "ctrl+0",
    -- scroll_up = "shift+page_up",
    -- scroll_down = "shift+page_down",
    -- new_window = "ctrl+shift+n",
  },
}
