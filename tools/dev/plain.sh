# the plain base body, six builds: out/hum/plain.png
source tools/dev/who.sh
who p1 --yaw 15 & who p2 --yaw 15 --person "sex=1,look_hair=8" & who p3 --yaw 30 --person "sex=1,weight=1.5,african=1,caucasian=0,look_hair=7,look_hair_dark=1" & wait
who p4 --yaw 200 --person "weight=1.3" & who p5 --yaw 60 --move 2 --time 2.25 --person "weight=1.2,asian=1,caucasian=0,look_hair=5,look_hair_dark=1" & who p6 --yaw 20 --person "sex=1,muscle=1.3,weight=0.6,age=60,look_hair=8" & wait
ffmpeg -y -loglevel error -i out/hum/p1.png -i out/hum/p2.png -i out/hum/p3.png -i out/hum/p4.png -i out/hum/p5.png -i out/hum/p6.png -filter_complex "[0][1][2]hstack=3[t];[3][4][5]hstack=3[u];[t][u]vstack,scale=2000:-1" out/hum/plain.png
