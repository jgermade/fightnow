-- Replays an input script in MAME (sets `sf2`, `sf2ceea` and `ssf2r1`) and dumps the state of both players on
-- every frame as CSV. Run it through `tools/mame/dump.sh`.
--
-- Environment:
--   FN_INPUTS  input script: lines of `FIRST LAST KEY`, frames inclusive, `#` comments.
--              A line `stage N` puts a stage first in the list where the game takes them from
--              A line `bonus N` starts with the bonus stage 12, 13 or 14 instead of a fight
--   FN_OUT     CSV file to write
--   FN_FRAMES  frames to run
--   FN_FROM    first frame to dump (default 1)
--   FN_SNAPS   optional comma-separated frames to capture as PNG
--   FN_WRAM    optional comma-separated frames whose 64 KiB of work RAM are saved
--              as `FN_OUT.FRAME.bin`
--   FN_VIDEO   the same, only for `ssf2r1`, for the 192 KiB of video RAM, the object list and the registers of the
--              scroll layers, in `FN_OUT.FRAME.video`
--   FN_TRACE   optional range `FIRST-LAST` of frames whose video state and picture are
--              written to `FN_OUT.trace` (see `write_trace` for the format)
--   FN_SPRITES set to 1 to hide the scroll layers, leaving only sprites on black
--   FN_BOXES   set to 1 to make the game draw its own collision boxes, a debugging aid
--              left in the program (code at 0x7F880)
--   FN_RNG     set to 1 to write every use of the random number generator to `FN_OUT.rng`,
--              as CSV: frame being computed, address that called it, state before the call.
--              Any other write to the state is listed with its address and the new state
--   FN_STEPS   set to 1 to write the state in which every step of the fight starts to
--              `FN_OUT.steps`, as CSV. Not every frame has a step: see tools/check_steps.py
--   FN_SOUND   set to 1 to write to `FN_OUT.sound` what goes in and out of the sound board, as
--              CSV: microseconds since power-on, kind, address and value. The kinds are `main`,
--              what the main program sends, and `board`, what the board sends to its chips

local machine = manager.machine
local mem = machine.devices[":maincpu"].spaces["program"]
local screen = machine.screens[":screen"]

-- *Champion Edition* has less free room between what it keeps in the work RAM, so everything is a bit before. From
-- each of these addresses of *The World Warrior* on, by how much.
local champion = machine.system.name ~= "sf2"
local MOVED = { { 0xFF802A, 4 }, { 0xFF83C6, 8 }, { 0xFF89CA, 0xC }, { 0xFF8ACE, 0x10 }, { 0xFF8B52, 0x14 },
  { 0xFFD30A, 0x18 }, { 0xFFDD3A, 0x1C }, { 0xFFDD7E, 0x20 } }
-- *Super Street Fighter II* came from that one, and has more things between them. The same from those addresses on.
local super = machine.system.name == "ssf2r1"
local LATER = { { 0xFF8072, 0x0C }, { 0xFF82B2, 0x0A }, { 0xFF82BA, 0x10 }, { 0xFF8316, 0 }, { 0xFF831A, -3 },
  { 0xFF833A, 4 }, { 0xFF83BE, 0x10 }, { 0xFF863E, 0x110 }, { 0xFF893E, 0x210 }, { 0xFF89EA, 0x214 }, { 0xFF8A3E, 0x210 },
  { 0xFF9142, 0x300 }, { 0xFF9154, 0x30E }, { 0xFF9160, 0x312 }, { 0xFF9168, 0x318 }, { 0xFF9176, 0x32C },
  { 0xFFDD9E, 0x330 } }
local function ram(address)
  if not champion then return address end
  local function last(list)
    local found = 0
    for _, one in ipairs(list) do if address >= one[1] then found = one[2] end end
    return found
  end
  address = address - last(MOVED)
  return super and address + last(LATER) or address
