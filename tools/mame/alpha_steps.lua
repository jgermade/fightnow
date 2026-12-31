-- Plays a fight of Street Fighter Alpha 3 with two players that move at random, and writes the memory of the game
-- before each of its steps. tools/compare_alpha.sh runs it.
--
-- FN_OUT is the file, FN_SEED changes who plays and what they do, and FN_WHO says who plays, as in "3-4".
-- Each step has the picture (4 bytes) and the memory from 0xFF8000 (0x1400). Then comes what is needed of
-- the 24 projectiles that there can be, 30 bytes for each one: see SHOT.
-- In the end there are the places for new ones of each player: how many there are, and where the next 12 are.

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
-- With FN_MOVES, they do the motions of the special moves, with the meter full.
local moves = (os.getenv("FN_MOVES") or "") ~= ""
local blows = (os.getenv("FN_BLOWS") or "") ~= ""
-- With FN_MATCH, there are whole matches. If it is "time", the rounds end by the clock.
local match = os.getenv("FN_MATCH") or ""
match = match ~= "" and match
-- With FN_LAST, the second round of a match is the last one that it can have, or the first one with FN_POSE.
local is_last = (os.getenv("FN_LAST") or "") ~= ""
local since, round = 0, 0
local frame = 0
-- With FN_ARCADE, the second player is the computer. FN_LEVEL is how well it plays, from 0 to 31.
local arcade = (os.getenv("FN_ARCADE") or "") ~= ""
-- What the game thinks of how the player does, from 0 to 255.
local RANK = 0xFF22EC
-- With FN_FOES, it is the last fight but one of a story, in which some characters have *Juni* and *Juli* at once.
local foes = (os.getenv("FN_FOES") or "") ~= ""
local OPPONENT, ALMOST_LAST = 0xFF8114, 9
-- With FN_PAIR, the first two are together against one, as with LK+MK+HK. The computer moves the second one, but if it is "two". The seed
-- says who they fight against.
local pair = os.getenv("FN_PAIR") or ""
pair = pair ~= "" and pair
local PAIR, BEATEN = 0xFF8168, 0x140
local level = tonumber(os.getenv("FN_LEVEL") or "")
-- With FN_LIFE, the first player starts the fight with little health, to see how the others win.
local life = tonumber(os.getenv("FN_LIFE") or "")
-- With FN_POSE, the second player does nothing and has almost no health, and the first one wins and then holds that button, from 1 to 6, to
-- choose how to celebrate it. With 0 it is the clock that ends the round.
local pose = tonumber(os.getenv("FN_POSE") or "")
local CLOCK = 0xFF8109
-- It ends when the next round is going to start.
local has_ended = false
local function is_celebrated()
  if not pose then return false end
  has_ended = has_ended or frame > FIGHTING and memory:read_u16(0xFF800C) >= 8
  return has_ended and memory:read_u32(PLAYERS[1] + 4) == 0
end
local who = { (os.getenv("FN_WHO") or ""):match("^(%d+)-(%d+)$") }
-- With FN_SECRET, how each player plays, as with the buttons of the start: 0 for nothing, 1 for LP+LK, 2 for MP+MK, 3 for HP+HK and 4 for
-- the three punches.
local secrets = os.getenv("FN_SECRET") or ""
local styles = {}
for player = 1, 2 do
  -- 18 to 20 are not for playing.
  local character = math.random(0, 28)
  who[player] = tonumber(who[player]) or (character > 17 and character + 3 or character)
  styles[player] = ({ 0, 1, 0xFF })[math.random(3)]
  -- With FN_STYLE, always that one: 0 is A, 1 is V, and 255 is X.
  styles[player] = tonumber(os.getenv("FN_STYLE") or "") or styles[player]
end

local function press(name, from)
  if frame == from then fields[name]:set_value(1) elseif frame == from + 6 then fields[name]:set_value(0) end
end

