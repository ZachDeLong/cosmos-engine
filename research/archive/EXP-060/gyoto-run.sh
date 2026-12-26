# One picture of a thin disc after Page and Thorne by GYOTO 2.0.2, for EXP-060.
# The packages gyoto-bin and python3-gyoto of Ubuntu 26.04, unpacked (dpkg -x) into
# ~/kerr-witness/root, nothing installed. INNER is the last stable circle.
#
#   gyoto-run.sh OUT.fits SPIN R0 TILT HALF N OUTER INNER METRIC
#
#   gyoto-0.fits 0     100 50 0.25 64 30 6                  KerrBL
#   gyoto-1.fits 0.75  100 75 0.25 64 30 3.158039166325728  KerrBL
#   gyoto-2.fits 0.998 100 85 0.25 64 30 1.2369706551751847 KerrBL
ROOT=~/kerr-witness/root
export LD_LIBRARY_PATH=$(find $ROOT/usr/lib $ROOT/lib -type d 2>/dev/null | grep -E 'x86_64-linux-gnu|gyoto|mpi|blas|lapack' | tr '\n' ':')
export UDUNITS2_XML_PATH=$(find $ROOT -name udunits2.xml | head -1)
P=$ROOT/usr/lib/x86_64-linux-gnu/gyoto/9/libgyoto-stdplug.so
T=$(mktemp -d); cat > $T/in.xml <<XML
<?xml version="1.0" encoding="UTF-8" standalone="no"?>
<Scenery>
  <Metric kind="$9"><Spin>$2</Spin></Metric>
  <Screen>
    <Time unit="geometrical_time">0</Time>
    <Distance unit="geometrical">$3</Distance>
    <Inclination unit="degree">$4</Inclination>
    <PALN unit="degree">180</PALN>
    <Argument unit="degree">-90</Argument>
    <FieldOfView unit="radian">$(python3 -c "print(2*$5)")</FieldOfView>
    <Resolution>$6</Resolution>
    <ObserverKind>ZAMO</ObserverKind>
  </Screen>
  <Astrobj kind="PageThorneDisk">
    <InnerRadius>$8</InnerRadius><OuterRadius>$7</OuterRadius>
  </Astrobj>
  <MinimumTime>-1000000</MinimumTime>
  <Quantities>Redshift EmissionTime ImpactCoords</Quantities>
</Scenery>
XML
$ROOT/usr/bin/gyoto --plugins=$P -T8 -s $T/in.xml "!$T/out.fits" && cp $T/out.fits "$1" && cp $T/in.xml "$1.xml"
rm -r $T
