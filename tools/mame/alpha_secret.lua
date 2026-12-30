-- Plays a secret way of Alpha 3 from the title: FN_MODE=4 survival, 5 two against one; FN_TWO=1 a second person; FN_JUMP a mask (decimal) of
-- who is already beaten; FN_LOSE=1 loses; FN_FROM, FN_TO, FN_EVERY and FN_NEAR="a-b c-d" say which pictures are kept.
local machine=manager.machine; local memory=machine.devices[":maincpu"].spaces["program"]
local fields={} for _,p in pairs(machine.ioport.ports) do for n,f in pairs(p.fields) do fields[n]=f end end
local MODE=os.getenv("FN_MODE") or "4"; local two=(os.getenv("FN_TWO") or "")~=""
local from,to,every=tonumber(os.getenv("FN_FROM") or "1390"),tonumber(os.getenv("FN_TO") or "9000"),tonumber(os.getenv("FN_EVERY") or "60")
local jump=tonumber(os.getenv("FN_JUMP") or "")
local P={0xFF8400,0xFF8800}
local frame=0; local function press(n,d) fields[n]:set_value(d and 1 or 0) end
local function tap(n,f) if frame==f then press(n,true) elseif frame==f+6 then press(n,false) end end
local jumped=false
local last=""
sub=emu.add_machine_frame_notifier(function() frame=frame+1
 for i=0,3 do tap("Coin 1",1100+60*i) end
 tap("1 Player Start",1400) if two then tap("2 Players Start",1400) end
 local part,state,s2=memory:read_u16(0xFF8004),memory:read_u32(0xFF8008),memory:read_u16(0xFF800C)
 local now=string.format("%x %x %x %x",part,state>>16,state&0xffff,s2)
 if now~=last then print(frame,now,string.format("114=%x 100=%x 174=%x 13f=%x 138=%x 102=%x/%x 132=%x hp %x %x",memory:read_u16(0xFF8114),memory:read_u16(0xFF8100),memory:read_u16(0xFF8174),memory:read_u8(0xFF813F),memory:read_u16(0xFF8138),memory:read_u8(0xFF8502),memory:read_u8(0xFF8902),memory:read_u8(0xFF8932),memory:read_u16(0xFF8450),memory:read_u16(0xFF8554))) last=now end
 if frame>1410 and part==2 then
  if MODE=="4" then memory:write_u8(P[1]+0x14B,0xFF) memory:write_u8(P[1]+0x149,0xFF) else memory:write_u8(0xFF8168,1) end
 end
 if frame>1410 and part==2 then press("P1 Button 1",frame%40<4) if two then press("P2 Button 1",frame%40<4) end end
 if state==0x60000 and s2==6 then
  if jump and not jumped then jumped=true memory:write_u32(0xFF8540,jump) memory:write_u32(0xFF8940,jump) end
  if os.getenv("FN_LOSE") then for i=1,MODE=="5" and 2 or 1 do memory:write_u16(P[i]+0x50,1) memory:write_u16(P[i]+0x52,1) end if MODE=="5" then memory:write_u16(0xFF8C50,0x90) memory:write_u16(0xFF8C52,0x90) end press("P1 Right",true) return end
  for _,o in ipairs(MODE=="4" and {P[2],0xFF8C00,0xFF9000} or {0xFF8C00,0xFF9000}) do local h=o+0x50 if memory:read_i16(h)>8 then memory:write_u16(h,4) memory:write_u16(h+2,4) end end
  memory:write_u16(P[1]+0x50,0x60) memory:write_u16(P[1]+0x52,0x60)
  press("P1 Button 3",frame%9<4) press("P1 Right",frame%200<150)
 else press("P1 Button 3",false) end
 local near=false for lo,hi in (os.getenv("FN_NEAR") or ""):gmatch("(%d+)-(%d+)") do if frame>=tonumber(lo) and frame<=tonumber(hi) then near=true end end
 if near or frame>=from and frame<=to and frame%every==0 then snaps=(snaps or 0)+1 print("snap",snaps-1,frame) machine.video:snapshot() end
end)
