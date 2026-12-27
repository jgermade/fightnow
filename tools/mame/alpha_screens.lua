-- Writes what Street Fighter Alpha 3 has after every step of the screens around the fights: the picture, the memory, the list of objects
-- and the colors. A player starts a game against the computer with somebody (FN_WHO) and a style (FN_STYLE). Unless FN_QUIET is set, they
-- press a button now and then, which makes the screens go on, and win the fights soon.
local machine = manager.machine
local memory = machine.devices[":maincpu"].spaces["program"]
local fields = {}
for _, port in pairs(machine.ioport.ports) do
  for name, field in pairs(port.fields) do fields[name] = field end
end
local out = assert(io.open(os.getenv("FN_OUT"), "wb"))
local who, style = tonumber(os.getenv("FN_WHO") or ""), tonumber(os.getenv("FN_STYLE") or "")
local is_quiet = (os.getenv("FN_QUIET") or "") ~= ""

-- When the game has already started, in pictures, and while a character is chosen.
local FROM, CHOSEN = 1440, 1700
local STATE, SUBSTATE = 0xFF8008, 0xFF800C
local FIGHT = 0x00060000
local PLAYERS = { 0xFF8400, 0xFF8800 }
local frame = 0

local function press(name, is_down) fields[name]:set_value(is_down and 1 or 0) end
local function tap(name, from)
  if frame == from then press(name, true) elseif frame == from + 6 then press(name, false) end
end

controls = emu.add_machine_frame_notifier(function()
  frame = frame + 1
  for i = 0, 3 do tap("Coin 1", 1100 + 60 * i) end
  tap("1 Player Start", 1400)
  local state = memory:read_u32(STATE)
  if frame > FROM and frame < CHOSEN then
    if who then memory:write_u8(PLAYERS[1] + 0x102, who) end
    if style then memory:write_u8(PLAYERS[1] + 0x132, style) end
  end
  if not is_quiet and frame > FROM + 10 then
    if frame % 40 == 0 and state ~= FIGHT then press("P1 Button 1", true)
    elseif frame % 40 == 4 then press("P1 Button 1", false) end
  end
  if state == FIGHT and memory:read_u16(SUBSTATE) == 6 then
    local health = PLAYERS[2] + 0x50
    if memory:read_i16(health) > 8 then
      memory:write_u16(health, 4)
      memory:write_u16(health + 2, 4)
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

-- The game says there that the list of objects is ready, at the end of each step.
steps = memory:install_write_tap(0xFF8094, 0xFF8095, "list", function(_, data, mask)
  if frame < FROM or data & mask & 0xFF == 0 then return end
  local substate = memory:read_u16(SUBSTATE)
  if memory:read_u32(STATE) == FIGHT and substate >= 6 and substate ~= 0xE then return end
  out:write(string.pack(">I4", frame), read(0xFF8000, 0x8000), read(0x708000, 0x2000), read(0x90C000, 0x1000))
end)
