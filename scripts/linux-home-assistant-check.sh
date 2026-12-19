#!/bin/bash
# Runs `glowbar daemon` where it cannot reach a monitor, against a real MQTT broker, and
# checks what Home Assistant would see of it and what Home Assistant's commands do.
#
#   ./scripts/linux-home-assistant-check.sh [path to the glowbar binary]
#
# It stays off USB by construction: glowbar runs inside bubblewrap with an empty /dev, so no
# hidraw node exists for it to open, with its settings in a temporary directory. In place of
# /sys/class/hidraw it sees a made-up one that lists a monitor's lighting controller, so it
# has a monitor to try and fail to reach whether or not a real one is plugged in. The broker
# is mosquitto in a Docker container, listening on this machine only, with a login and a TLS
# listener made up for the run. Needs bwrap, docker, openssl and python3.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
binary="$(realpath "${1:-$root/linux/target/debug/glowbar}")"
image="eclipse-mosquitto:2"
work="$(mktemp -d)"
broker="glowbar-check-$$"
daemon=""
cleanup() {
  if [ -n "$daemon" ]; then
    kill -KILL "$daemon" 2> /dev/null || true
    wait "$daemon" 2> /dev/null || true
  fi
  docker rm -f "$broker" > /dev/null 2>&1 || true
  rm -rf "$work"
}
trap cleanup EXIT
mkdir -p "$work/config/glowbar" "$work/run" "$work/broker" "$work/hidraw/hidraw99/device"
chmod 700 "$work/run"
# What /sys says about the lighting controller of an AORUS FO32U2P.
printf 'HID_ID=0003:0000048D:00008295\nHID_NAME=ITE Tech. Inc. ITE Device(8595)\n' > "$work/hidraw/hidraw99/device/uevent"
printf '\x06\x89\xFF\x09\x10\xA1\x01\x85\x5A\x09\x01\x15\x00\x26\xFF\x00\x75\x08\x95\x10\xB1\x00\xC0' > "$work/hidraw/hidraw99/device/report_descriptor"
printf '\x06\x89\xFF\x09\xCC\xA1\x01\x85\xCC\x09\x01\x15\x00\x26\xFF\x00\x75\x08\x95\x3F\xB1\x00\xC0' >> "$work/hidraw/hidraw99/device/report_descriptor"
settings="$work/config/glowbar/settings.conf"
config="$work/config/glowbar/home-assistant.conf"
log="$work/log"

fail() {
  echo "FAIL: $1" >&2
  echo "--- glowbar's output" >&2
  cat "$log" >&2 || true
  echo "--- the broker's output" >&2
  docker logs --tail 30 "$broker" >&2 || true
  exit 1
}

# --- The broker: a login, and a TLS listener whose certificate only this run's CA vouches for.
free_port() { python3 -I -c 'import socket; s = socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1])'; }
port="$(free_port)"
tls_port="$(free_port)"
(
  cd "$work/broker"
  ec=(-newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes)
  openssl req -x509 "${ec[@]}" -keyout ca.key -out ca.pem -subj "/CN=Glowbar check CA" -days 2 2> /dev/null
  openssl req "${ec[@]}" -keyout server.key -out server.csr -subj "/CN=localhost" 2> /dev/null
  openssl x509 -req -in server.csr -CA ca.pem -CAkey ca.key -CAcreateserial -out server.pem -days 2 \
    -extfile <(printf 'subjectAltName=DNS:localhost\nbasicConstraints=CA:FALSE\n') 2> /dev/null
  chmod 644 server.key
  cat > mosquitto.conf <<'CONF'
allow_anonymous false
password_file /tmp/passwd
listener 1883
listener 8883
certfile /check/server.pem
keyfile /check/server.key
CONF
)
docker create --name "$broker" -p "127.0.0.1:$port:1883" -p "127.0.0.1:$tls_port:8883" "$image" \
  sh -c 'rm -f /tmp/passwd && mosquitto_passwd -b -c /tmp/passwd glowbar secret && chown mosquitto /tmp/passwd && exec mosquitto -c /check/mosquitto.conf' > /dev/null
docker cp -q "$work/broker" "$broker:/check"
docker start "$broker" > /dev/null

