# six people in one picture: out/hum/g.png
source tools/dev/who.sh
F="--at -0.13 --dist 1.5 --fov 17"
who f1 $F --yaw 25; who f2 $F --yaw -35 --person "sex=1,age=62,weight=0.6,african=1,caucasian=0,look_hair=7,look_hair_dark=0.8"
who b1 --person "sex=1,weight=1.6,muscle=0.3,height=0.4,look_hair=8"; who b2 --person "sex=0,weight=1.3,muscle=0.4,asian=1,caucasian=0,look_hair=5,look_hair_dark=0.95" --yaw 60
who b3 --person "sex=1,weight=0.45,muscle=1.2,height=0.9,african=1,caucasian=0,look_hair=0"; who b4 --person "sex=0,weight=0.0,muscle=0.4,height=0.7,age=75,look_hair=2"
ffmpeg -y -loglevel error -i out/hum/f1.png -i out/hum/f2.png -i out/hum/b1.png -i out/hum/b2.png -i out/hum/b3.png -i out/hum/b4.png -filter_complex "[0][1][2]hstack=3[t];[3][4][5]hstack=3[u];[t][u]vstack,scale=2000:-1" out/hum/g.png
