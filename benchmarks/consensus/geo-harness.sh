#!/usr/bin/env bash
# Emulated-geo harness for the ARC κ-addressing benchmark (run as root inside WSL2).
# Topology: bridge arcbr0 10.77.0.1/16; node j -> netns arcj, veth, IP 10.77.1.(j+1)/16.
# Regions: j mod 5 -> {nyc,sfo,fra,sgp,syd}. Egress per node: htb uplink cap + per-dest netem
# one-way delay from the region matrix below (ms). Jitter 2ms normal. netem limit sized for BDP.
set -euo pipefail

# one-way delay matrix (ms), symmetric; indices nyc=0 sfo=1 fra=2 sgp=3 syd=4
D=( "1 30 40 105 100"
    "30 1 70 85 75"
    "40 70 1 80 140"
    "105 85 80 1 45"
    "100 75 140 45 1" )

BR=arcbr0
NET=10.77
cmd=${1:?setup|teardown|verify}
N=${2:-20}
RATE=${3:-1gbit}

delay() { # delay <src_region> <dst_region>
  local row=(${D[$1]}); echo "${row[$2]}"
}

setup() {
  ip link add $BR type bridge 2>/dev/null || true
  ip addr replace $NET.0.1/16 dev $BR
  ip link set $BR up
  for ((j=0; j<N; j++)); do
    local_ns=arc$j; ip_j=$NET.1.$((j+1))
    ip netns add $local_ns
    ip link add v$j type veth peer name e$j
    ip link set v$j master $BR up
    ip link set e$j netns $local_ns
    ip netns exec $local_ns ip link set lo up
    ip netns exec $local_ns ip link set e$j name eth0
    ip netns exec $local_ns ip addr add $ip_j/16 dev eth0
    ip netns exec $local_ns ip link set eth0 up
    # egress shaping inside the namespace: htb root (uplink cap) + per-region netem leaves
    ip netns exec $local_ns tc qdisc add dev eth0 root handle 1: htb default 99
    ip netns exec $local_ns tc class add dev eth0 parent 1: classid 1:1 htb rate $RATE ceil $RATE
    src_r=$((j % 5))
    for ((r=0; r<5; r++)); do
      d=$(delay $src_r $r)
      ip netns exec $local_ns tc class add dev eth0 parent 1:1 classid 1:$((10+r)) htb rate $((200))mbit ceil $RATE
      ip netns exec $local_ns tc qdisc add dev eth0 parent 1:$((10+r)) handle $((100+r)): \
        netem delay ${d}ms 2ms distribution normal limit 100000
    done
    # default class (metrics scrapes to host etc): no delay, share of cap
    ip netns exec $local_ns tc class add dev eth0 parent 1:1 classid 1:99 htb rate 100mbit ceil $RATE
    # one filter per destination node, routed to its region's delay class
    for ((k=0; k<N; k++)); do
      [ $k -eq $j ] && continue
      dst_r=$((k % 5))
      ip netns exec $local_ns tc filter add dev eth0 protocol ip parent 1: prio 1 \
        u32 match ip dst $NET.1.$((k+1))/32 flowid 1:$((10+dst_r))
    done
  done
  echo "setup done: $N nodes, uplink $RATE"
}

teardown() {
  for ns in $(ip netns list | awk '{print $1}' | grep '^arc' || true); do ip netns del "$ns"; done
  ip link del $BR 2>/dev/null || true
  echo "teardown done"
}

verify() {
  # sample the emulated RTT matrix from node 0 and node 3 (different regions), plus a bandwidth spot check
  for src in 0 3; do
    for dst in 1 2 4 5 9; do
      [ $dst -ge $N ] && continue
      rtt=$(ip netns exec arc$src ping -c 3 -q -i 0.2 $NET.1.$((dst+1)) | awk -F/ '/rtt/ {print $5}')
      echo "rtt node$src(region$((src%5)))->node$dst(region$((dst%5))): ${rtt} ms"
    done
  done
  # bandwidth spot check node1 -> node0 with dd over nc (10 MB)
  ip netns exec arc0 sh -c "nc -l -p 9999 >/dev/null &"
  sleep 0.3
  t0=$(date +%s.%N)
  ip netns exec arc1 sh -c "dd if=/dev/zero bs=1M count=10 2>/dev/null | nc -q 1 $NET.1.1 9999"
  t1=$(date +%s.%N)
  echo "bandwidth spot: 10MB in $(echo "$t1 $t0" | awk '{printf "%.2f", $1-$2}')s"
}

$cmd