client=(docker exec "$broker")
login=(-u glowbar -P secret)
publish() { "${client[@]}" mosquitto_pub "${login[@]}" -t "$1" -m "$2"; }
# The retained message on a topic, or nothing.
retained() { "${client[@]}" mosquitto_sub "${login[@]}" -t "$1" -C 1 -W 1 2> /dev/null || true; }
# Waits for the retained message on topic $1 to satisfy the Python expression $2, which sees
# the payload as `text` and, when it is JSON, as `value`.
expect() {
  local topic="$1" test="$2" what="$3" payload=""
  for _ in $(seq 12); do
    payload="$(retained "$topic")"
    if PAYLOAD="$payload" python3 -I -c '
import json, os, sys
text = os.environ["PAYLOAD"]
try: value = json.loads(text)
except ValueError: value = None
sys.exit(0 if eval(sys.argv[1]) else 1)' "$test" 2> /dev/null; then
      echo "ok    $what"
      return
    fi
    sleep 0.3
  done
  fail "$what: the retained message on $topic is: ${payload:-(none)}"
}
saved() { grep -qx "$1" "$settings" 2> /dev/null; }
expect_saved() {
  for _ in $(seq 30); do
    saved "$1" && return
    sleep 0.1
  done
  fail "$2: no line \"$1\" in the settings file: $(tr '\n' ';' < "$settings" 2> /dev/null)"
}
expect_logged() {
  for _ in $(seq "${3:-50}"); do
    grep -q "$1" "$log" && { echo "ok    $2"; return; }
    sleep 0.2
  done
  fail "$2: glowbar never said \"$1\""
}

for _ in $(seq 50); do
  publish glowbar-check/ready yes 2> /dev/null && break
  sleep 0.2
done
publish glowbar-check/ready yes || { docker logs "$broker" >&2; echo "FAIL: the broker did not start" >&2; exit 1; }

# --- glowbar, with no device nodes to open. Extra arguments are environment for it.
sandbox=(bwrap --bind / / --dev /dev --bind "$work/hidraw" /sys/class/hidraw --die-with-parent
  --setenv XDG_CONFIG_HOME "$work/config" --setenv XDG_RUNTIME_DIR "$work/run")
start_daemon() {
  # shellcheck disable=SC2016  # the inner shell expands $0, not this one
  "${sandbox[@]}" "$@" bash -c 'if compgen -G "/dev/hidraw*" > /dev/null; then
      echo "FAIL: device nodes are visible in the sandbox; not starting glowbar" >&2; exit 1
    fi
    exec "$0" daemon' "$binary" 2>> "$log" &
  daemon=$!
}
stop_daemon() {
  # Killed outright: no chance to say goodbye, as when the machine loses power.
  kill -KILL "$daemon"
  wait "$daemon" 2> /dev/null || true
  daemon=""
}
write_config() {
  printf '%s\n' "$@" > "$config.new"
  chmod 600 "$config.new"
  mv "$config.new" "$config"
}

# `glowbar home-assistant` tries the connection once and opens no device.
connection_check_says() {
  local said
  said="$("${sandbox[@]}" "$binary" home-assistant 2>&1 || true)"
  grep -q "$1" <<< "$said" || fail "\`glowbar home-assistant\` did not say \"$1\" but: $said"
}
: > "$log"
connection_check_says "isn't set up"
write_config "host = 127.0.0.1" "port = $port" "username = glowbar" "password = wrong"
connection_check_says "rejected the username or password"
write_config "host = 127.0.0.1" "port = $port" "username = glowbar" "password = secret"
connection_check_says "^Connected to the broker at 127.0.0.1:$port as user glowbar"
echo "ok    \`glowbar home-assistant\` tells a working connection from a wrong password and from no setup"

start_daemon --setenv SSL_CERT_FILE "$work/broker/ca.pem"
expect_logged "connected to the broker" "glowbar connected to the broker with the login from home-assistant.conf"
id="$(cat "$work/config/glowbar/home-assistant-id")"
base="glowbar/$id"

expect "$base/status" 'text == "online"' "it says it is online"
expect "homeassistant/light/glowbar_$id/light/config" \
  "value['schema'] == 'json' and value['command_topic'] == '$base/set' and value['state_topic'] == '$base/state' \
   and [a['topic'] for a in value['availability']] == ['$base/status', '$base/monitor'] and value['availability_mode'] == 'all' \
   and len(value['effect_list']) == 15 and value['device']['name'] == 'Glowbar on $(cat /proc/sys/kernel/hostname)'" \
  "discovery describes the light"
expect "homeassistant/number/glowbar_$id/speed/config" "value['command_topic'] == '$base/speed/set' and (value['min'], value['max']) == (1, 6)" \
  "discovery describes the speed number"
expect "$base/state" "value == {'state': 'ON', 'effect': 'Static', 'brightness': 10, 'speed': 3, 'color_mode': 'rgb', 'color': {'r': 255, 'g': 66, 'b': 0}}" \
  "the state is the default settings while nothing is saved"