end
-- What a player keeps from here on is also later.
local OWN = super and 0x100 or 0
-- And an address of the program in each one.
local function code(first, second, third) return super and (third or 0) or champion and second or first end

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
if super then
  for _, key in ipairs({ "coin1", "coin2", "start1", "start2" }) do KEYS[key][1] = ":IN2" end
  for p = 1, 2 do
    for _, key in ipairs({ "up", "down", "left", "right" }) do KEYS["p" .. p .. "_" .. key][1] = ":IN0" end
    for i, key in ipairs({ "lp", "mp", "hp", "lk", "mk", "hk" }) do
      local port = i <= 3 and ":IN0" or (p == 2 and i == 6) and ":IN2" or ":IN1"
      KEYS["p" .. p .. "_" .. key] = { port, "P" .. p .. " Button " .. i }
    end
  end
end

local function frame_set(name)
  local set = {}
  for n in (os.getenv(name) or ""):gmatch("%d+") do set[tonumber(n)] = true end
  return set
end

local function load_inputs(path)
  local events, line_no, stage, bonus = {}, 0, nil, nil
  for line in io.lines(path) do
    line_no = line_no + 1
    line = line:gsub("#.*", "")
    if line:match("^stage %d+%s*$") then
      stage = tonumber(line:match("%d+"))
    elseif line:match("^bonus 1[234]%s*$") then
      bonus = tonumber(line:match("%d+"))
    elseif line:match("%S") then
      local first, last, key = line:match("^%s*(%d+)%s+(%d+)%s+(%S+)%s*$")
      assert(key and KEYS[key], path .. ":" .. line_no .. ": bad input line")
      local port = machine.ioport.ports[KEYS[key][1]]
      events[#events + 1] = {
        first = tonumber(first), last = tonumber(last),
        field = assert(port.fields[KEYS[key][2]], "missing field " .. key),
      }
    end
  end
  return events, stage, bonus
end

local events, first_stage, first_bonus = load_inputs(assert(os.getenv("FN_INPUTS"), "FN_INPUTS not set"))
local out_path = assert(os.getenv("FN_OUT"), "FN_OUT not set")
local out = assert(io.open(out_path, "w"))
local frames = tonumber(os.getenv("FN_FRAMES"))
local from = tonumber(os.getenv("FN_FROM") or "1")
local snaps, wrams, videos = frame_set("FN_SNAPS"), frame_set("FN_WRAM"), frame_set("FN_VIDEO")

-- Work RAM layout, relative to each player object.
local PLAYERS = { ram(0xFF83C6), ram(0xFF86C6) }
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

local frame = 0

-- MAME swallows errors raised in callbacks, so report them and stop.
local function guarded(callback)
  return function(...)
    local ok, result = pcall(callback, ...)
    if ok then return result end
    print("dump.lua: " .. tostring(result))
    machine:exit()
  end
end

-- One record per frame: frame number (u32), CPS-A object and palette base registers (u16),
-- work RAM ram(0xFF8000)-ram(0xFFDFFF), both object lists, sprite palettes (all big-endian), and the
-- picture (384 x 224 x 32-bit little-endian xRGB).
local trace, trace_first, trace_last
if os.getenv("FN_TRACE") then
  trace_first, trace_last = os.getenv("FN_TRACE"):match("^(%d+)-(%d+)$")
  trace_first = assert(tonumber(trace_first), "FN_TRACE must be FIRST-LAST")
  trace_last = tonumber(trace_last)
  trace = assert(io.open(out_path .. ".trace", "wb"))
end

-- Video registers are write-only, so keep the last values written.
local registers = {}
FN_REGISTERS_TAP = mem:install_write_tap(0x800100, 0x80010B, "fn_registers", function(offset, data)
  registers[offset] = data
end)
FN_SECOND_REGISTERS_TAP = mem:install_write_tap(0x804100, 0x80413F, "fn_second_registers", function(offset, data)
  registers[offset] = data
end)
if os.getenv("FN_SPRITES") == "1" then
  -- CPS-B layer control: these three bits enable the scroll layers.
  FN_LAYERS_TAP = mem:install_write_tap(0x800166, 0x800167, "fn_layers", function(_, data)
    return data & ~0x38
  end)
