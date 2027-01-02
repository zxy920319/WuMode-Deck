import ctypes as c, sys, time, os
from ctypes import wintypes as w
u=c.WinDLL('user32',use_last_error=True)
cb=c.WINFUNCTYPE(w.BOOL,w.HWND,w.LPARAM)
pid=int(sys.argv[1])
action=sys.argv[2]
root=os.path.abspath(sys.argv[3])
u.GetDlgItem.restype=w.HWND
u.SendMessageW.argtypes=[w.HWND,w.UINT,w.WPARAM,w.LPARAM]
u.PostMessageW.argtypes=[w.HWND,w.UINT,w.WPARAM,w.LPARAM]
def title(h):
 b=c.create_unicode_buffer(2048);u.GetWindowTextW(h,b,2048);return b.value
def name(h):
 b=c.create_unicode_buffer(100);u.GetClassNameW(h,b,100);return b.value
def wins(parent=None):
 a=[]
 @cb
 def f(h,l):
  p=w.DWORD();u.GetWindowThreadProcessId(h,c.byref(p))
  if p.value==pid and (u.IsWindowVisible(h) or name(h)=='#32770'):
   a.append(h)
  return 1
 if parent:u.EnumChildWindows(parent,f,0)
 else:u.EnumWindows(f,0)
 return a
def button(h,i):
 t=u.GetDlgItem(h,i)
 if not t or not u.IsWindowEnabled(t):raise RuntimeError('missing or disabled dialog button')
 u.PostMessageW(t,245,0,0)
def text(h):
 b=c.create_unicode_buffer(4096);u.SendMessageW(h,13,4096,c.addressof(b));return b.value
end=time.time()+10
while time.time()<end:
 time.sleep(.15)
 for h in wins():
  if name(h)!='#32770':continue
  t=title(h)
  children=wins(h)
  if action=='patrol' and t=='开启自动巡检？':
   content=' '.join(text(x) for x in children if name(x)=='Static')
   if [line.strip() for line in content.splitlines() if ':\\' in line]!=[os.path.join(root,'Projects','Orchid')]:
    raise RuntimeError('unexpected patrol scope')
   button(h,6);sys.exit(0)
  if action in ('cleanup','decline-cleanup') and t=='开启工作区自动清理？':
   content=' '.join(text(x) for x in children if name(x)=='Static')
   if '全部常用目录（包括新增目录）' not in content:raise RuntimeError('unexpected policy')
   button(h,6 if action=='cleanup' else 7);sys.exit(0)
  if action=='scan' and t=='确认磁盘扫描':
   content=' '.join(text(x) for x in children if name(x)=='Static')
   print('confirmed Alpha only')
   if [line.strip() for line in content.splitlines() if ':\\' in line]!=[root]:raise RuntimeError('unexpected scope')
   button(h,6);sys.exit(0)
  if action=='usn' and t=='可选的 NTFS 增量盘点':
   button(h,7);sys.exit(0)
  if action=='cancel' and t=='确认磁盘扫描':
   button(h,7);print('cancel disk scan');sys.exit(0)
  if action in ('save','decline') and t=='加入常用目录':
   labels=text(u.GetDlgItem(h,101)).splitlines()
   if labels!=[os.path.join(root,'Projects','Orchid')]:
    raise RuntimeError('unexpected saved folder')
   button(h,1 if action=='save' else 2)
   print(action,'one fixture repo')
   sys.exit(0)
raise RuntimeError('test dialog not found: '+action)
