#!/bin/sh
# Tries maker in a place of its own, with its own Matrix files and sockets:
#   sh try/maker.sh <place>
# Each call is printed, then what it answered. A call that answered something
# else than the line written here says so, and the trial ends with 1.
. "$(dirname "$0")/trial.sh"
rm -rf design code refused
cp -r "$root/maker/design" design
mkdir refused
printf 'Library\n[]\n[ Lone.[ Variant ] ]\n[]\n[]\n' > refused/refused.ethos

printf '== a Nexus with no Matrix compiled does not start\n'
"$bin/maker-nexus"; printf 'exit %s\n' "$?"

printf '\n== the two Matrix files, compiled from datom before the start\n'
shown maker-matrix '{ 100 30000 [] }'
shown maker-translator-matrix '{ None 1048576 { 4096 64 } }'

"$bin/maker-translator" &
translator=$!
"$bin/maker-nexus" &
nexus=$!
trap 'kill $translator $nexus 2>/dev/null' EXIT
started maker.sock maker-meta.sock maker-translator.sock maker-meta-translator.sock maker-tuning.sock maker-emission.sock
printf '\n== started; the place holds\n'
ls

printf '\n== no generator is tuned yet\n'
call 'Tuning.{
  None
  1048576
  { 4096 64 } }' maker-tuning 'Read'
call 'Unmade.Untuned' maker "Make.{ maker $place/design }"

printf '\n== the generator is tuned, on the translator'"'"'s own socket; maker makes itself\n'
call "Tuned.Generator.$bin/generator" maker-tuning "Tune.Generator.$bin/generator"
call "Made.$place/code" maker "Make.{ maker $place/design }"
diff -r code "$root/maker/code" && printf 'the code made is the code this maker was compiled from\n' || failed=1

printf '\n== each end of the generator by its name, and no number of it\n'
call 'Unmade.DesignNotFound' maker "Make.{ absent $place/absent }"
call 'Unmade.DesignRefused' maker "Make.{ refused $place/refused }"
shown maker-tuning "Try.{ $place/refused 30000 }"

printf '\n== meta: how many Makings the Matrix keeps\n'
# held <times> <word>: how many times the Matrix file holds the word
held() {
  times=$(grep -a -o "$2" maker-matrix.signal | wc -l)
  printf 'maker-matrix.signal holds %s: %s\n' "$2" "$times"
  [ "$times" = "$1" ] || { printf '  EXPECTED %s\n' "$1"; failed=1; }
}
held 1 "$place/code"
call "Made.$place/code" maker "Make.{ second $place/design }"
held 2 "$place/code"
call 'Configured.MakingsKept.1' maker-meta 'Configure.MakingsKept.1'
held 1 "$place/code"
call "Made.$place/code" maker "Make.{ third $place/design }"
held 1 "$place/code"
held 0 second
held 1 third
call 'Configured.MakingsKept.100' maker-meta 'Configure.MakingsKept.100'

printf '\n== a datom that is no input\n'
shown maker 'Mke.{ maker /example }'

printf '\n== a generator that is not there; one that ends with a number nobody named; one ended by a signal\n'
call "Tuned.Generator.$place/stand-in/absent" maker-tuning "Tune.Generator.$place/stand-in/absent"
call 'Unmade.Unstarted.NotFound' maker "Make.{ maker $place/design }"
stand_in exit-7 'echo "the disk is full" >&2; exit 7'
call "Tuned.Generator.$place/stand-in/exit-7" maker-tuning "Tune.Generator.$place/stand-in/exit-7"
call 'Unmade.FailedTool' maker "Make.{ maker $place/design }"
call 'Tried.GeneratorExit.FailedTool.{ 7 «the disk is full
» }' maker-tuning "Try.{ $place/design 30000 }"
stand_in terminated 'kill -TERM $$'
call "Tuned.Generator.$place/stand-in/terminated" maker-tuning "Tune.Generator.$place/stand-in/terminated"
call 'Unmade.ProcessSignal.Terminate' maker "Make.{ maker $place/design }"

printf '\n== the time of a call: set on meta, kept in the Matrix, carried in the emission\n'
stand_in sleeper 'sleep 5'
call "Tuned.Generator.$place/stand-in/sleeper" maker-tuning "Tune.Generator.$place/stand-in/sleeper"
call 'Configured.GenerateTimeout.200' maker-meta 'Configure.GenerateTimeout.200'
call 'Unmade.Stopped.TimedOut' maker "Make.{ maker $place/design }"

printf '\n== the Nexus started again reads what its Matrix kept\n'
kill $nexus; wait $nexus 2>/dev/null
rm maker.sock maker-meta.sock
"$bin/maker-nexus" &
nexus=$!
started maker.sock maker-meta.sock
call 'Unmade.Stopped.TimedOut' maker "Make.{ maker $place/design }"

printf '\n== the emission socket taken away: nothing was done, and the Nexus says so\n'
rm maker-emission.sock
call 'Unobserved.Unsubmitted' maker "Make.{ maker $place/design }"

printf '\n== the Nexus gone: the translator says so\n'
kill $nexus; wait $nexus 2>/dev/null
call 'Unreached' maker "Make.{ maker $place/design }"

ended