end
if os.getenv("FN_BOXES") == "1" then
  -- The sprite code draws the boxes when a debug flag and a DIP switch are both set. Setting
  -- them for real changes the rest of the game, so only the code that draws sees them.
  local pc = machine.devices[":maincpu"].state["CURPC"]
  FN_FLAG_TAP = mem:install_read_tap(ram(0xFF82D6), ram(0xFF82D7), "fn_flag", function(_, data)
    if pc.value == code(0x7F190, 0x97C80, 0x96C68) then return data | 0x0001 end
  end)
  FN_SWITCH_TAP = mem:install_read_tap(ram(0xFF808A), ram(0xFF808B), "fn_switch", function(_, data)
    if pc.value == code(0x7F196, 0x97C86, 0x96C6E) then return data | 0x0200 end
  end)
end

local rng
if os.getenv("FN_RNG") == "1" then
  rng = assert(io.open(out_path .. ".rng", "w"))
  rng:write("frame,kind,address,state\n")
  local state = machine.devices[":maincpu"].state
  -- The game runs its tasks in user mode, whose stack is not the one MAME calls SP.
  local pc, sp = state["CURPC"], state["USP"]
  -- The routine starts at 0xDF8 reading its state, with the return address on the stack.
  FN_RNG_READ = mem:install_read_tap(ram(0xFF82C4), ram(0xFF82C5), "fn_rng_read", guarded(function(_, data)
    if pc.value == code(0xDF8, 0x344, 0x2D46) then
      rng:write(string.format("%d,call,%06x,%04x\n", frame + 1, mem:read_u32(sp.value) - 4, data))
    end
  end))
  FN_RNG_WRITE = mem:install_write_tap(ram(0xFF82C4), ram(0xFF82C5), "fn_rng_write", guarded(function(_, data)
    if pc.value < code(0xDF8, 0x344, 0x2D46) or pc.value > code(0xE0C, 0x358, 0x2D5A) then
      rng:write(string.format("%d,write,%06x,%04x\n", frame + 1, pc.value, data))
    end
  end))
end

