-- Plays a fight of Street Fighter Alpha 3 as alpha_stage.lua does, and writes some of its pictures with all that the video hardware had.
-- tools/compare_alpha.sh runs it.
--
-- FN_OUT is the file, FN_SEED changes who plays and what they do, FN_STAGE is the number of the stage and FN_EVERY says how
-- many pictures there are between two of those that are written. Each one has its number (4 bytes), the registers from 0x804100 (0x40),
-- those from 0x804140 (0x40), those of the objects from 0x400000 (0x10), all the tiles and colors from 0x900000 (0x30000),
-- both lists of objects (0x4000), those that there were one and two pictures before (0x8000) and its pixels (384 by 224, 4 bytes for each one).
local seed = tonumber(os.getenv("FN_SEED"))
local stage = tonumber(os.getenv("FN_STAGE"))
local every = tonumber(os.getenv("FN_EVERY") or "101")
math.randomseed(seed)
local machine = manager.machine
local memory = machine.devices[":maincpu"].spaces["program"]
local screen = machine.screens[":screen"]
local out = assert(io.open(os.getenv("FN_OUT"), "wb"))
local fields = {}
for _, port in pairs(machine.ioport.ports) do
  for name, field in pairs(port.fields) do fields[name] = field end
end

local CHOOSING, CHOSEN, FIGHTING, WRITING = 1500, 1800, 2500, 1900
local WHO, STAGE = 0xFF8502, 0xFF8100
local REGISTERS = { { 0x804100, 0x80 }, { 0x400000, 0x10 } }
local frame = 0
local who, written = {}, {}
-- Not a local one: nothing else keeps them.
taps = {}
for player = 1, 2 do
  who[player] = math.random(0, 27)
  if who[player] > 17 then who[player] = who[player] + 3 end
end

-- They can only be written.
for _, area in ipairs(REGISTERS) do
  for address = area[1], area[1] + area[2] - 2, 2 do written[address] = 0 end
  taps[#taps + 1] = memory:install_write_tap(area[1], area[1] + area[2] - 1, "registers", function(address, data, mask)
    written[address] = written[address] & ~mask | data & mask
  end)
end

local function read(from, size)
  local parts = {}
  for start = from, from + size - 1, 128 do
    local words = {}
    for address = start, math.min(start + 128, from + size) - 2, 2 do
      words[#words + 1] = memory:read_u16(address)
    end
    parts[#parts + 1] = string.pack(">" .. string.rep("I2", #words), table.unpack(words))
  end
  return table.concat(parts)
end

local function press(name, from)
  if frame == from then fields[name]:set_value(1) elseif frame == from + 6 then fields[name]:set_value(0) end
end

-- What the hardware had goes with the picture after it.
local before = nil
local lists = {}
subscription = emu.add_machine_frame_notifier(function()
  frame = frame + 1
  if before then
    out:write(before, (screen:pixels()))
    before = nil
  end
  if frame % every >= every - 2 then lists[every - frame % every] = read(0x700000, 0x2000) .. read(0x708000, 0x2000) end
  if frame > WRITING and frame % every == 0 then
    local parts = { string.pack(">I4", frame) }
    for _, area in ipairs(REGISTERS) do
      for address = area[1], area[1] + area[2] - 2, 2 do parts[#parts + 1] = string.pack(">I2", written[address]) end
    end
    parts[#parts + 1] = read(0x900000, 0x30000)
    parts[#parts + 1] = read(0x700000, 0x2000)
    parts[#parts + 1] = read(0x708000, 0x2000)
    parts[#parts + 1] = lists[1] .. lists[2]
    before = table.concat(parts)
  end
  for i = 0, 3 do press("Coin 1", 1100 + 60 * i) end
  press("1 Player Start", 1400)
  press("2 Players Start", 1400)
  for player = 1, 2 do
    local side = "P" .. player .. " "
    if frame > CHOOSING and frame < FIGHTING then memory:write_u8(WHO + 0x400 * (player - 1), who[player]) end
    if frame > CHOOSING and frame <= CHOSEN then
      fields[side .. "Button 1"]:set_value(frame < CHOSEN and frame // 20 % 2 or 0)
    elseif frame > FIGHTING and frame % 12 == 0 then
      local to = (frame // 180 + (player == 1 and seed or 0)) % 3
      fields[side .. "Left"]:set_value(to == 0 and 1 or 0)
      fields[side .. "Right"]:set_value(to == 1 and 1 or 0)
      fields[side .. "Up"]:set_value(math.random(4) == 1 and 1 or 0)
      for button = 1, 6 do
        fields[side .. "Button " .. button]:set_value(math.random(12) == 1 and 1 or 0)
      end
    end
  end
end)

choice = memory:install_write_tap(STAGE, STAGE + 1, "stage", function(_, _, mask)
  if frame > CHOOSING and mask == 0xFFFF then return 2 * stage end
end)
