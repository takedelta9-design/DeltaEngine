# builds and renders trees 145-185 m away (the hand-over) as meshes (A) and as impostors (B), then compares their brightness
cd /d/Dev/test/treeworld
for k in ${1:-A B}; do
  D=out/bark/cal/$k; rm -rf $D; mkdir -p $D; cp -r src Cargo.toml Cargo.lock $D/
  if [ $k = A ]; then M="250.0 260.0"; else M="60.0 61.0"; fi; set -- $M
  sed -i "s/const MID0: f32 = 145.0;/const MID0: f32 = $1;/; s/const MID1: f32 = 180.0;/const MID1: f32 = $2;/" $D/src/common.wgsl
  sed -i 's/^    let dw = in.wp - g.cam_pos.xyz;/&\n    let cdc = length(in.cw - g.cam_pos.xyz); if (cdc < 145.0 || cdc > 185.0) { discard; }/' $D/src/mesh.wgsl
  sed -i 's/^    \/\/ mesh <-> impostor hand-over.*/&\n    if (length(g.cam_pos.xyz - p) < 145.0 || length(g.cam_pos.xyz - p) > 185.0) { discard; }/' $D/src/tree.wgsl
  sed -i "s/smoothstep(28.0, MID0, dist)/smoothstep(28.0, 145.0, dist)/" $D/src/mesh.wgsl   # the shading of the real hand-over
  touch $D/src/main.rs
  CARGO_TARGET_DIR=target/check cargo build --release --manifest-path $D/Cargo.toml 2>&1 | grep -E "^error" -A9
  cp target/check/release/treeworld.exe $D/t.exe
  i=0; for c in "766,1.8,-29,0.5,-0.05,0.8" "2479,1.8,447,0.7,0.0,-0.7" "2560,1.8,603,0.9,0.0,0.3" "2560,1.8,603,-0.9,0.0,-0.3" "500,40,900,0.7,-0.3,0.7" "500,30,900,0.7,-0.22,0.7" "0,160,0,0.98,-0.9,0"; do i=$((i+1)); rm -f out/still.rgba
    CAM_AGL=1 CAM="$c" P="sun_elev=42,grass_density=0,debris=0" ./$D/t.exe still 16 >/dev/null 2>&1 || echo FAILED $k $i; mv out/still.rgba out/bark/cal/$k$i.rgba; done
done
python - <<'P'
import numpy as np
for i in range(1,8):
    a,b=[(np.fromfile(f'out/bark/cal/{k}{i}.rgba',np.uint8).reshape(-1,4)[:,:3]/255.)**2.2 for k in 'AB']
    g=lambda q:(q[:,1]>q[:,2]*1.25)&(q[:,1]>q[:,0]*1.05)
    m=g(a)&g(b)&(abs(a-b).max(1)>0.001)
    print(i,m.sum(),'mesh',a[m].mean(0).round(4),'impostor',b[m].mean(0).round(4),'ratio',(a[m].mean(0)/b[m].mean(0)).round(2),'covered: mesh only',(g(a)&~g(b)).sum(),'impostor only',(g(b)&~g(a)).sum())
P
