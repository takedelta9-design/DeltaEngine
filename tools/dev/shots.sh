P0=$1
shot(){ rm -f out/still.rgba out/bark/${P0}_$1.png; CAM_AGL=1 CAM="$2" SPOT="$4" P="sun_elev=38,$3" ./target/release/treeworld still 16 > out/bark/log.txt 2>&1 || { echo "FAILED $1"; tail -4 out/bark/log.txt; return; }; grep spot out/bark/log.txt; ffmpeg -y -loglevel error -f rawvideo -pix_fmt rgba -s 1920x1080 -i out/still.rgba -vf scale=1280:720 out/bark/${P0}_$1.png; }
V="-7,1.8,1640,0.5,-0.3,0.8"
shot beach  "$V" "" "2.2,4.0,3"
shot meadow "$V" "" "8,60,9,0.06"
shot rim "$V" "" "3.6,6,9,0.08"
shot dry    "$V" "moisture=-0.22" "8,60,9,0.06"
shot arid   "$V" "moisture=0.1,forest_cover=0.12" "8,60,9,0.06"
shot low "-7,30,1640,0.5,-0.45,0.8" "moisture=-0.3" "8,60,6,0.3"
cd out/bark; ffmpeg -y -loglevel error -i ${P0}_beach.png -i ${P0}_meadow.png -i ${P0}_rim.png -i ${P0}_dry.png -i ${P0}_arid.png -i ${P0}_low.png -filter_complex "[0][1]hstack[a];[2][3]hstack[b];[4][5]hstack[c];[a][b][c]vstack=3,scale=1920:-1" ${P0}_sheet.png