-- The motions, as in a keypad for who looks to the right. 0 is no button, P a punch, K a kick, A all of the punches, L all
-- of the kicks, B a punch and a kick, S the start button, p and h a weak and a strong punch, k and j a weak and a strong kick, m a medium punch, ! a longer time,
-- and a comma some time. With FN_MOTIONS, only those that it has, with spaces between them.
local MOTIONS = {
  "236P", "236K", "214P", "214K", "623P", "623K", "421P", "421K", "632P", "412P", "412K", "1236P", "1239P", "2369P",
  "2369K", "41236P", "41236K", "63214P", "63214K", "623A", "421A", "623L", "421L", "23623P", "23623K", "23623P",
  "23623K", "21421P", "21421K", "236236P", "214214P", "632143214P", "632143214K", "412361236P", "236S", "214S",
  "236236S", "214214S", "8624P", "8624K", "86248624P", "4268P", "4268K", "2!8P", "2!8K", "4!6P", "4!6K", "4!3P",
  "4!3K", "1!6K", "1!646P", "1!646K", "1!319K", "656P", "5A", "5L", "PPPPPP", "KKKKKK", "5S", "5B", "4!4A5", "4!4L5",
  "28", "6B", "pp6kh",
}
if os.getenv("FN_MOTIONS") then
  MOTIONS = {}
  for motion in os.getenv("FN_MOTIONS"):gmatch("%S+") do table.insert(MOTIONS, motion) end
