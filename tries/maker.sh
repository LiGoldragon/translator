#!/bin/sh
# Tries the Nexus that makes a Nexus: each answer it has, brought about.
# maker.sh DIRECTORY: a new directory, for its sockets, its state and what it
# makes. ethos-zero is the generator; it reads its own configuration.
here=$(cd "$(dirname "$0")" && pwd)
matrix='2 [ ]' tuning='None code 10000'
. "$here/start.sh" maker "$1"
compile && start_nexus && start_translator

mkdir "$place/maker" "$place/refused" "$place/refused/design"
cp -r "$here/../maker/ethos" "$place/maker/design"
echo 'Signal [ Make.Nothing ] [ Made ]' > "$place/refused/design/signal.ethos"
printf '#!/bin/sh\nsleep 30\n' > "$place/slow"
printf '#!/bin/sh\nkill -SEGV $$\n' > "$place/broken"
chmod +x "$place/slow" "$place/broken"

make="Make.{ maker $place/maker/design }"
echo '-- no generator is tuned; then one that is not there'
answers maker "$make" 'Unobserved.Rejection.Untuned'
answers maker-nexus-tune 'Tune.Generator./nowhere' 'Tuned.Generator./nowhere'
answers maker "$make" 'Unobserved.Rejection.Unstarted.NotFound'
answers maker-nexus-tune "Tune.Generator.$place/maker" "Tuned.Generator.$place/maker"
answers maker "$make" 'Unobserved.Rejection.Unstarted.NotPermitted'

echo '-- it makes itself'
generator=$(command -v ethos-zero)
answers maker-nexus-tune "Tune.Generator.$generator" "Tuned.Generator.$generator"
answers maker "$make" "Made.$place/maker/code"
diff -r "$place/maker/code" "$here/../maker/src/generated" || wrong=$((wrong + 1))

echo '-- it keeps the last two makings: the one before them is let go'
answers maker "Make.{ second-nexus $place/maker/design }" "Made.$place/maker/code"
answers maker "Make.{ third-nexus $place/maker/design }" "Made.$place/maker/code"
answers maker "Make.{ fourth-nexus $place/maker/design }" "Made.$place/maker/code"
kept=$(grep -aoE '(second|third|fourth)-nexus' "$place/matrix.signal" | sort | tr '\n' ' ')
echo "    $kept"
[ "$kept" = 'fourth-nexus third-nexus ' ] || wrong=$((wrong + 1))

echo '-- a design that is not there, one that may not be read, and one that is refused'
answers maker "Make.{ maker $place/absent/design }" 'Unmade.DesignNotFound'
mkdir -m 000 "$place/closed"
answers maker "Make.{ closed $place/closed }" 'Unmade.DesignUnreadable'
answers maker "Make.{ refused $place/refused/design }" 'Unmade.DesignRefused.«Rejected.*'

echo '-- a generator that breaks, and one that takes too long'
answers maker-nexus-tune "Tune.Generator.$place/broken" "Tuned.Generator.$place/broken"
answers maker "$make" 'Unmade.GeneratorFailed.{*ProcessSignal.SegmentationFault*Whole*}'
answers maker-nexus-tune "Tune.Generator.$place/slow" "Tuned.Generator.$place/slow"
answers maker-nexus-tune 'Tune.Timeout.200' 'Tuned.Timeout.200'
answers maker "$make" 'Unobserved.Unanswered.Stopped.TimedOut'

echo '-- a datom that is not an input'
answers maker 'Unmake.maker' 'Unreadable.*'
answers maker-meta 'Configure.MakingsKept.many' 'Unreadable.*'

echo '-- what each keeps is there after a new start'
stop $translator; start_translator
stop $nexus; start_nexus
answers maker "$make" 'Unobserved.Unanswered.Stopped.TimedOut'

echo '-- the Nexus finds no translator; then one that ends before its outcome'
answers maker-meta "Configure.TranslatorSocket.$place/nowhere" "Configured.TranslatorSocket.$place/nowhere"
answers maker "$make" 'Unobserved.Unsubmitted'
answers maker-meta "Configure.TranslatorSocket.$place/nexus-meta.socket" "Configured.TranslatorSocket.$place/nexus-meta.socket"
answers maker "$make" 'Unobserved.Unanswered.Closed'
answers maker-meta 'Configure.MakingsKept.100' 'Configured.MakingsKept.100'

echo '-- the translator finds no Nexus'
stop $nexus
answers maker "$make" 'NexusUnobserved.Unsubmitted'
start_nexus
ended
