# Read by each try: starts one Nexus and its translator in the directory $2,
# with their own sockets and state, and asks them. The programs are on PATH;
# $1 is the Nexus's name; $matrix and $tuning are what follows the sockets in
# the datom each is started with.
name=$1 place=$2
mkdir "$place" || exit
place=$(cd "$place" && pwd)
nexus_sockets="{ $place/nexus.socket $place/nexus-meta.socket }"

compile() {
  echo "{ $nexus_sockets $place/translator.socket $matrix }" |
    "$name-nexus-compile" > "$place/matrix.signal" &&
  echo "{ { $place/translator.socket $place/translator-meta.socket $place/tuning.socket } $nexus_sockets $tuning }" |
    "$name-nexus-compile-tuning" > "$place/tuning.signal"
}

# bound SOCKET: waits until it is there
bound() { until [ -S "$place/$1" ]; do sleep 0.01; done; }

start_nexus() {
  rm -f "$place/nexus.socket" "$place/nexus-meta.socket"
  "$name-nexus" "$place/matrix.signal" 2>> "$place/nexus.error" &
  nexus=$!
  bound nexus.socket; bound nexus-meta.socket
}

start_translator() {
  rm -f "$place/translator.socket" "$place/translator-meta.socket" "$place/tuning.socket"
  "$name-nexus-translator" "$place/tuning.signal" 2>> "$place/translator.error" &
  translator=$!
  bound translator.socket; bound tuning.socket; bound translator-meta.socket
}

stop() { kill "$1" && wait "$1" 2> /dev/null; }

upper=$(echo "$name" | tr a-z A-Z)
export "${upper}_SOCKET=$place/translator.socket" \
       "${upper}_META_SOCKET=$place/translator-meta.socket" \
       "${upper}_TUNING_SOCKET=$place/tuning.socket"

# answers PROGRAM DATOM ANSWER: asks, and shows what came; the answer may be a
# pattern of the shell.
wrong=0
answers() {
  answer=$("$1" "$2" 2>&1)
  printf '%s\n' "$1 '$2'"
  case $answer in
    "$3" | $3) printf '    %s\n' "$answer" ;;
    *) wrong=$((wrong + 1)); printf '    %s\n    WRONG, wanted: %s\n' "$answer" "$3" ;;
  esac
}

ended() {
  stop $nexus; stop $translator
  cat "$place"/*.error
  echo "$wrong wrong"
  [ "$wrong" = 0 ]
}
