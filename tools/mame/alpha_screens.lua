-- Writes what Street Fighter Alpha 3 has after every step of the screens around the fights: the picture, the memory, the list of objects,
-- the colors, the registers of the layers and the tiles of each one that are seen. A player starts a game against the computer, or two of them against each other with FN_TWO, and they choose at random
-- (FN_SEED). When all have chosen, the first one is changed for somebody (FN_WHO) with a style (FN_STYLE). Unless FN_QUIET is set, they
-- press a button now and then, which makes the screens go on, and win the fights soon.
local machine = manager.machine
local memory = machine.devices[":maincpu"].spaces["program"]
local fields = {}
for _, port in pairs(machine.ioport.ports) do
  for name, field in pairs(port.fields) do fields[name] = field end
end
local out = assert(io.open(os.getenv("FN_OUT"), "wb"))
local who, style = tonumber(os.getenv("FN_WHO") or ""), tonumber(os.getenv("FN_STYLE") or "")
-- With FN_SECRET, they play as with some buttons of the start: 4 is for the three punches, and 5 for the three kicks, with which two of
-- them go against one. With FN_LOSE they lose their fights, by the clock.
local secret = os.getenv("FN_SECRET") or ""
local loses = (os.getenv("FN_LOSE") or "") ~= ""
local seed, has_two = tonumber(os.getenv("FN_SEED") or "") or 1, (os.getenv("FN_TWO") or "") ~= ""
local is_quiet = (os.getenv("FN_QUIET") or "") ~= ""
-- With this (FN_ENDING), the first fight that they win is taken as the last but one, and only their ending is written: one of each so many pictures.
local every = tonumber(os.getenv("FN_ENDING") or "")
-- With this (FN_TALK), the game starts with this opponent, from 0 to 9, and only what is said before and after the fight is written, with how
-- they come in.
local talk = tonumber(os.getenv("FN_TALK") or "")
-- With FN_FOES, the second fight is the last one, but some characters have somebody else before.
local foes = (os.getenv("FN_FOES") or "") ~= ""

-- With FN_ATTRACT, nobody starts, and only one of the parts of what is seen meanwhile is written (0xFF8000). FN_TABLE is which one of the
-- six rankings is seen, or in how many times what comes before the title has been seen, FN_NEW the place of one that has just come to it.
local attract = tonumber(os.getenv("FN_ATTRACT") or "")
local LOGOS = 12
local ranking, new = tonumber(os.getenv("FN_TABLE") or "") or 0, tonumber(os.getenv("FN_NEW") or "")

-- When the title is still seen, in pictures.
local FROM = 1390
local PART, CHOOSING, GAME, ENDING = 0xFF8004, 2, 4, 0xA
local STATE, SUBSTATE = 0xFF8008, 0xFF800C
local FIGHT = 0x00060000
local PLAYERS = { 0xFF8400, 0xFF8800 }
local frame = 0

local function press(name, is_down) fields[name]:set_value(is_down and 1 or 0) end
local function tap(name, from)
  if frame == from then press(name, true) elseif frame == from + 6 then press(name, false) end
end

