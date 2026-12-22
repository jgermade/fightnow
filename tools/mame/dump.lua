-- Replays an input script in MAME (set `sf2`) and dumps the state of both players on
-- every frame as CSV. Run it through `tools/mame/dump.sh`.
--
-- Environment:
--   FN_INPUTS  input script: lines of `FIRST LAST KEY`, frames inclusive, `#` comments
--   FN_OUT     CSV file to write
--   FN_FRAMES  frames to run
--   FN_FROM    first frame to dump (default 1)
--   FN_SNAPS   optional comma-separated frames to capture as PNG
--   FN_WRAM    optional comma-separated frames whose 64 KiB of work RAM are saved
--              as `FN_OUT.FRAME.bin`

local machine = manager.machine
local mem = machine.devices[":maincpu"].spaces["program"]
local screen = machine.screens[":screen"]

local KEYS = {
  coin1 = { ":IN0", "Coin 1" }, coin2 = { ":IN0", "Coin 2" },
  start1 = { ":IN0", "1 Player Start" }, start2 = { ":IN0", "2 Players Start" },
}
for p = 1, 2 do
  for key, name in pairs({
    up = "Up", down = "Down", left = "Left", right = "Right",
    lp = "Jab Punch", mp = "Strong Punch", hp = "Fierce Punch",
  }) do
    KEYS["p" .. p .. "_" .. key] = { ":IN1", "P" .. p .. " " .. name }
  end
  for key, name in pairs({ lk = "Short Kick", mk = "Forward Kick", hk = "Roundhouse Kick" }) do
    KEYS["p" .. p .. "_" .. key] = { ":IN2", "P" .. p .. " " .. name }
  end
end

local function frame_set(name)
  local set = {}
  for n in (os.getenv(name) or ""):gmatch("%d+") do set[tonumber(n)] = true end
  return set
end

local function load_inputs(path)
  local events, line_no = {}, 0
  for line in io.lines(path) do
    line_no = line_no + 1
    line = line:gsub("#.*", "")
    if line:match("%S") then
      local first, last, key = line:match("^%s*(%d+)%s+(%d+)%s+(%S+)%s*$")
      assert(key and KEYS[key], path .. ":" .. line_no .. ": bad input line")
      local port = machine.ioport.ports[KEYS[key][1]]
      events[#events + 1] = {
        first = tonumber(first), last = tonumber(last),
        field = assert(port.fields[KEYS[key][2]], "missing field " .. key),
      }
    end
  end
  return events
end

local events = load_inputs(assert(os.getenv("FN_INPUTS"), "FN_INPUTS not set"))
local out_path = assert(os.getenv("FN_OUT"), "FN_OUT not set")
local out = assert(io.open(out_path, "w"))
local frames = tonumber(os.getenv("FN_FRAMES"))
local from = tonumber(os.getenv("FN_FROM") or "1")
local snaps, wrams = frame_set("FN_SNAPS"), frame_set("FN_WRAM")

-- Work RAM layout, relative to each player object.
local PLAYERS = { 0xFF83C6, 0xFF86C6 }
local FIELDS = {
  { "x", "i16", 0x06 }, { "x_sub", "u16", 0x08 },
  { "y", "i16", 0x0A }, { "y_sub", "u16", 0x0C },
  { "facing", "u8", 0x12 }, { "pose_timer", "u16", 0x18 },
  { "pose", "u32", 0x1A }, { "health", "i16", 0x2A },
}
local READ = {
  u8 = function(a) return mem:read_u8(a) end,
  u16 = function(a) return mem:read_u16(a) end,
  i16 = function(a) return mem:read_i16(a) end,
  u32 = function(a) return string.format("%06x", mem:read_u32(a)) end,
}

local header = { "frame", "tick", "mode", "slowmo", "in1", "in2" }
for p = 1, 2 do
  for _, f in ipairs(FIELDS) do header[#header + 1] = "p" .. p .. "_" .. f[1] end
end
out:write(table.concat(header, ","), "\n")

local frame = 0
local function on_frame()
  frame = frame + 1
  if frame >= from then
    local row = {
      frame, mem:read_u8(0xFF801C),
      string.format("%02x%02x%02x", mem:read_u8(0xFF8001), mem:read_u8(0xFF8005), mem:read_u8(0xFF8009)),
      mem:read_u8(0xFF82E6),
      string.format("%04x", machine.ioport.ports[":IN1"]:read()),
      string.format("%04x", machine.ioport.ports[":IN2"]:read()),
    }
    for p = 1, 2 do
      for _, f in ipairs(FIELDS) do row[#row + 1] = READ[f[2]](PLAYERS[p] + f[3]) end
    end
    out:write(table.concat(row, ","), "\n")
  end
  if snaps[frame] then screen:snapshot(string.format("%06d.png", frame)) end
  if wrams[frame] then
    local file = assert(io.open(out_path .. "." .. frame .. ".bin", "wb"))
    file:write(mem:read_range(0xFF0000, 0xFFFFFF, 8))
    file:close()
  end
  -- Inputs set here are the ones the game sees during the next frame. Release first so
  -- that adjacent ranges of the same key do not cancel each other.
  for _, e in ipairs(events) do if frame == e.last then e.field:clear_value() end end
  for _, e in ipairs(events) do if frame + 1 == e.first then e.field:set_value(1) end end
  if frame >= frames then
    out:close()
    machine:exit()
  end
end

-- MAME swallows errors raised in callbacks, so report them and stop. The subscription
-- must stay referenced or it is garbage collected.
FN_SUBSCRIPTION = emu.add_machine_frame_notifier(function()
  local ok, err = pcall(on_frame)
  if not ok then
    print("dump.lua: " .. tostring(err))
    machine:exit()
  end
end)
