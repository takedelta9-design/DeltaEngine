# edges name: six close views that show outlines, one after the other, and a sheet of them
source tools/dev/pic.sh
edges(){ pic $1e1 2479,1.6,447,0.7,-0.12,-0.7 "${@:2}"; pic $1e2 -560,1.0,-4535,-1,-0.1,0.2 "${@:2}"; pic $1e3 2425,1.4,330,0.5,-0.25,0.8 "${@:2}"; pic $1e4 1180,1.7,-1040,0.9,0.05,0.4 "${@:2}"; pic $1e5 2090,3,-2190,0.3,0.1,0.9 "${@:2}"; pic $1e6 -1895,2,905,0.9,0.1,0.2 "${@:2}"
ffmpeg -y -loglevel error -i out/bark/$1e1.png -i out/bark/$1e2.png -i out/bark/$1e3.png -i out/bark/$1e4.png -i out/bark/$1e5.png -i out/bark/$1e6.png -filter_complex "[0]scale=960:-1[a];[1]scale=960:-1[b];[2]scale=960:-1[c];[3]scale=960:-1[d];[4]scale=960:-1[e];[5]scale=960:-1[f];[a][b]hstack[x];[c][d]hstack[y];[e][f]hstack[z];[x][y][z]vstack=inputs=3" out/bark/$1.png; }
