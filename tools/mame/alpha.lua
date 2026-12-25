-- Plays a fight of Street Fighter Alpha 3 with two players that press buttons at random, and writes
-- what each one is doing and what the game draws. tools/compare_alpha.sh runs it.
--
-- FN_OUT is the file, and FN_SEED changes who plays and what they do. Each moment has, in this order: the frame (4 bytes),
-- the memory of both players (0x800), their colors (0x140), and the two lists of objects (0x4000).

local seed = tonumber(os.getenv("FN_SEED"))
math.randomseed(seed)
local machine = manager.machine
local memory = machine.devices[":maincpu"].spaces["program"]
local out = assert(io.open(os.getenv("FN_OUT"), "wb"))
local fields = {}
for _, port in pairs(machine.ioport.ports) do
  for name, field in pairs(port.fields) do fields[name] = field end
end

local AREAS = { { 0xFF8400, 0x800 }, { 0x90C000, 0x140 }, { 0x700000, 0x2000 }, { 0x708000, 0x2000 } }
local CHOOSING, FIGHTING = 1500, 2600
local frame = 0
-- With FN_WHO, these two play, by number, whatever is chosen.
local who = { (os.getenv("FN_WHO") or ""):match("^(%d+)-(%d+)$") }

local function press(name, from)
  if frame == from then fields[name]:set_value(1) elseif frame == from + 6 then fields[name]:set_value(0) end
end

local function write()
  local bytes = { string.pack(">I4", frame) }
  for _, area in ipairs(AREAS) do
    for address = area[1], area[1] + area[2] - 2, 2 do
      bytes[#bytes + 1] = string.pack(">I2", memory:read_u16(address))
    end
  end
  out:write(table.concat(bytes))
end

subscription = emu.add_machine_frame_notifier(function()
  frame = frame + 1
  for i = 0, 3 do press("Coin 1", 1100 + 60 * i) end
  press("1 Player Start", 1400)
  press("2 Players Start", 1400)
  if frame > CHOOSING and frame % 6 == 0 then
    -- They move for a while before choosing.
    local often = frame < CHOOSING + 200 and 60 or 7
    for player = 1, 2 do
      for _, way in ipairs({ "Left", "Right", "Up", "Down" }) do
        fields["P" .. player .. " " .. way]:set_value(math.random(4) == 1 and 1 or 0)
      end
      for button = 1, 6 do
        fields["P" .. player .. " Button " .. button]:set_value(math.random(often) == 1 and 1 or 0)
      end
    end
  end
  if who[1] and frame > CHOOSING and frame < FIGHTING then
    for i = 1, 2 do memory:write_u8(0xFF8502 + 0x400 * (i - 1), tonumber(who[i])) end
  end
  if frame > FIGHTING and frame % 13 == 0 then write() end
end)
