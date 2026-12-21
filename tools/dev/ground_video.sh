# ground-level shots of debris, grass and trunk shadows -> out/shots.mp4 (or "sheet" -> out/shots.png)
cd /d/Dev/test/treeworld
export SHOTS="2490,440,1.1,0.6,-0.28,-0.7,0.55,-0.64,42,42,9;2400,300,1.1,0.5,-0.32,0.8,0.42,0.68,30,30,9;2400,300,1.3,0.5,-0.35,0.8,0,0,58,17,10;2556,601,1.2,0.9,-0.25,0.35,0.6,0.15,40,40,8;520,920,1.4,0.7,-0.22,0.5,0.9,0.65,32,32,8"
./target/release/treeworld.exe shots $1
