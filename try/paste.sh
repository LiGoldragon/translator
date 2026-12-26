#!/bin/sh
# Tries the paste of the Listener by hand, on the translator's own socket, in
# a place of its own and with programs that stand in for the true paste:
#   sh try/paste.sh <place>
# Each call is printed, then what it answered. A call that answered something
# else than the line written here says so, and the trial ends with 1.
. "$(dirname "$0")/trial.sh"
rm -f pasted

printf '== the translator'"'"'s own Matrix, compiled from datom before the start\n'
shown listener-translator-matrix '{ None 1048576 { 4096 64 } }'
"$bin/listener-translator" &
translator=$!
trap 'kill $translator 2>/dev/null' EXIT
started listener-tuning.sock listener-emission.sock
printf '\n== started; the place holds\n'
ls

# tried <the answer expected> <stand-in> <script>: the stand-in is tuned as
# the paste program, and one paste is tried
tried() {
  stand_in "$2" "$3"
  call "Tuned.PasteProgram.$place/stand-in/$2" listener-tuning "Tune.PasteProgram.$place/stand-in/$2"
  call "$1" listener-tuning 'Try.{ «hello, focused window» 5000 }'
}

printf '\n== no paste program is tuned yet\n'
call 'Tried.Untuned' listener-tuning 'Try.{ «hello, focused window» 5000 }'

printf '\n== the text, whole, on the standard input of the program that is tuned\n'
tried 'Tried.PasteExit.Delivered' delivers 'cat > pasted'
[ "$(cat pasted)" = 'hello, focused window' ] && printf 'the program was given: %s\n' "$(cat pasted)" || failed=1

printf '\n== each exit of the paste program by its name\n'
tried 'Tried.PasteExit.WrongArguments' wrong-arguments 'cat > /dev/null; exit 2'
tried 'Tried.PasteExit.NoFocusedWindow' no-focused-window 'cat > /dev/null; exit 3'
tried 'Tried.PasteExit.FocusUnknown' focus-unknown 'cat > /dev/null; exit 4'
tried 'Tried.PasteExit.FocusMoved' focus-moved 'cat > /dev/null; exit 5'

printf '\n== an exit nobody named keeps its number, here and no further\n'
tried 'Tried.PasteExit.FailedTool.{ 7 «wl-copy: no compositor
» }' failed-tool 'cat > /dev/null; echo "wl-copy: no compositor" >&2; exit 7'

printf '\n== the other ends of a call\n'
tried 'Tried.ProcessSignal.Terminate' terminated 'kill -TERM $$'
stand_in sleeps 'exec sleep 5'
call "Tuned.PasteProgram.$place/stand-in/sleeps" listener-tuning "Tune.PasteProgram.$place/stand-in/sleeps"
call 'Tried.Stopped.TimedOut' listener-tuning 'Try.{ «hello, focused window» 200 }'
call "Tuned.PasteProgram.$place/stand-in/absent" listener-tuning "Tune.PasteProgram.$place/stand-in/absent"
call 'Tried.Unstarted.NotFound' listener-tuning 'Try.{ «hello, focused window» 5000 }'

printf '\n== what the translator holds now\n'
shown listener-tuning 'Read'
ended
