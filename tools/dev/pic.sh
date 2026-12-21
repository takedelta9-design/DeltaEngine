cd /d/Dev/test/treeworld
# pic name "x,y,z,fx,fy,fz" [VAR=value ...]: one still the way the live window draws it
pic(){ rm -f out/still.rgba; env CAM_AGL=1 CAM="$2" P="sun_elev=42" MAXD=1500000 STILL_CACHED=1 STREAM=0,0,6 "${@:3}" ${TW:-./target/release/treeworld} still 16 >out/bark/log.txt 2>&1 || { echo FAILED $1; tail -3 out/bark/log.txt; return; }; ffmpeg -y -loglevel error -f rawvideo -pix_fmt rgba -s 1920x1080 -i out/still.rgba out/bark/$1.png; }
V1=500,30,900,0.7,-0.22,0.7; V2=2479,1.8,447,0.7,0.1,-0.7; V3=2560,1.8,603,0.9,0.02,0.3; V4=766,1.8,-29,0.5,0.0,0.8
set4(){ for i in 1 2 3 4; do v=V$i; pic $1$i ${!v} "${@:2}"; done; ffmpeg -y -loglevel error -i out/bark/${1}1.png -i out/bark/${1}2.png -i out/bark/${1}3.png -i out/bark/${1}4.png -filter_complex "[0]scale=960:-1[p];[1]scale=960:-1[q];[2]scale=960:-1[r];[3]scale=960:-1[s];[p][q]hstack[t];[r][s]hstack[u];[t][u]vstack" out/bark/$1.png; }