local function random(below)
  seed = (seed * 1103515245 + 12345) % 0x80000000
  return (seed // 0x10000) % below
end

-- The cursor of a player goes anywhere, and they press a button now and then.
local WAYS = { "Up", "Down", "Left", "Right" }
local is_choosing = false
local function choose(player)
  for _, way in ipairs(WAYS) do press(player .. " " .. way, false) end
  for button = 1, 6 do press(player .. " Button " .. button, false) end
  if not is_choosing then return end
  local way = WAYS[1 + random(6)]
  if way then press(player .. " " .. way, true) end
  if random(9) == 0 then press(player .. " Button " .. 1 + random(6), true) end
end

chosen = memory:install_write_tap(PART, PART + 1, "chosen", function(_, data)
  if data ~= GAME or memory:read_u16(PART) ~= CHOOSING then return end
  if who then memory:write_u8(PLAYERS[1] + 0x102, who) end
  if style then memory:write_u8(PLAYERS[1] + 0x132, style) end
  if secret == "4" then
    memory:write_u8(PLAYERS[1] + 0x14B, 0xFF)
    memory:write_u8(PLAYERS[1] + 0x149, 0xFF)
  end
end)

controls = emu.add_machine_frame_notifier(function()
  frame = frame + 1
  if attract then return end
  for i = 0, 3 do tap("Coin 1", 1100 + 60 * i) end
  tap("1 Player Start", 1400)
  local state = memory:read_u32(STATE)
  if has_two then tap("2 Players Start", 1400) end
  local was_choosing = is_choosing
  is_choosing = frame > FROM and memory:read_u16(PART) == CHOOSING
  if is_choosing and secret == "5" then memory:write_u8(0xFF8168, 1) end
  if (is_choosing or was_choosing) and (frame % 7 == 0 or not is_choosing) then
    choose("P1")
    if has_two then choose("P2") end
  end
  if not is_quiet and frame > FROM + 10 and not is_choosing then
    if frame % 40 == 0 and state ~= FIGHT then press("P1 Button 1", true)
    elseif frame % 40 == 4 then press("P1 Button 1", false) end
  end
  if state == FIGHT and memory:read_u16(SUBSTATE) == 6 then
    local foe = secret == "5" and 0xFF8C00 or PLAYERS[2]
    if loses then
      for _, player in ipairs({ PLAYERS[1], secret == "5" and PLAYERS[2] or PLAYERS[1] }) do memory:write_u32(player + 0x50, 0x10001) end
      memory:write_u32(foe + 0x50, 0x900090)
      if memory:read_u8(0xFF8109) > 1 then memory:write_u8(0xFF8109, 1) end
      return
    end
    local health = foe + 0x50
    if memory:read_i16(health) > 8 then
      memory:write_u16(health, 4)
      memory:write_u16(health + 2, 4)
    end
    -- To see the ending they have to win.
    if (every or talk) and memory:read_i16(PLAYERS[1] + 0x50) > 0 then
      memory:write_u16(PLAYERS[1] + 0x50, 0x60)
      memory:write_u16(PLAYERS[1] + 0x52, 0x60)
    end
    if frame % 9 == 0 then press("P1 Button 3", true) elseif frame % 9 == 4 then press("P1 Button 3", false) end
    press("P1 Right", frame % 200 < 150)
  end
end)

local function read(from, size)
  local parts = {}
  for start = from, from + size - 2, 256 do
    local words = {}
    for address = start, start + 254, 2 do words[#words + 1] = memory:read_u16(address) end
    parts[#parts + 1] = string.pack(">" .. string.rep("I2", #words), table.unpack(words))
  end
  return table.concat(parts)
end

-- They can only be written.
local REGISTERS, COUNT = 0x804100, 0x40
local written = {}
for address = REGISTERS, REGISTERS + 2 * COUNT - 2, 2 do written[address] = 0 end
registers = memory:install_write_tap(REGISTERS, REGISTERS + 2 * COUNT - 1, "registers", function(address, data, mask)
  written[address] = written[address] & ~mask | data & mask
end)

-- The tiles of a layer, column by column, from the one that is at the corner of the picture.
local function tiles(layer, side)
  local start = written[REGISTERS + 2 * layer] << 8
  local left = (written[REGISTERS + 8 + 4 * layer] + 64) // side
  local top = (written[REGISTERS + 10 + 4 * layer] + 16) // side
  local rows = 256 // side
  local words = {}
  for column = left, left + 384 // side do
    for row = top, top + 224 // side do
      local x, y = column % 64, row % 64
      local at = start + 4 * (y % rows + x * rows + y // rows * rows * 64)
      words[#words + 1] = memory:read_u32(at)
    end
  end
  return string.pack(">" .. string.rep("I4", #words), table.unpack(words))
end

local function layers()
  local words = {}
  for address = REGISTERS, REGISTERS + 2 * COUNT - 2, 2 do words[#words + 1] = written[address] end
  return string.pack(">" .. string.rep("I2", COUNT), table.unpack(words)) .. tiles(1, 8) .. tiles(2, 16) .. tiles(3, 32)
end

-- What the hardware is going to have after a step, from what the game keeps of its registers, with the colors that it is going to show.
local OPENING = 16
local function write_next()
  local KEPT = 0xFF8000
  local word = function(at) return memory:read_u16(KEPT + at) end
  local seen = { [2] = word(0x18), [4] = word(0x1A), [6] = word(0x1C), [8] = word(0x1E), [10] = word(0x20), [0x66] = word(0x32) }
  for layer, height in ipairs({ 0x100, 0x300, 0x700 }) do
    local x, y = word(0x22 + 4 * (layer - 1)), word(0x24 + 4 * (layer - 1))
    seen[8 + 4 * layer] = x - 64 & 0xFFFF
    seen[10 + 4 * layer] = height - y & 0xFFFF
  end
  local kept = written
  written = {}
  for address = REGISTERS, REGISTERS + 2 * COUNT - 2, 2 do written[address] = seen[address - REGISTERS] or kept[address] end
  out:write(string.pack(">I4", frame), read(KEPT, 0x8000), read(0x708000, 0x2000), read(word(0x20) << 8, 0x1000), layers())
  written = kept
end

local function write_all()
  out:write(string.pack(">I4", frame), read(0xFF8000, 0x8000), read(0x708000, 0x2000), read(0x90C000, 0x1000), layers())
end

-- The game says there that the list of objects is ready, at the end of each step.
steps = memory:install_write_tap(0xFF8094, 0xFF8095, "list", function(_, data, mask)
  if data & mask & 0xFF == 0 then return end
  if attract then
    if attract > LOGOS and memory:read_u16(0xFF8000) == attract then
      if attract == OPENING then write_next() else write_all() end
    end
    return
  end
  if frame < FROM then return end
  local substate = memory:read_u16(SUBSTATE)
  if every then
    local COUNTER = 0xFF81CC
    if memory:read_u16(PART) ~= ENDING then return end
    if memory:read_u16(COUNTER) % every ~= 0 then return end
    local colors = written[REGISTERS + 10] << 8
    out:write(string.pack(">I4", frame), read(0xFF8000, 0x8000), read(0x708000, 0x2000), read(colors, 0x1000), layers())
    return
  end
  local is_fight = memory:read_u32(STATE) == FIGHT
  if talk then
    if not is_fight or substate ~= 2 and substate ~= 4 and substate ~= 0xC then return end
  elseif is_fight and substate >= 6 and substate ~= 0xE then
    return
  end
  out:write(string.pack(">I4", frame), read(0xFF8000, 0x8000), read(0x708000, 0x2000), read(0x90C000, 0x1000), layers())
end)

if attract then
  -- They go straight from the first picture to the one before the part.
  local NOW, WAY, TABLE, ROWS = 0xFF8000, 0xFF0E76, 0xFF0E77, 0xFF23BE
  local has_gone, has_come = attract == 8, false
  -- While the machine starts there are other numbers there.
  local FIRST = 505
  goes = emu.add_machine_frame_notifier(function()
    if frame < FIRST then return end
    local part = memory:read_u16(NOW)
    -- A logo has no objects, so it makes no list.
    if part == attract and part <= LOGOS then write_all() end
    if part == attract then has_come = true elseif has_come then machine:exit() end
    if has_gone or part ~= 8 or memory:read_u16(NOW + 4) == 0 then return end
    has_gone = true
    memory:write_u16(NOW, attract - 2)
    memory:write_u16(NOW + 4, 0)
    memory:write_u8(TABLE, 2 * ranking)
    memory:write_u8(WAY, 2 * ranking)
    if new then memory:write_u8(ROWS + 0x1D0 * ranking + 0x10 * (new - 1) + 0xC, new) end
  end)
end

if talk then
  local OPPONENT, QUOTE = 0xFF8114, 8
  local has_set, has_fought = false, false
  story = emu.add_machine_frame_notifier(function()
    if frame < FROM + 100 or memory:read_u16(PART) ~= GAME then return end
    if not has_set then
      has_set = true
      memory:write_u16(OPPONENT, talk)
    end
    has_fought = has_fought or memory:read_u32(STATE) == FIGHT
    if has_fought and memory:read_u16(0xFF8008) >= QUOTE then machine:exit() end
  end)
end

if every or foes then
  local BEATEN, OPPONENTS, FIGHTING, OVER = 0xFF8540, 0xFF0F82, 6, 6
  local has_beaten = false
  ending = emu.add_machine_frame_notifier(function()
    local part = memory:read_u16(PART)
    if not has_beaten and frame > FROM + 100 and part == GAME and memory:read_u16(0xFF8008) == FIGHTING then
      has_beaten = true
      local beaten = memory:read_u32(BEATEN)
      for i = 0, 8 do beaten = beaten | 1 << memory:read_u8(OPPONENTS + i) end
      memory:write_u32(BEATEN, beaten)
    end
    if every and part == ENDING and memory:read_u16(0xFF8008) >= OVER then machine:exit() end
  end)
end
