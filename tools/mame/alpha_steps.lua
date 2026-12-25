-- Plays a fight of Street Fighter Alpha 3 with two players that move at random, and writes the memory of the game
-- before each of its steps. tools/compare_alpha.sh runs it.
--
-- FN_OUT is the file, FN_SEED changes who plays and what they do, and FN_WHO says who plays, as in "3-4".
-- Each step has the picture (4 bytes) and the memory from 0xFF8000 (0x1400).

math.randomseed(tonumber(os.getenv("FN_SEED")))
local machine = manager.machine
local memory = machine.devices[":maincpu"].spaces["program"]
local out = assert(io.open(os.getenv("FN_OUT"), "wb"))
local fields = {}
for _, port in pairs(machine.ioport.ports) do
  for name, field in pairs(port.fields) do fields[name] = field end
end

local CHOOSING, CHOSEN, FIGHTING = 1500, 2300, 2500
local PLAYERS = { 0xFF8400, 0xFF8800 }
local CHARACTER, STYLE = 0x102, 0x132
-- The game shifts this when a step starts, and it is not in the middle of one that was interrupted.
local HISTORY = 0xFF8776
local WAYS = { "Left", "Right", "Up", "Down" }

-- With FN_BLOWS, they punch and kick too. With FN_HOLDS, one of them tries to hold the other one again and again.
local holds = (os.getenv("FN_HOLDS") or "") ~= ""
local blows = (os.getenv("FN_BLOWS") or "") ~= ""
local who = { (os.getenv("FN_WHO") or ""):match("^(%d+)-(%d+)$") }
local styles = {}
for player = 1, 2 do
  -- 18 to 20 are not for playing.
  local character = math.random(0, 28)
  who[player] = tonumber(who[player]) or (character > 17 and character + 3 or character)
  styles[player] = ({ 0, 1, 0xFF })[math.random(3)]
end

local frame = 0
local function press(name, from)
  if frame == from then fields[name]:set_value(1) elseif frame == from + 6 then fields[name]:set_value(0) end
end

-- What the one who holds is going to try, and how the other one answers.
local try = nil
local function hold()
  local one = PLAYERS[1 + tonumber(os.getenv("FN_SEED")) // 16 % 2]
  local pressed = { {}, {} }
  local mine, theirs = pressed[one == PLAYERS[1] and 1 or 2], pressed[one == PLAYERS[1] and 2 or 1]
  local other = one == PLAYERS[1] and PLAYERS[2] or PLAYERS[1]
  local x, y = memory:read_i16(one + 0x10), memory:read_i16(one + 0x14)
  local apart = memory:read_i16(other + 0x10) - x
  local toward, back = "Right", "Left"
  if apart < 0 then toward, back = back, toward end
  local in_air = memory:read_u8(one + 0x31) ~= 0
  local function is_idle(player) return memory:read_u32(player + 4) & 0x00FFFF00 == 0 end
  if not try then
    if not is_idle(one) or not is_idle(other) then return pressed end
    try = {
      from = frame, kind = math.random(4), kicks = math.random(2) == 1, back = math.random(2) == 1,
      answer = math.random(3), near = math.random(0x28, 0x48),
    }
  end
  local kick = try.kicks and 3 or 0
  local function press_two()
    mine[try.back and back or toward] = true
    mine["Button " .. 2 + kick] = true
    mine["Button " .. 3 + kick] = true
  end
  if not try.at then
    if try.kind > 2 then try.near = 0x58 end
    if math.abs(apart) > try.near then
      mine[toward] = true
    else
      try.at = frame
    end
  elseif try.kind > 2 then
    -- Both jump.
    if frame - try.at < 5 then
      mine.Up, theirs.Up, mine[toward] = true, true, true
    elseif in_air and frame - try.at > 5 + 4 * (try.kind - 2) and frame % 6 < 3 then
      press_two()
    end
  elseif frame - try.at < 4 then
    press_two()
    mine.Down = try.kind == 2
  end
  if try.at and frame - try.at > 4 and memory:read_u8(other + 5) == 6 then
    if try.answer == 1 and frame % 8 < 4 then
      theirs["Button " .. frame // 8 % 6 + 1] = true
      theirs[frame // 8 % 2 == 0 and "Left" or "Right"] = true
    elseif try.answer == 2 then
      theirs["Button 2"], theirs["Button 3"], theirs.Left = true, true, true
    end
  end
  if try.at and frame - try.at > 30 and is_idle(one) and is_idle(other) then try = nil end
  return pressed
end

subscription = emu.add_machine_frame_notifier(function()
  frame = frame + 1
  for i = 0, 3 do press("Coin 1", 1100 + 60 * i) end
  press("1 Player Start", 1400)
  press("2 Players Start", 1400)
  if holds and frame > FIGHTING then
    for player, pressed in ipairs(hold()) do
      for _, name in ipairs({ "Left", "Right", "Up", "Down" }) do
        fields["P" .. player .. " " .. name]:set_value(pressed[name] and 1 or 0)
      end
      for button = 1, 6 do
        local name = "Button " .. button
        fields["P" .. player .. " " .. name]:set_value(pressed[name] and 1 or 0)
      end
    end
    return
  end
  for player, address in ipairs(PLAYERS) do
    if frame > CHOOSING and frame < FIGHTING then
      memory:write_u8(address + CHARACTER, who[player])
      memory:write_u8(address + STYLE, styles[player])
    end
    if frame > CHOOSING and frame <= CHOSEN then
      fields["P" .. player .. " Button 1"]:set_value(frame < CHOSEN and frame // 20 % 2 or 0)
    end
    if blows and frame > FIGHTING and frame % 7 == 0 then
      -- One button at a time, and the stick somewhere at once, so that not many special moves come out.
      local pressed = math.random(12)
      for button = 1, 6 do
        fields["P" .. player .. " Button " .. button]:set_value(button == pressed and 1 or 0)
      end
      local side = math.random(4)
      fields["P" .. player .. " Left"]:set_value(side == 1 and 1 or 0)
      fields["P" .. player .. " Right"]:set_value(side == 2 and 1 or 0)
      if side < 3 then
        fields["P" .. player .. " Up"]:set_value(0)
        fields["P" .. player .. " Down"]:set_value(math.random(3) == 1 and 1 or 0)
      end
    elseif frame > FIGHTING and frame % 5 == 0 then
      for way, often in ipairs({ 2, 2, 5, 5 }) do
        if math.random(3) == 1 then
          fields["P" .. player .. " " .. WAYS[way]]:set_value(math.random(often) == 1 and 1 or 0)
        end
      end
    end
  end
end)

tap = memory:install_write_tap(HISTORY, HISTORY + 1, "steps", function()
  if frame < FIGHTING then return end
  local bytes = { string.pack(">I4", frame) }
  for address = 0xFF8000, 0xFF93FE, 2 do
    bytes[#bytes + 1] = string.pack(">I2", memory:read_u16(address))
  end
  out:write(table.concat(bytes))
end)