end
local STICKS = {
  ["1"] = { -1, -1 }, ["2"] = { 0, -1 }, ["3"] = { 1, -1 }, ["4"] = { -1, 0 }, ["5"] = { 0, 0 }, ["6"] = { 1, 0 },
  ["7"] = { -1, 1 }, ["8"] = { 0, 1 }, ["9"] = { 1, 1 },
}
local doing = { {}, {} }
local function move(player)
  local now = doing[player]
  local address = PLAYERS[player]
  if not now.motion or now.at > #now.motion then
    -- Sometimes in the air, sometimes after a usual blow, and more often one that has been chosen for the whole fight.
    local motion = MOTIONS[math.random(#MOTIONS)]
    local before = ({ "", "", "", "", "9555", "9!", "8!", "7!", "K", "2P", "5!", "6!" })[math.random(12)]
    now.motion, now.at, now.left, now.stick, now.held = before .. motion, 0, 0, { 0, 0 }, {}
  end
  now.left = now.left - 1
  if now.left <= 0 then
    now.at = now.at + 1
    local what = now.motion:sub(now.at, now.at)
    now.left, now.held = math.random(1, 4), {}
    if STICKS[what] then
      now.stick = STICKS[what]
    elseif what == "!" then
      now.left = 66
    elseif what == "," then
      now.left = math.random(3, 30)
    elseif what ~= "" then
      now.left = 3
      local one = math.random(3)
      local all = {
        P = { one }, K = { 3 + one }, A = { 1, 2, 3 }, L = { 4, 5, 6 }, B = { one, 3 + one }, S = { 7 },
        p = { 1 }, m = { 2 }, h = { 3 }, k = { 4 }, j = { 6 },
      }
      for _, button in ipairs(all[what]) do now.held[button] = true end
    end
  end
  local x, y = table.unpack(now.stick)
  if memory:read_u8(address + 0x2C9) == 0 then x = -x end
  local side = "P" .. player .. " "
  fields[side .. "Left"]:set_value(x < 0 and 1 or 0)
  fields[side .. "Right"]:set_value(x > 0 and 1 or 0)
  fields[side .. "Up"]:set_value(y > 0 and 1 or 0)
  fields[side .. "Down"]:set_value(y < 0 and 1 or 0)
  for button = 1, 6 do fields[side .. "Button " .. button]:set_value(now.held[button] and 1 or 0) end
  fields[player == 1 and "1 Player Start" or "2 Players Start"]:set_value(now.held[7] and 1 or 0)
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
  -- They do not come in, so the fight starts sooner.
  if pair and memory:read_u32(0xFF8008) == 0x00060000 and memory:read_u16(0xFF800C) == 6 then
    FIGHTING = math.min(FIGHTING, frame)
  end
  press("1 Player Start", 1400)
  if not arcade or pair == "two" then press("2 Players Start", 1400) end
  if pair and frame > 1410 and frame < CHOSEN and memory:read_u16(0xFF8004) == 2 then
    local BEFORE = { 0, 0x20, 0x24, 0x200024, 0x10200024, 0x10200824 }
    memory:write_u8(PAIR, 1)
    for _, address in ipairs(PLAYERS) do
      memory:write_u32(address + BEATEN, BEFORE[tonumber(os.getenv("FN_SEED")) % 6 + 1])
    end
  end
  -- The game looks at how the player does, and changes this.
  if level and frame > CHOOSING then memory:write_u16(RANK, 8 * level) end
  if life and frame > FIGHTING - 60 and frame < FIGHTING - 1 then
    memory:write_u16(PLAYERS[1] + 0x50, life)
    memory:write_u16(PLAYERS[1] + 0x52, life)
  end
  if pose and frame > FIGHTING - 60 and frame < FIGHTING - 1 then
    memory:write_u16(PLAYERS[2] + 0x50, 0)
    memory:write_u16(PLAYERS[2] + 0x52, 0)
    if pose == 0 then memory:write_u8(CLOCK, 2) end
    if is_last then
      memory:write_u16(0xFF8102, 3)
      memory:write_u8(0xFF8143, 1)
      -- They have won one each.
      for _, player in ipairs({ PLAYERS[1], PLAYERS[2] }) do memory:write_u8(player + 0x126, 1) end
    end
  end
  if pose and frame > FIGHTING then
    local has_won = memory:read_i16(PLAYERS[2] + 0x50) < 0
    -- Kicks with the stick down, from near.
    local apart = memory:read_i16(PLAYERS[2] + 0x10) - memory:read_i16(PLAYERS[1] + 0x10)
    -- In the last one, the other one is pushed near the wall before, and so they are nearer at the end.
    local is_near = math.abs(apart) < 0x48 and frame > FIGHTING + (is_last and 110 or 0)
    fields["P1 Right"]:set_value(pose > 0 and not has_won and not is_near and 1 or 0)
    fields["P1 Down"]:set_value(pose > 0 and not has_won and is_near and 1 or 0)
    for button = 1, 6 do
      local hits = button == 5 and is_near and frame % 40 < 3
      fields["P1 Button " .. button]:set_value((has_won and button == pose or not has_won and pose > 0 and hits) and 1 or 0)
    end
    return
  end
  if foes and frame > CHOOSING and frame < CHOSEN then memory:write_u16(OPPONENT, ALMOST_LAST) end
  -- In whole matches, who has to lose each round has little life after a while. Or there is little time.
  if match then
    local loser = PLAYERS[({ 2, 1, 2 })[round % 3 + 1]]
    if memory:read_u32(0xFF8008) == 0x00060000 and memory:read_u16(0xFF800C) == 6 then
      since = since + 1
      if match == "time" then
        if since == 240 then memory:write_u8(0xFF8128, 3) end
      elseif since > 240 and memory:read_i16(loser + 0x50) > 8 then
        memory:write_u16(loser + 0x50, 4)
        memory:write_u16(loser + 0x52, 4)
      end
    elseif since > 0 then
      since, round = 0, round + 1
      -- As if there had been some draws, so that the next round is the one that decides.
      if is_last then memory:write_u16(0xFF8102, 2) end
    end
  end
  if moves and frame > FIGHTING then
    -- The other one only moves in some of the fights.
    move(1)
    local are_special = 0
    for _, address in ipairs(PLAYERS) do
      -- While they do one, which is not compared, as this changes the memory.
      if memory:read_u32(address + 4) & 0x00FFFF00 == 0x000E00 then
        are_special = are_special + 1
        if not pair then memory:write_u16(address + 0x11E, 0x90) end
      end
    end
    -- Those who are together share it.
    if pair and are_special == 2 then
      for _, address in ipairs(PLAYERS) do memory:write_u16(address + 0x11E, 0x90) end
    end
    if pair == "two" or not arcade and tonumber(os.getenv("FN_SEED")) % 2 == 0 then move(2) end
    return
  end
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
      local secret = tonumber(secrets:sub(player, player)) or 0
      if secret > 0 then memory:write_u8(address + ({ 0x131, 0x15A, 0x15E, 0x14B })[secret], 1) end
      if moves then memory:write_u16(address + 0x11E, 0x90) end
    end
    if arcade and pair ~= "two" and player == 2 and frame >= CHOOSING then break end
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

-- With FN_WHOLE, everything: all the memory of the game (0x8000), the list of objects that the step before has left (0x2000), and the
-- colors of the objects (0x400). It starts before the first round does. The list is empty if that step has not drawn anything.
if (os.getenv("FN_WHOLE") or "") ~= "" then
  -- With the three punches there is less before the fight.
  local STARTS = pose and FIGHTING or secrets:find("4") and 1600 or 1850
  -- With FN_INTROS, only from when the players come in until the first round starts.
  local intros = (os.getenv("FN_INTROS") or "") ~= ""
  local FIGHT, OPENING, GOES = 0xFF8008, 4, 6
  local after = 0
  local function is_out()
    if not intros then return frame < STARTS end
    local phase = memory:read_u16(FIGHT + 4)
    if memory:read_u32(FIGHT) ~= 0x00060000 or phase < OPENING then return true end
    if phase >= GOES then after = after + 1 end
    if after > 8 then machine:exit() end
    return false
  end
  -- It is not zero from when a list is done until it is shown.
  local DONE = 0xFF8094
  local EMPTY = string.pack(">I4", 0x8000) .. string.rep("\0", 0x1FFC)
  local list = EMPTY
  local function read(from, size)
    local parts = {}
    for start = from, from + size - 2, 256 do
      local words = {}
      for address = start, start + 254, 2 do words[#words + 1] = memory:read_u16(address) end
      parts[#parts + 1] = string.pack(">" .. string.rep("I2", #words), table.unpack(words))
    end
    return table.concat(parts)
  end
  done = memory:install_write_tap(DONE, DONE + 1, "list", function(_, data, mask)
    if (intros or frame >= STARTS) and mask & 0xFF ~= 0 and data & 0xFF ~= 0 then list = read(0x708000, 0x2000) end
  end)
  -- Whether the step has made the next picture all white, which is forgotten before the next step. It is left in the place that says it.
  local NOW, NEXT, WHITE = 0xFF8048, 0xFF8020, 0x9280
  local whitens = false
  whites = memory:install_write_tap(NOW, NOW + 1, "whites", function(_, data)
    if data == WHITE and memory:read_u16(NEXT) ~= WHITE then whitens = true end
  end)
  tap = memory:install_write_tap(HISTORY, HISTORY + 1, "steps", function()
    local now = string.pack(">I2", whitens and WHITE or 0)
    whitens = false
    if is_out() then return end
    if is_celebrated() then machine:exit() end
    local all = read(0xFF8000, 0x8000)
    out:write(string.pack(">I4", frame), all:sub(1, NOW - 0xFF8000), now, all:sub(NOW - 0xFF8000 + 3), list, read(0x90C000, 0x400))
    list = EMPTY
  end)
  return
end

-- Of a projectile: what it does, to where it looks, its place, its frame, its steps, its speeds, how many times it can
-- hit, its number and its damage. They are words, because the last two are next to others.
local SHOTS, SHOT_SIZE = 0xFF9400, 0x100
local FREE = 0xFFEE84
local SHOT = { 0x00, 0x02, 0x04, 0x06, 0x0A, 0x10, 0x12, 0x14, 0x16, 0x1C, 0x1E, 0x32, 0x50, 0x72, 0xCC }

-- With FN_ASKS, also what the step has asked the sound board for (how many times, and up to 8 of 12 bytes), and what is
-- seen for a while in each one of its 32 places: whether it is there, which one it is, its column and its row.
local asks = (os.getenv("FN_ASKS") or "") ~= ""
local QUEUE, NEXT, EFFECTS = 0xFFDE80, 0xFFEE80, 0xFFB000
local next_ask
-- Before the first step: the places that are free, from the next one, and what is after the point in the column, the row and the speed
-- that the last one has left in each place.
local EFFECT_LIST, FREE_EFFECTS = 0xFFEE8A, 0xFFEEB9
local function first_asks()
  local count, list = memory:read_u8(FREE_EFFECTS), 0xFF0000 | memory:read_u16(EFFECT_LIST)
  local bytes = {}
  for one = 0, 31 do
    bytes[#bytes + 1] = string.char(one < count and ((memory:read_u16(list + 2 * one) - (EFFECTS & 0xFFFF)) // 0x80) or 0xFF)
  end
  for effect = 0, 31 do
    for _, at in ipairs({ 0x12, 0x16, 0x42 }) do
      bytes[#bytes + 1] = string.pack(">I2", memory:read_u16(EFFECTS + 0x80 * effect + at))
    end
  end
  return table.concat(bytes)
end
local function add_asks(bytes)
  local place = memory:read_u16(NEXT)
  local all = {}
  while next_ask and next_ask ~= place and #all < 8 do
    local words = {}
    for at = 0, 10, 2 do words[#words + 1] = memory:read_u16(QUEUE + next_ask + at) end
    all[#all + 1] = string.pack(">I2I2I2I2I2I2", table.unpack(words))
    next_ask = (next_ask + 0x10) & 0xFF0
  end
  next_ask = place
  bytes[#bytes + 1] = string.pack(">I2", #all) .. table.concat(all) .. string.rep("\0", 12 * (8 - #all))
  for effect = 0, 31 do
    for _, at in ipairs({ 0, 2, 0x10, 0x14 }) do
      bytes[#bytes + 1] = string.pack(">I2", memory:read_u16(EFFECTS + 0x80 * effect + at))
    end
  end
end

tap = memory:install_write_tap(HISTORY, HISTORY + 1, "steps", function()
  -- With the computer they never are still at once, so it starts before.
  if pair and memory:read_u8(0xFF8C00 + CHARACTER) == 10 then memory:write_u8(0xFF8C00 + 0x15D, 1) end
  local is_opening = pair and memory:read_u32(0xFF8008) == 0x00060000 and memory:read_u16(0xFF800C) // 4 == 1
  if frame < FIGHTING and not is_opening then return end
  if is_celebrated() then machine:exit() end
  local bytes = { string.pack(">I4", frame) }
  for address = 0xFF8000, 0xFF93FE, 2 do
    bytes[#bytes + 1] = string.pack(">I2", memory:read_u16(address))
  end
  for shot = 0, 23 do
    for _, offset in ipairs(SHOT) do
      bytes[#bytes + 1] = string.pack(">I2", memory:read_u16(SHOTS + SHOT_SIZE * shot + offset))
    end
  end
  for player = 0, 1 do
    bytes[#bytes + 1] = string.pack(">I2", memory:read_u8(FREE + 0x32 + player))
    local list = 0xFF0000 | memory:read_u16(FREE + 2 * player)
    for one = 0, 11 do bytes[#bytes + 1] = string.pack(">I2", memory:read_u16(list + 2 * one)) end
  end
  if asks then
    if not next_ask then table.insert(bytes, 1, first_asks()) end
    add_asks(bytes)
  end
  out:write(table.concat(bytes))
end)