# The sandbox's /sys lists a monitor (`glowbar list` reads only /sys). With nothing saved
# there is nothing to send to it, so nothing has failed yet.
[ "$("${sandbox[@]}" "$binary" list)" = "/dev/hidraw99	ITE Tech. Inc. ITE Device(8595)" ] || fail "the sandbox's made-up monitor is not what glowbar finds"
expect "$base/monitor" 'text == "online"' "the monitor is available while nothing has failed to reach it"

publish "$base/set" '{"state":"OFF"}'
expect_saved "effect = off" "turning the light off"
expect "$base/state" "value == {'state': 'OFF', 'speed': 3}" "turning the light off from Home Assistant saves it and shows in the state"
expect_logged "Could not restore the lighting on /dev/hidraw99" "the service tried to send the change (no device node here, so it could not)"
expect "$base/monitor" 'text == "offline"' "the monitor becomes unavailable once the lighting cannot be sent"

publish "$base/set" '{"state":"ON","effect":"Meteor","brightness":4,"color":{"r":0,"g":80,"b":255}}'
expect_saved "effect = meteor" "choosing an effect"
expect_saved "color = 0050FF" "choosing a color"
expect_saved "brightness = 4" "choosing a brightness"
expect "$base/state" "value['effect'] == 'Meteor' and value['brightness'] == 4 and value['color'] == {'r': 0, 'g': 80, 'b': 255}" \
  "an effect, brightness and color chosen in Home Assistant are saved and show in the state"

publish "$base/set" '{"state":"OFF"}'
expect_saved "effect = off" "turning the light off again"
publish "$base/set" '{"state":"ON"}'
expect_saved "effect = meteor" "turning the light back on"
echo "ok    turning the light back on brings back the effect it had"

publish "$base/speed/set" 5
expect_saved "speed = 5" "setting the speed"
expect "$base/state" "value['speed'] == 5" "the speed set in Home Assistant is saved and shows in the state"

# What an editor does, or `glowbar set`, or the tray's menu.
printf 'effect = pulse\nspeed = 2\n' > "$settings"
expect "$base/state" "value['effect'] == 'Pulse' and value['speed'] == 2" "settings changed on this computer show in the state"

# Home Assistant restarting: it asks everything to introduce itself again.
"${client[@]}" mosquitto_sub "${login[@]}" -R -t "homeassistant/light/glowbar_$id/light/config" -C 1 -W 5 > "$work/again" 2> /dev/null &
listener=$!
sleep 0.5
publish homeassistant/status online
wait "$listener" || true
[ -s "$work/again" ] || fail "discovery was not published again when Home Assistant came online"
echo "ok    discovery is published again when Home Assistant restarts"

docker restart -t 1 "$broker" > /dev/null
expect_logged "trying again until it works" "glowbar noticed the broker going away"
for _ in $(seq 60); do
  [ "$(retained "$base/status")" = online ] && break
  sleep 0.5
done
expect "$base/status" 'text == "online"' "it reconnects and is online again after the broker restarts"
expect "homeassistant/light/glowbar_$id/light/config" "value['schema'] == 'json'" "and announces the light again"

write_config "host = 127.0.0.1" "port = $port" "username = glowbar" "password = secret" "discovery_prefix = glowcheck"
expect "glowcheck/light/glowbar_$id/light/config" "value['schema'] == 'json'" "a changed home-assistant.conf is picked up without a restart"
sleep 2
expect "$base/status" 'text == "online"' "and the light stays available after the reconnection"

write_config "host = 127.0.0.1" "port = $port" "username = glowbar" "password = wrong"
expect_logged "rejected the username or password" "a wrong password is reported as one"
expect "$base/status" 'text == "offline"' "and the light is unavailable meanwhile"

write_config "host = localhost" "port = $tls_port" "tls = yes" "username = glowbar" "password = secret"
expect_logged "connected to the broker at localhost:$tls_port" "it connects over TLS to a broker whose certificate the system trusts"
expect "$base/status" 'text == "online"' "and is online there"

stop_daemon
expect "$base/status" 'text == "offline"' "killing glowbar makes the broker mark the light unavailable"
[ "$(cat "$work/config/glowbar/home-assistant-id")" = "$id" ] || fail "the device ID changed"

: > "$log"
start_daemon
expect_logged "Could not make a secure connection" "it refuses a TLS broker whose certificate the system does not trust"
grep -q "connected to the broker" "$log" && fail "it connected to a broker with an untrusted certificate"
[ "$(cat "$work/config/glowbar/home-assistant-id")" = "$id" ] || fail "the device ID changed across a restart"
echo "ok    the device ID is the same after a restart"
stop_daemon
