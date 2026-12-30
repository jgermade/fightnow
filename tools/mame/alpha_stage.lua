-- Plays a fight of Street Fighter Alpha 3 in a stage, and writes what the stage does and what is drawn of it.
-- tools/compare_alpha.sh runs it.
--
-- FN_OUT is the file, FN_SEED changes who plays and what they do, and FN_STAGE is the number of the stage, from 0 to 31.
-- With FN_LIFE the second player has that health left after a while, so that the fight ends. FN_MODE changes the way of playing when
-- the stage is chosen: 0 for one player, 8 for another one that changes some of the stages, and otherwise it is 10.
-- Each step has the size of the record (4 bytes) and the picture (4 bytes). Then, 2 bytes for each one of these: the random number with
-- which the layers were moved, and the one with which the things of the stage were; what was counted then (0xFF8080), whether something
-- did not move (0xFF8125 and 0xFF8134), whether the fight was over (0xFF8107 and 0xFF811C), where the players were and the way of playing. After them comes
-- what was left: the memory from 0xFF8000 (0x400) and from 0xFFC000 (0x800), and the colors (0x1000). Some of them also have the
-- tiles from 0x900000 (0xC000), those from 0x90E000 (0x2000) and those from 0x914000 (0x4000).
local seed = tonumber(os.getenv("FN_SEED"))
local stage = tonumber(os.getenv("FN_STAGE"))
local life = tonumber(os.getenv("FN_LIFE") or "")
local mode = tonumber(os.getenv("FN_MODE") or "")
math.randomseed(seed)
local machine = manager.machine
local memory = machine.devices[":maincpu"].spaces["program"]
local out = assert(io.open(os.getenv("FN_OUT"), "wb"))
local fields = {}
for _, port in pairs(machine.ioport.ports) do
  for name, field in pairs(port.fields) do fields[name] = field end
end

local CHOOSING, CHOSEN, FIGHTING = 1500, 1800, 2500
local WHO, STAGE, COUNTER, SHAKE = 0xFF8502, 0xFF8100, 0xFF80B4, 0xFF814E
local RANDOM, PICTURE = 0xFF80AE, 0xFF8080
local MODE, HEALTH = 0xFF8090, 0xFF8850
local WAYS = { "Left", "Right", "Up", "Down" }
local frame, steps = 0, 0
local layers, things = nil, nil
local who = {}
for player = 1, 2 do
  who[player] = math.random(0, 27)
  if who[player] > 17 then who[player] = who[player] + 3 end
end

local function press(name, from)
  if frame == from then fields[name]:set_value(1) elseif frame == from + 6 then fields[name]:set_value(0) end
end

local function read(from, size)
  local words = {}
  for address = from, from + size - 2, 2 do words[#words + 1] = memory:read_u16(address) end
  local parts = {}
  for at = 1, #words, 64 do
    local last = math.min(at + 63, #words)
    parts[#parts + 1] = string.pack(">" .. string.rep("I2", last - at + 1), table.unpack(words, at, last))
  end
  return table.concat(parts)
end

subscription = emu.add_machine_frame_notifier(function()
  frame = frame + 1
  for i = 0, 3 do press("Coin 1", 1100 + 60 * i) end
  press("1 Player Start", 1400)
  press("2 Players Start", 1400)
  if life and frame == 2700 then memory:write_u16(HEALTH, life) end
  for player = 1, 2 do
    local side = "P" .. player .. " "
    if frame > CHOOSING and frame < FIGHTING then memory:write_u8(WHO + 0x400 * (player - 1), who[player]) end
    if frame > CHOOSING and frame <= CHOSEN then
      fields[side .. "Button 1"]:set_value(frame < CHOSEN and frame // 20 % 2 or 0)
    elseif frame > FIGHTING and frame % 12 == 0 then
      -- They go from one end to the other, and jump.
      local to = (frame // 180 + (player == 1 and seed or 0)) % 3
      fields[side .. "Left"]:set_value(to == 0 and 1 or 0)
      fields[side .. "Right"]:set_value(to == 1 and 1 or 0)
      fields[side .. "Up"]:set_value(math.random(4) == 1 and 1 or 0)
      for button = 1, 6 do
        fields[side .. "Button " .. button]:set_value(math.random(20) == 1 and 1 or 0)
      end
    end
  end
end)

choice = memory:install_write_tap(STAGE, STAGE + 1, "stage", function(_, _, mask)
  if frame > CHOOSING and mask == 0xFFFF then
    if mode then memory:write_u16(MODE, mode) end
    return 2 * stage
  end
end)

-- The loop of the things of the stage starts by writing how many there can be. It is not the only one that does.
loop = memory:install_write_tap(COUNTER, COUNTER + 1, "loop", function(_, data, mask)
  if mask ~= 0x00FF or data & 0xFF ~= 0x10 or not layers then return end
  local function bytes(high, low) return memory:read_u8(high) << 8 | memory:read_u8(low) end
  things = string.pack(">I2I2I2I2I2I2I2I2", layers, memory:read_u16(RANDOM), memory:read_u16(PICTURE),
    bytes(0xFF8125, 0xFF8134), bytes(0xFF8107, 0xFF811C), memory:read_u16(0xFF8410), memory:read_u16(0xFF8810), memory:read_u16(MODE))
end)

-- And the layers start by writing how much the picture shakes. What is there then is what the step before left.
tap = memory:install_write_tap(SHAKE, SHAKE + 1, "steps", function()
  if frame < CHOOSING then return end
  if things then
    local record = {
      string.pack(">I4", frame), things, read(0xFF8000, 0x400), read(0xFFC000, 0x800), read(0x90C000, 0x1000),
    }
    if steps % 64 == 0 then
      record[#record + 1] = read(0x900000, 0xC000)
      record[#record + 1] = read(0x90E000, 0x2000)
      record[#record + 1] = read(0x914000, 0x4000)
    end
    steps = steps + 1
    local bytes = table.concat(record)
    out:write(string.pack(">I4", #bytes), bytes)
  end
  layers, things = memory:read_u16(RANDOM), nil
end)
