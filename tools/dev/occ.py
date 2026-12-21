import subprocess,os,numpy as np
E=os.path.abspath('target/release/treeworld.exe')
cams={'forest':('-7,1.6,1640,0.9,-0.10,0.3','8,60,14,0.06'),'shore':('766,1.8,-29,0.5,-0.3,0.8',None),'canopy':('500,60,900,0.7,-0.2,0.7',None)}
mv={'still':'0,0,4','walk 0.1 m/frame':'3,1,30','fast 2 m/frame':'50,30,30','turn 2 deg/frame':'0,0,20,40','turn+fast':'40,20,20,40'}
for cn,(c,sp) in cams.items():
    for mn,m in mv.items():
        im=[]
        for o in '10':
            if os.path.exists('out/still.rgba'): os.remove('out/still.rgba')
            e=dict(os.environ,CAM_AGL='1',CAM=c,STREAM=m,OCCLUSION=o,P='sun_elev=42')
            if sp: e['SPOT']=sp
            q=subprocess.run([E,'still','16'],env=e,capture_output=True,text=True)
            if q.returncode or not os.path.exists('out/still.rgba'): print('FAILED',cn,mn,o,q.stderr[-300:]); break
            im.append(np.fromfile('out/still.rgba',np.uint8).reshape(-1,4)[:,:3].astype(int))
        if len(im)==2:
            d=abs(im[0]-im[1]).max(1); print(f'{cn:7} {mn:18} differ {int((d>0).sum()):7}  over 8: {int((d>8).sum()):6}  max {d.max()}',flush=True)