local sound
if os.getenv("FN_SOUND") == "1" then
  sound = assert(io.open(out_path .. ".sound", "w"))
  sound:write("time,kind,address,value\n")
  local function write(kind, address, value)
    local now = machine.time
    sound:write(string.format("%d.%09d,%s,%x,%02x\n", now.seconds * 1000000 + now.attoseconds // 1000000000000,
      now.attoseconds // 1000 % 1000000000, kind, address, value))
  end
  local board = machine.devices[":audiocpu"].spaces["program"]
  if super then
    -- The game shares a memory of bytes with the board, and what it reads is not needed.
    FN_SOUND_MAIN = mem:install_write_tap(0x618000, 0x619FFF, "fn_sound_main", guarded(function(address, data, mask)
      if mask & 0xFF ~= 0 then write("main", 0xC000 + (address - 0x618000) // 2, data & 0xFF) end
    end))
    FN_SOUND_BOARD = board:install_write_tap(0xD000, 0xD003, "fn_sound_board",
      guarded(function(address, data) write("board", address, data) end))
  else
    FN_SOUND_MAIN = mem:install_write_tap(0x800180, 0x80018F, "fn_sound_main", guarded(function(address, data)
      write("main", address, data & 0xFF)
    end))
    FN_SOUND_BOARD = machine.devices[":audiocpu"].spaces["program"]:install_write_tap(0xF000, 0xF006, "fn_sound_board",
      guarded(function(address, data) write("board", address, data) end))
  end
end

local function game_mode()
  return string.format("%02x%02x%02x", mem:read_u8(ram(0xFF8001)), mem:read_u8(ram(0xFF8005)), mem:read_u8(ram(0xFF8009)))
end

-- What the game asks the sound board, since the last step. It goes to a queue at ram(0xFF81A2), from
-- the code at 0x62A4, and the board gets one order every frame. After each order goes 0xFF.
local asked = {}
local function watch_orders()
  if super then
    -- Here each order has three numbers of 32 bits, in another queue. With them goes the object that asks.
    local state, order = machine.devices[":maincpu"].state, {}
    FN_ORDERS_TAP = mem:install_write_tap(0xFF0A76, 0xFF1A75, "fn_orders", guarded(function(address, data)
      local place = (address - 0xFF0A76) % 16
      if place > 10 or state["CURPC"].value < 0x7672 or state["CURPC"].value > 0x7692 then return end
      order[place // 2 + 1] = data
      if place < 10 then return end
      asked[#asked + 1] = string.format("%04x%04x.%04x%04x.%04x%04x@%x", order[1], order[2], order[3], order[4],
        order[5], order[6], state["A6"].value & 0xFFFFFF)
    end))
    return
  end
  local pc = machine.devices[":maincpu"].state["CURPC"]
  FN_ORDERS_TAP = mem:install_write_tap(ram(0xFF81A2), ram(0xFF8221), "fn_orders", guarded(function(_, data)
    if pc.value == code(0x62AC, 0x634A) and data ~= 0xFF then asked[#asked + 1] = string.format("%x", data) end
  end))
end

local steps
local function player_header(row)
  for p = 1, 2 do
    for _, f in ipairs(FIELDS) do row[#row + 1] = "p" .. p .. "_" .. f[1] end
  end
  return row
end
-- The kinds of objects of the stages that are people.
local PEOPLE = { [0x00] = true, [0x04] = true, [0x05] = true, [0x06] = true, [0x07] = true, [0x08] = true,
  [0x0A] = true, [0x0C] = true, [0x0D] = true, [0x14] = true, [0x15] = true, [0x16] = true }
if super then PEOPLE[0x27], PEOPLE[0x56], PEOPLE[0x5A] = true, true, true end
local function player_values(row)
  for p = 1, 2 do
    for _, f in ipairs(FIELDS) do row[#row + 1] = READ[f[2]](PLAYERS[p] + f[3]) end
  end
  return row
end
if os.getenv("FN_STEPS") == "1" then
  steps = assert(io.open(out_path .. ".steps", "w"))
  local header = player_header({ "step", "frame", "mode", "over", "slowmo", "rng", "in1", "in2", "camera_x", "camera_y",
    "camera_left", "camera_right", "camera_bottom", "camera_top", "clock", "last1", "last2",
    "sky_x", "sky_y", "far_x", "far_y", "people", "board", "objects", "free", "kinds", "sounds", "stage" })
  for p = 1, 2 do
    for _, name in ipairs({ "character", "state", "still", "level", "projectile_x", "projectile_y",
      "projectile_pose", "projectile_timer", "score", "computer" }) do header[#header + 1] = "p" .. p .. "_" .. name end
  end
  header[#header + 1] = "rank"
  header[#header + 1] = "bonus"
  -- Only *Champion Edition* has other colors for the players.
  if champion then
    header[#header + 1] = "p1_other"
    header[#header + 1] = "p2_other"
  end
  steps:write(table.concat(header, ","), "\n")
  local pc = machine.devices[":maincpu"].state["CURPC"]
  local step = 0
  local last_board
  watch_orders()
  -- *Champion Edition* chooses the list with this when it draws, and changes it only once per frame.
  local drawn = 0x910000
  if champion and not super then
    FN_DRAWN_TAP = mem:install_read_tap(0xFF833C, 0xFF833D, "fn_drawn", guarded(function(_, data)
      drawn = data & 0x80 ~= 0 and 0x910000 or 0x918000
    end))
  end
  -- *Super Street Fighter II* draws down from the first place of the board, and ends by saying so here.
  local sprites = ""
  -- The high bits of the first word are a priority.
  local function object(at)
    return string.format("%08x%08x", mem:read_u32(at) & 0x3FFFFFF, mem:read_u32(at + 4))
  end
  if super then
    FN_DRAWN_TAP = mem:install_write_tap(0xFF838C, 0xFF838D, "fn_drawn", guarded(function(offset, data, mask)
      if pc.value < 0x96830 or pc.value > 0x96838 then return end
      local found, left = {}, machine.devices[":maincpu"].state["D6"].value & 0xFFFF
      for used = 0, 0x1F4 - left - 1 do found[#found + 1] = object(0x708FA8 - 8 * used) end
      sprites = table.concat(found)
    end))
  end
  -- The routine of the step is at 0x283F2, and this is the first thing it reads.
  FN_STEPS_TAP = mem:install_read_tap(ram(0xFF8596), ram(0xFF8597), "fn_steps", guarded(function()
    if pc.value ~= code(0x283FA, 0x378CA, 0x6A9F4) then return end
    step = step + 1
    local row = { step, frame + 1, game_mode(), mem:read_u8(ram(0xFF8AD2)), mem:read_u8(ram(0xFF82E6)) }
    for _, address in ipairs({ ram(0xFF82C4), ram(0xFF8658), ram(0xFF8958) }) do
      row[#row + 1] = string.format("%04x", mem:read_u16(address))
    end
    for _, address in ipairs({ ram(0xFF8BD8), ram(0xFF8BDC), ram(0xFF89D0), ram(0xFF89D2), ram(0xFF89D4), ram(0xFF89D6) }) do
      row[#row + 1] = mem:read_i16(address)
    end
    row[#row + 1] = mem:read_u8(ram(0xFF801D))
    -- The input is read on every frame, also on those without a step.
    row[#row + 1] = string.format("%04x", mem:read_u16(ram(0xFF865A)))
    row[#row + 1] = string.format("%04x", mem:read_u16(ram(0xFF895A)))
    row[#row + 1] = mem:read_i32(ram(0xFF8B58))
    for _, address in ipairs({ ram(0xFF8B5C), ram(0xFF8C58), ram(0xFF8C5C) }) do
      row[#row + 1] = mem:read_i16(address)
    end
    -- The animations of the people of the stage: address and time left.
    local people = {}
    -- The first ones of the list are in the last places.
    local first, last = ram(0xFFC20A), ram(0xFFD1CA)
    if super then first, last = 0xFFA8A2, 0xFFD4E2 end
    for object = last, first, -0xC0 do
      local kind, index = mem:read_u8(object + 0x20), mem:read_u8(object + 0x21)
      -- That of the kind 7 without an index only tells the others what to do, and those of the kind 0x14
      -- with one are sprites.
      local other = kind == 7 and index == 0 or kind == 0x14 and index ~= 0 or kind == 0x16 and index > 1
      if mem:read_u8(object) ~= 0 and PEOPLE[kind] and not other then
        people[#people + 1] =
          string.format("%x:%d", mem:read_u32(object + 0x1A), mem:read_u16(object + 0x18))
      end
    end
    row[#row + 1] = table.concat(people, " ")
    -- The first 72 places of the object list are only written when they change. After them goes
    -- what the last step drew. Here, the first ones are empty if they have not changed.
    local list = mem:read_u16(ram(0xFF802A)) & 0x80 ~= 0 and 0x918000 or 0x910000
    if champion then list = drawn end
    local function objects(first, last)
      local found = {}
      for at = list + 8 * first, list + 8 * last, 8 do
        if mem:read_u16(at + 6) >= 0xFF00 then break end
        found[#found + 1] = string.format("%08x%08x", mem:read_u32(at), mem:read_u32(at + 4))
      end
      return table.concat(found)
    end
    local board
    if super then
      local places = {}
      for place = 0, 83 do places[#places + 1] = object(0x910000 + 8 * place) end
      board = table.concat(places)
    else
      board = objects(0, 71)
    end
    row[#row + 1] = board ~= last_board and board or ""
    last_board = board
    row[#row + 1] = super and sprites or objects(72, 255)
    -- The free places in memory of the effects and what goes with them. The first one is the next.
    local free, first = {}, 0xFF0000 + mem:read_u16(ram(0xFF917C))
    for i = 0, mem:read_u8(ram(0xFF9160)) - 1 do
      free[#free + 1] = (mem:read_u16(first + 2 * i) - ram(0xFFA58A) + 0xFF0000) // 0xC0
    end
    row[#row + 1] = table.concat(free, " ")
    -- What is in the others, by its number and that of what it is.
    local kinds = {}
    for place = 0, 59 do
      local slot = ram(0xFFA58A) + 0xC0 * place
      if mem:read_u8(slot) ~= 0 then
        kinds[#kinds + 1] = string.format("%d:%02x.%x", place, mem:read_u8(slot + 0x20), mem:read_u8(slot + 0x21))
      end
    end
    row[#row + 1] = table.concat(kinds, " ")
    row[#row + 1] = table.concat(asked, " ")
    asked = {}
    row[#row + 1] = mem:read_u16(ram(0xFF89CA))
    player_values(row)
    for _, player in ipairs(PLAYERS) do
      row[#row + 1] = mem:read_u8(player + OWN + 0x291)
      row[#row + 1] = string.format("%04x", mem:read_u8(player + 3) * 256 + mem:read_u8(player + 4))
      row[#row + 1] = mem:read_u8(player + 0x193)
      row[#row + 1] = mem:read_u16(player + 0x58)
      -- Zeros unless the projectile is flying.
      local projectile = 0xFF0000 + mem:read_u16(player + 0x1D4)
      local flying = projectile > 0xFF0000 and mem:read_u8(projectile + 2) == 2
      row[#row + 1] = flying and mem:read_i16(projectile + 6) or 0
      row[#row + 1] = flying and mem:read_i16(projectile + 10) or 0
      row[#row + 1] = string.format("%06x", flying and mem:read_u32(projectile + 0x1A) or 0)
      row[#row + 1] = flying and mem:read_u16(projectile + 0x18) or 0
      row[#row + 1] = string.format("%x", mem:read_u32(player + OWN + 0x29A))
      -- Its difficulty and its set of scripts, if the computer plays.
      local human = mem:read_u8(player + OWN + 0x28E) ~= 0
      row[#row + 1] = human and "" or
        string.format("%d:%d", mem:read_u16(ram(0xFF89CE)), mem:read_u8(player + OWN + 0x2A2) % 8)
    end
    -- What the difficulty of the computer comes from.
    row[#row + 1] = string.format("%d:%d:%d", mem:read_u16(ram(0xFF8A04)), mem:read_u16(ram(0xFF8A0A)), mem:read_u16(ram(0xFF8AD6)))
    -- In a bonus stage: the time or the barrels, if it has ended and if it was perfect, and the objects that can be
    -- hit, with their kind, index, state, place, health, pose, time left, and what the car or a barrel keeps.
    local bonus = ""
    if mem:read_u8(ram(0xFF89E0)) ~= 0 then
      local list = { string.format("%x:%x:%d:%d", mem:read_u16(ram(0xFF8ACE)), mem:read_u8(code(0xFF0AB9, 0xFF0ABD, 0xFF25F5)), mem:read_u8(ram(0xFF8AD5)),
        mem:read_u8(ram(0xFF8AE6))) }
      for object = ram(0xFF998A), ram(0xFFA4CA), 0xC0 do
        if mem:read_u8(object) ~= 0 then
          list[#list + 1] = string.format("%x.%x:%06x:%d.%04x:%d.%04x:%d:%x:%d:%08x%08x%08x%08x%08x",
            mem:read_u8(object + 0x20), mem:read_u8(object + 0x21), mem:read_u32(object + 2) >> 8,
            mem:read_i16(object + 6), mem:read_u16(object + 8), mem:read_i16(object + 10), mem:read_u16(object + 12),
            mem:read_i16(object + 0x2A), mem:read_u32(object + 0x1A), mem:read_u16(object + 0x18),
            mem:read_u32(object + 0x80), mem:read_u32(object + 0x84), mem:read_u32(object + 0x88),
            mem:read_u32(object + 0x8C), mem:read_u32(object + 0x90))
        end
      end
      bonus = table.concat(list, " ")
    end
    row[#row + 1] = bonus
    if champion then
      row[#row + 1] = mem:read_u8(ram(0xFF8672 + 8))
      row[#row + 1] = mem:read_u8(ram(0xFF8972 + 8))
    end
    steps:write(table.concat(row, ","), "\n")
  end))
end

local function write_trace()
  local pixels, width, height = screen:pixels()
  assert(width == 384 and height == 224, "unexpected screen size")
  trace:write(string.pack(">I4I2I2", frame, registers[0x800100] or 0, registers[0x80010A] or 0),
    mem:read_range(0xFF8000, 0xFFDFFF, 8), mem:read_range(0x910000, 0x9107FF, 8),
    mem:read_range(0x918000, 0x9187FF, 8), mem:read_range(0x900000, 0x9003FF, 8), pixels)
end

local header = player_header({ "frame", "tick", "mode", "slowmo", "slowmo_wait", "in1", "in2" })
out:write(table.concat(header, ","), "\n")

local function on_frame()
  frame = frame + 1
  -- The list is ready since both players have started, and it is read before the fight.
  if first_stage and mem:read_u16(super and 0xFF8BD0 or ram(0xFF89CC)) == 0 then
    mem:write_u16(super and 0xFFE08A or ram(0xFFDD7E), first_stage)
  end
  -- The opponents that were beaten, those bonus stages that were played, and whether Vega was beaten.
  if first_bonus and mem:read_u8(ram(0xFF89E0)) == 0 and mem:read_u16(ram(0xFF89CC)) == 0 then
    mem:write_u8(ram(0xFF89F9), ({ [12] = 3, [13] = 6, [14] = super and 9 or 0 })[first_bonus])
    mem:write_u8(ram(0xFF89FA), first_bonus - 12)
    mem:write_u8(ram(0xFF89F4), first_bonus == 14 and not super and 1 or 0)
  end
  if frame >= from then
    local row = {
      frame, mem:read_u8(ram(0xFF801C)),
      game_mode(),
      mem:read_u8(ram(0xFF82E6)), mem:read_u8(ram(0xFF8303)),
      string.format("%04x", machine.ioport.ports[":IN1"]:read()),
      string.format("%04x", machine.ioport.ports[":IN2"]:read()),
    }
    out:write(table.concat(player_values(row), ","), "\n")
  end
  if snaps[frame] then screen:snapshot(string.format("%06d.png", frame)) end
  if wrams[frame] then
    local file = assert(io.open(out_path .. "." .. frame .. ".bin", "wb"))
    file:write(mem:read_range(0xFF0000, 0xFFFFFF, 8))
    file:close()
  end
  if videos[frame] then
    local file = assert(io.open(out_path .. "." .. frame .. ".video", "wb"))
    file:write(mem:read_range(0x900000, 0x92FFFF, 8), mem:read_range(0x708000, 0x709FFF, 8))
    for offset = 0x804100, 0x80413E, 2 do file:write(string.pack(">I2", registers[offset] or 0)) end
    file:close()
  end
  if trace and frame >= trace_first and frame <= trace_last then write_trace() end
  -- Inputs set here are the ones the game sees during the next frame. Release first so
  -- that adjacent ranges of the same key do not cancel each other.
  for _, e in ipairs(events) do if frame == e.last then e.field:clear_value() end end
  for _, e in ipairs(events) do if frame + 1 == e.first then e.field:set_value(1) end end
  if frame >= frames then
    out:close()
    if trace then trace:close() end
    if rng then rng:close() end
    if steps then steps:close() end
    if sound then sound:close() end
    machine:exit()
  end
end

-- The subscription must stay referenced or it is garbage collected.
FN_SUBSCRIPTION = emu.add_machine_frame_notifier(guarded(on_frame))
