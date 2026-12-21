# the creator's video: shapes changing, then the moves with soft tissue
T=${TW:-./target/release/treeworld.exe}; S="--w 1280 --h 1080"; V=out/hum
$T creator video $V/v1.mp4 $S --secs 14 --turn 25 --yaw -20 --person "look_hair=6" --to "weight=0.0,height=0.8;weight=1.6,height=0.35;weight=0.5,muscle=1.3,height=0.6;age=78,weight=0.4,height=0.4" | tail -1
$T creator video $V/v2.mp4 $S --secs 5 --yaw 60 --move 1 --person "weight=1.25,asian=1,caucasian=0,look_hair=5,look_hair_dark=0.95" | tail -1
$T creator video $V/v3.mp4 $S --secs 5 --yaw 50 --move 2 --person "sex=1,weight=1.55,muscle=0.35,look_hair=8" | tail -1
$T creator video $V/v4.mp4 $S --secs 4.5 --yaw 35 --move 3 --person "sex=1,weight=1.3,african=1,caucasian=0,muscle=0.4,look_hair=1,look_hair_dark=1" | tail -1
printf "file v1.mp4\nfile v2.mp4\nfile v3.mp4\nfile v4.mp4\n" > $V/l.txt; ffmpeg -y -loglevel error -f concat -i $V/l.txt -c copy $V/people.mp4; ls -la $V/people.mp4
ffmpeg -y -loglevel error -i $V/people.mp4 -vf "fps=1,scale=400:-1,tile=7x4" -frames:v 1 $V/sheet.png
