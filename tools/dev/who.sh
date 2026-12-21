# who NAME args... : one picture of the creator into out/hum/NAME.png
who() { n=$1; shift; ${TW:-./target/release/treeworld.exe} creator still out/hum/$n.png --w ${W:-900} --h ${H:-900} "$@" 2>&1 | grep -v "creator ready"; }
