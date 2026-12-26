# What both trials share. Sourced, with the place as the first argument.
set -u
root=$(cd "$(dirname "$0")/.." && pwd)
bin=$root/target/debug
mkdir -p "$1" && cd "$1" || exit 2
place=$(pwd)
rm -rf ./*.sock ./*.signal ./*.next stand-in
mkdir stand-in
failed=0

# call <the answer expected> <program> <datom>
call() {
  printf "\n\$ %s '%s'\n" "$2" "$3"
  answer=$("$bin/$2" "$3" 2>&1)
  printf '%s\n' "$answer"
  [ "$answer" = "$1" ] || { printf '  EXPECTED %s\n' "$1"; failed=1; }
}
# shown <program> <datom>: a call whose answer is only shown
shown() {
  printf "\n\$ %s '%s'\n" "$1" "$2"
  "$bin/$1" "$2" 2>&1
}
# stand_in <name> <script>: a program that stands in for a true one
stand_in() {
  printf '#!/bin/sh\n%s\n' "$2" > "stand-in/$1"
  chmod +x "stand-in/$1"
}
# started <socket>...: waits until each is bound
started() {
  for socket in "$@"; do
    until [ -S "$socket" ]; do sleep 0.1; done
  done
}
# ended: says how the trial went, and ends with it
ended() {
  if [ $failed = 0 ]; then
    printf '\n== every call answered as written\n'
  else
    printf '\n== SOME CALL ANSWERED OTHERWISE\n'
  fi
  exit $failed
}
