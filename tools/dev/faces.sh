# walking, a heavy build and four faces: out/hum/g3.png
source tools/dev/who.sh
F="--at -0.12 --dist 0.95 --fov 17"
who a1 --move 1 --yaw 60 --time 2.3; who a2 --person "chest_size=0.9,weight=0.9" --yaw 30
who a3 $F --yaw 8 --person "look_eyes=3,smile=0"; who a4 $F --yaw 30 --person "sex=1,age=70,look_hair=9,look_eyes=1,look_hair_grey=0.8"
who a5 $F --yaw 25 --person "asian=1,caucasian=0,look_hair=5,look_hair_dark=1,look_smile=0.6"; who a6 $F --yaw 20 --person "african=1,caucasian=0,look_hair=1,look_hair_dark=1"
ffmpeg -y -loglevel error -i out/hum/a1.png -i out/hum/a2.png -i out/hum/a3.png -i out/hum/a4.png -i out/hum/a5.png -i out/hum/a6.png -filter_complex "[0][1][2]hstack=3[t];[3][4][5]hstack=3[u];[t][u]vstack,scale=2000:-1" out/hum/g3.png
