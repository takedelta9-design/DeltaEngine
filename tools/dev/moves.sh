# six more: swapped parts, moves, the back: out/hum/g2.png
source tools/dev/who.sh
who m1 --person "sex=1,legs.weight=1.3,arms.muscle=1.3,arms.weight=0.8,torso.weight=0.2,look_hair=8"; who m2 --mix 1 --random 3 --yaw -20
who m3 --move 1 --yaw 60 --time 2.3; who m4 --move 2 --yaw 70 --time 2.25 --person "weight=1.1"
who m5 --person "sex=1,weight=1.5,muscle=0.3,look_hair=9,look_hair_dark=0.9" --move 3 --time 2.48 --yaw 35; who m6 --yaw 200 --person "weight=1.0"
ffmpeg -y -loglevel error -i out/hum/m1.png -i out/hum/m2.png -i out/hum/m3.png -i out/hum/m4.png -i out/hum/m5.png -i out/hum/m6.png -filter_complex "[0][1][2]hstack=3[t];[3][4][5]hstack=3[u];[t][u]vstack,scale=2000:-1" out/hum/g2.png
