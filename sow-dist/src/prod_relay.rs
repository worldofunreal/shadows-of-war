use super::*;
use anyhow::ensure;
use std::net::Ipv4Addr;

pub(super) const PORT: u16 = 8083;
const TLS_HOOK: &str = "/usr/local/etc/letsencrypt/renewal-hooks/deploy/50-sow-relay";

/// The site's public relay name: its certificate, worker catalog, and management pin.
pub(super) fn name() -> &'static str {
    site::current().host()
}

/// The site's own loopback address. Jails share the host network, so each site's
/// relay management and workers listen on an address the other site does not use.
fn local_ip() -> Ipv4Addr {
    site::current()
        .loopback()
        .parse()
        .expect("site loopback is an IPv4 address")
}

fn tls_lineage() -> String {
    format!("/usr/local/etc/letsencrypt/live/{}", name())
}

pub(super) struct Control {
    ip: Ipv4Addr,
    workers: Vec<(String, u16)>,
}

impl Control {
    pub fn local() -> Self {
        Self {
            ip: local_ip(),
            workers: vec![(name().into(), PORT)],
        }
    }

    pub fn request(
        &self,
        config: &Config,
        method: &str,
        path: &str,
        body: &str,
    ) -> Result<Vec<serde_json::Value>> {
        let timestamp = output("ssh", &[&config.control_host, "date -u +%s"])?;
        let secret = env::var("SOW_RELAY_CONTROL_SECRET")?;
        self.workers
            .iter()
            .map(|(host, port)| {
                let mut random = [0u8; 16];
                rand::rngs::OsRng.fill_bytes(&mut random);
                let nonce = hex::encode(random);
                let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes())
                    .map_err(|_| anyhow::anyhow!("invalid relay control secret"))?;
                mac.update(format!("{method}\n{path}\n{timestamp}\n{nonce}\n").as_bytes());
                mac.update(body.as_bytes());
                let signature = hex::encode(mac.finalize().into_bytes());
                let body = if method == "POST" {
                    format!(
                        " -H 'Content-Type: application/json' --data-binary {}",
                        shell_quote(body)
                    )
                } else {
                    String::new()
                };
                let command = format!(
                    "curl --noproxy '*' -fsS --max-time 25 --resolve {} -H {} -H {} -H {}{} {}",
                    shell_quote(&format!("{host}:{port}:{}", self.ip)),
                    shell_quote(&format!("X-SOW-Timestamp: {timestamp}")),
                    shell_quote(&format!("X-SOW-Nonce: {nonce}")),
                    shell_quote(&format!("X-SOW-Signature: {signature}")),
                    body,
                    shell_quote(&format!("https://{host}:{port}{path}")),
                );
                let response = output("ssh", &[&config.control_host, &command])
                    .with_context(|| format!("relay management {method} {path} on port {port}"))?;
                serde_json::from_str(&response).context("invalid relay management response")
            })
            .collect()
    }

    pub fn drain(&self, config: &Config, paused: bool) -> Result<()> {
        let responses = self.request(
            config,
            "POST",
            "/internal/drain",
            &json!({"draining": paused}).to_string(),
        )?;
        ensure!(
            responses.iter().all(|reply| reply["draining"] == paused),
            "relay did not confirm admission state"
        );
        Ok(())
    }

    pub fn lobbies(&self, config: &Config) -> Result<Vec<serde_json::Value>> {
        let mut lobbies = Vec::new();
        for reply in self.request(config, "GET", "/internal/lobbies", "")? {
            lobbies.extend(
                reply["lobbies"]
                    .as_array()
                    .context("relay did not report lobbies")?
                    .iter()
                    .cloned(),
            );
        }
        Ok(lobbies)
    }

    /// Owner policy: a deployment force-closes live lobbies instead of waiting for
    /// idle/AFK matches to end on their own ("drain automatically, without mercy").
    pub fn close_lobby(&self, config: &Config, lobby_id: u64) -> Result<()> {
        self.request(
            config,
            "POST",
            "/internal/lobby/close",
            &json!({"lobby_id": lobby_id}).to_string(),
        )?;
        Ok(())
    }

    pub fn metrics(&self, config: &Config) -> Result<serde_json::Value> {
        let replies = self.request(config, "GET", "/internal/metrics", "")?;
        ensure!(
            replies
                .iter()
                .all(|reply| reply["lobby_drain_supported"] == true),
            "relay does not support admission pause"
        );
        replies.into_iter().next().context("relay metrics missing")
    }
}

fn run_root(config: &Config, script: &str, args: &[&str]) -> Result<String> {
    let args = args
        .iter()
        .map(|arg| shell_quote(arg))
        .collect::<Vec<_>>()
        .join(" ");
    let command = format!(
        "sudo -n /bin/sh -eu -c {} sow-relay {args}",
        shell_quote(script)
    );
    output("ssh", &[&config.control_host, &command])
}

pub(super) fn settings(dir: &Path) -> Result<u64> {
    let number = |key, default: u64| -> Result<u64> {
        let value = env_or(key, &default.to_string())
            .parse::<u64>()
            .with_context(|| format!("{key} must be a positive integer"))?;
        ensure!(value > 0 && value <= u32::MAX as u64, "invalid {key}");
        Ok(value)
    };
    let total = number("SOW_RELAY_MAX_CONNECTIONS", 32768)?;
    let per_ip = number("SOW_RELAY_MAX_CONNECTIONS_PER_IP", 4096)?;
    let rate = number("SOW_RELAY_HANDSHAKES_PER_IP", 512)?;
    let timeout = number("SOW_WS_WRITE_TIMEOUT_MS", 15000)?;
    ensure!(per_ip <= total, "relay per-IP limit exceeds the host limit");
    let relay_env = format!(
        "RUST_LOG=info\nSOW_RELAY_BASE_MGMT_PORT={PORT}\nSOW_RELAY_LISTEN_HOST=__SITE_LOOPBACK__\nSOW_DB_URL=http://__SITE_LOOPBACK__:25585\nSOW_RELAY_TLS_CERT=/usr/local/etc/sow/relay-tls/current/relay.crt\nSOW_RELAY_TLS_KEY=/usr/local/etc/sow/relay-tls/current/relay.key\nSOW_RELAY_MAX_CONNECTIONS={total}\nSOW_RELAY_MAX_CONNECTIONS_PER_IP={per_ip}\nSOW_RELAY_HANDSHAKES_PER_IP={rate}\nSOW_WS_WRITE_TIMEOUT_MS={timeout}\n",
    );
    fs::write(dir.join("relay.env"), site::render(&relay_env)?)?;
    Ok(timeout)
}

const BACKUP_PATHS: &str = "__SITE_RELEASE_REL__/current
__SITE_HOST_ETC_REL__/sow.env
usr/local/etc/nginx/conf.d/__SITE_NGINX_CONF__
usr/local/etc/nginx/conf.d/00-00-security.conf
usr/local/etc/nginx/snippets/proxy-headers.conf
usr/local/etc/nginx/snippets/proxy-websocket.conf
usr/local/etc/nginx/snippets/security-headers.conf
usr/local/etc/nginx/snippets/ssl-params.conf
usr/local/etc/letsencrypt/renewal-hooks/deploy/50-sow-relay
etc/periodic.conf.local
usr/local/etc/periodic/hourly/__SITE_PERIODIC_GENERATIONS__
etc/cron.d/__SITE_CRON_GENERATIONS__
etc/rc.conf
usr/local/etc/nginx/__SITE_MAP_PREFIX__sow-server-active-ws.map
usr/local/etc/nginx/__SITE_MAP_PREFIX__sow-server-active-http.map
__SITE_RELEASE_REL__/active-generation
zroot/jails/__SITE_SERVER_JAIL__/etc/resolv.conf
zroot/jails/__SITE_SERVER_JAIL__/usr/local/etc/sow/config.json
zroot/jails/__SITE_SERVER_JAIL__/usr/local/etc/sow/sow.env
zroot/jails/__SITE_SERVER_JAIL__/usr/local/etc/sow/relay.env
zroot/jails/__SITE_SERVER_JAIL__/usr/local/etc/rc.d/sow_server
zroot/jails/__SITE_SERVER_JAIL__/usr/local/etc/rc.d/sow_relay
zroot/jails/__SITE_SERVER_JAIL__/etc/rc.conf.d/sow_relay
zroot/jails/__SITE_DATABASE_JAIL__/usr/local/etc/sow/sow.env
zroot/jails/__SITE_DATABASE_JAIL__/usr/local/etc/rc.d/sow_database";

pub(super) struct Backup(String);

impl Backup {
    pub fn capture(config: &Config) -> Result<Self> {
        let location = run_root(
            config,
            r#"
umask 077
backup=$(mktemp -d __SITE_RELEASE_ROOT__/.relay-rollback.XXXXXX)
printf '%s\n' "$1" | while IFS= read -r file; do
    if [ -e "/$file" ] || [ -L "/$file" ]; then printf '%s\n' "$file"; fi
done > "$backup/paths"
tar -C / -cpf "$backup/files.tar" -T "$backup/paths"
if [ -L __SITE_RELEASE_ROOT__/current ]; then readlink __SITE_RELEASE_ROOT__/current > "$backup/current"; else : > "$backup/current"; fi
printf '%s\n' "$backup"
"#,
            &[BACKUP_PATHS],
        )?;
        ensure!(
            location.starts_with(&format!(
                "{}/.relay-rollback.",
                site::current().release_root()
            )),
            "invalid rollback directory"
        );
        println!("  previous production settings saved at {location}");
        Ok(Self(location))
    }

    pub fn remove(&self, config: &Config) -> Result<()> {
        run_root(config, r#"rm -rf "$1""#, &[&self.0])?;
        Ok(())
    }

    pub fn restore(&self, config: &Config, plan: &ComponentPlan) -> Result<()> {
        run_root(
            config,
            r#"
backup=$1
# Refuse to touch anything when the backup archive cannot be read.
tar -tf "$backup/files.tar" >/dev/null
# Without a recorded previous release there is nothing to return to. Refuse before touching
# anything, so the release link and the services running from it keep matching each other.
if [ ! -s "$backup/current" ]; then
    echo "rollback: no previous release was recorded; the new release stays active" >&2
    exit 1
fi
failed=
# Steps wrapped in attempt are recorded, not fatal: the restore keeps going, the database and
# server still restart, and the final status reports the failure.
attempt() {
    label=$1
    shift
    "$@" || { echo "rollback: $label failed" >&2; failed=1; }
}
printf '%s\n' "$2" | while IFS= read -r file; do
    [ "$file" = __SITE_RELEASE_REL__/current ] || rm -f "/$file"
done
attempt "file restore" tar -C / -xpf "$backup/files.tar" --exclude __SITE_RELEASE_REL__/current
link=__SITE_RELEASE_ROOT__/.rollback.$$
ln -s "$(cat "$backup/current")" "$link"
mv -hf "$link" __SITE_RELEASE_ROOT__/current
attempt "nginx configuration test" nginx -t
attempt "nginx reload" service nginx reload
active=$(cat __SITE_RELEASE_ROOT__/active-generation 2>/dev/null || true)
if [ -n "$active" ]; then
    http_port=$(awk -F '"' -v id="$active" '$2 == id { gsub(/[^0-9]/, "", $3); print $3; exit }' /usr/local/etc/nginx/__SITE_MAP_PREFIX__sow-server-http.map)
    if [ -n "$http_port" ]; then
        attempt "previous server generation admission" curl --noproxy '*' -fsS --max-time 5 -o /dev/null -X POST "http://__SITE_LOOPBACK__:$http_port/internal/generation-activate"
    else
        echo "rollback: previous server generation has no HTTP route" >&2
        failed=1
    fi
fi
if [ "$3" = yes ]; then
    attempt "database restart" jexec __SITE_DATABASE_JAIL__ service sow_database restart
    i=0
    until curl -fsS --max-time 3 http://__SITE_LOOPBACK__:25585/healthz >/dev/null; do
        i=$((i + 1))
        if [ "$i" -ge 60 ]; then echo "rollback: database healthz did not answer" >&2; failed=1; break; fi
        sleep 1
    done
fi
if [ "$4" = yes ]; then
    active=$(cat __SITE_RELEASE_ROOT__/active-generation 2>/dev/null || true)
    if [ -n "$active" ]; then
        if ! jexec __SITE_SERVER_JAIL__ /usr/local/etc/rc.d/sow_server status_generation "$active"; then
            echo "rollback: previous server generation $active is not running" >&2
            failed=1
        fi
    else
        attempt "server restart" jexec __SITE_SERVER_JAIL__ service sow_server restart
    fi
fi
if [ "$5" = yes ]; then attempt "relay restart" jexec __SITE_SERVER_JAIL__ service sow_relay restart; fi
[ -z "$failed" ]
"#,
            &[
                &self.0,
                BACKUP_PATHS,
                yes(plan.database || plan.ops),
                yes(plan.server || plan.maps || plan.ops),
                yes(plan.relay),
            ],
        )?;
        Ok(())
    }
}

fn yes(value: bool) -> &'static str {
    if value { "yes" } else { "no" }
}

pub(super) fn prepare_host(config: &Config) -> Result<()> {
    let ops = format!(
        "{}/release/relay-ops",
        config.remote_stage.trim_end_matches('/')
    );
    run_root(config, r#"
ops=$1
jail=__SITE_SERVER_ROOT__
if ! jexec __SITE_SERVER_JAIL__ pw groupshow sowrelay >/dev/null 2>&1; then jexec __SITE_SERVER_JAIL__ pw groupadd sowrelay; fi
if ! jexec __SITE_SERVER_JAIL__ id sowrelay >/dev/null 2>&1; then
    jexec __SITE_SERVER_JAIL__ pw useradd sowrelay -g sowrelay -G sow -d /nonexistent -s /usr/sbin/nologin
fi
jexec __SITE_SERVER_JAIL__ id -Gn sowrelay | tr ' ' '\n' | grep -qx sow
install -d -m 0755 "$jail/etc/rc.conf.d"
install -d -m 0755 /usr/local/etc/letsencrypt/renewal-hooks/deploy
install -m 0555 "$ops/sow-relay-cert-deploy" /usr/local/etc/letsencrypt/renewal-hooks/deploy/50-sow-relay

"#, &[&ops]).context("prepare IONOS relay control service")?;
    Ok(())
}

pub(super) fn certificate(config: &Config) -> Result<()> {
    let lineage = tls_lineage();
    // The hook serves every site's lineage, so the lineage must be named explicitly.
    run_root(
        config,
        r#"
lineage=$1
hook=$2
openssl x509 -in "$lineage/fullchain.pem" -noout -checkend 1209600 >/dev/null
installed=__SITE_SERVER_ROOT__/usr/local/etc/sow/relay-tls/current/relay.crt
if ! cmp -s "$lineage/fullchain.pem" "$installed"; then RENEWED_LINEAGE="$lineage" "$hook"; fi
"#,
        &[&lineage, TLS_HOOK],
    )
    .context("install site certificate for local relay control")?;
    Ok(())
}

pub(super) fn activate(config: &Config) -> Result<()> {
    let ops = format!(
        "{}/release/relay-ops",
        config.remote_stage.trim_end_matches('/')
    );
    let control_file = format!("/tmp/sow-relay-local-control-{}", std::process::id());
    let settlement_file = format!("/tmp/sow-relay-local-settlement-{}", std::process::id());
    stage_secret(
        &config.control_host,
        &env::var("SOW_RELAY_CONTROL_SECRET")?,
        &control_file,
    )?;
    stage_secret(
        &config.control_host,
        &env::var("SOW_RELAY_SETTLEMENT_SECRET")?,
        &settlement_file,
    )?;
    run_root(
        config,
        r#"
ops=$1
jail=__SITE_SERVER_ROOT__
envfile=$(mktemp /tmp/sow-relay.env.XXXXXX)
trap 'rm -f "$envfile" "$2" "$3"' EXIT HUP INT TERM
chmod 0600 "$envfile"
cat "$ops/relay.env" > "$envfile"
printf 'SOW_RELAY_CONTROL_SECRET=' >> "$envfile"
cat "$2" >> "$envfile"
printf '\nSOW_RELAY_SETTLEMENT_SECRET=' >> "$envfile"
cat "$3" >> "$envfile"
printf '\n' >> "$envfile"
install -m 0600 "$envfile" "$jail/usr/local/etc/sow/relay.env"
install -m 0555 "$ops/sow_relay" "$jail/usr/local/etc/rc.d/sow_relay"
sysrc -f "$jail/etc/rc.conf.d/sow_relay" sow_relay_enable=YES >/dev/null
if jexec __SITE_SERVER_JAIL__ service sow_relay onestatus >/dev/null 2>&1; then
    jexec __SITE_SERVER_JAIL__ service sow_relay restart
else
    jexec __SITE_SERVER_JAIL__ service sow_relay start
fi
"#,
        &[&ops, &control_file, &settlement_file],
    )
    .context("activate FreeBSD relay control service")?;
    wait_ready(config)
}

pub(super) fn wait_ready(config: &Config) -> Result<()> {
    let host = name();
    let loopback = site::current().loopback();
    let command = format!(
        r#"
i=0
until curl --noproxy '*' -fsS --max-time 5 --resolve '{host}:{PORT}:{loopback}' 'https://{host}:{PORT}/healthz' >/dev/null; do
    i=$((i+1)); [ "$i" -lt 30 ] || exit 1; sleep 1
done
"#
    );
    run("ssh", &[&config.control_host, &command], None)
        .context("FreeBSD relay control health check")
}

pub(super) fn ensure_running(config: &Config) -> Result<()> {
    run(
        "ssh",
        &[
            &config.control_host,
            "sudo jexec __SITE_SERVER_JAIL__ service sow_relay onestatus >/dev/null 2>&1 || sudo jexec __SITE_SERVER_JAIL__ service sow_relay start",
        ],
        None,
    )?;
    wait_ready(config)
}

pub(super) fn verify_identity(config: &Config, release: &Release) -> Result<()> {
    let metrics = Control::local().metrics(config)?;
    let manifest: serde_json::Value =
        serde_json::from_slice(&fs::read(release.dir.join("release.json"))?)?;
    let executable = metrics["executable"]
        .as_str()
        .context("relay executable missing")?;
    let pid = metrics["proc_id"].as_u64().context("relay pid missing")?;
    ensure!(
        executable.starts_with("/srv/sow/releases/") && executable.ends_with("/bin/sow-relay"),
        "relay control is not running from an immutable release: {executable}"
    );
    let server_root = site::current().server_root();
    let server_jail = site::current().server_jail();
    // The executable is the jail's own path (/srv/sow/...). On PTR the host keeps that release
    // under another root, so the digest is taken inside the jail that runs it.
    let command = format!(
        "test \"$(sudo cat {server_root}/var/run/sow_relay.child.pid)\" = {pid} && sudo jexec {server_jail} sha256 -q {}",
        shell_quote(executable),
    );
    let sha = output("ssh", &[&config.control_host, &command])?;
    ensure!(
        manifest["relay"]["bin_sha256"] == sha
            && manifest["relay"]["ws_write_timeout_ms"] == metrics["ws_write_timeout_ms"],
        "relay control binary or runtime setting differs from the candidate release"
    );
    Ok(())
}

pub(super) fn verify_settlement(config: &Config) -> Result<()> {
    // Both service launchers source these files and record their child PIDs.
    // Match those PIDs instead of reading kern.proc.env, which can fail for
    // sow-server even when the host has ample memory.
    let script = r#"
db=http://__SITE_LOOPBACK__:25585/internal/match-turns
relay=__SITE_SERVER_ROOT__/usr/local/etc/sow/relay.env
active=$(cat __SITE_RELEASE_ROOT__/active-generation 2>/dev/null || true)
fail() { echo "relay settlement check failed: $1" >&2; exit 1; }
if [ -n "$active" ]; then
    case "$active" in *[!A-Za-z0-9._-]*) fail "active server generation id is invalid" ;; esac
    server=__SITE_SERVER_ROOT__/usr/local/etc/sow/generations/$active.env
    server_pid=$(jexec __SITE_SERVER_JAIL__ cat "/var/run/sow_server_$active.child.pid" 2>/dev/null || true)
    jexec __SITE_SERVER_JAIL__ /usr/local/etc/rc.d/sow_server status_generation "$active" >/dev/null 2>&1 \
        || fail "active server generation $active is not running"
else
    server=__SITE_SERVER_ROOT__/usr/local/etc/sow/sow.env
    server_pid=$(jexec __SITE_SERVER_JAIL__ pgrep -xo sow-server || true)
fi
test -s "$relay" || fail "relay.env is missing"
test -s "$server" || fail "active server environment is missing"
dedicated=$(awk -F= '$1=="SOW_RELAY_SETTLEMENT_SECRET" {print substr($0,index($0,"=")+1)}' "$relay")
general=$(awk -F= '$1=="SOW_DB_SECRET" {print substr($0,index($0,"=")+1)}' "$server")
test -n "$dedicated" || fail "dedicated secret missing from relay.env"
test -n "$general" || fail "general DB secret missing from active server environment"
test "$dedicated" != "$general" || fail "dedicated and general secrets are equal"
if grep -q '^SOW_DB_SECRET=' "$relay"; then fail "relay environment file holds the general DB secret"; fi
if grep -q '^SOW_RELAY_SETTLEMENT_SECRET=' "$server"; then fail "server environment file holds the relay settlement secret"; fi
relay_pid=$(cat __SITE_SERVER_ROOT__/var/run/sow_relay.child.pid 2>/dev/null || true)
case "$relay_pid" in ''|*[!0-9]*) fail "relay child PID is missing or invalid" ;; esac
case "$server_pid" in ''|*[!0-9]*) fail "active server child PID is missing or invalid" ;; esac
relay_name=$(jexec __SITE_SERVER_JAIL__ ps -p "$relay_pid" -o comm= 2>/dev/null | sed 's/^[[:space:]]*//;s/[[:space:]]*$//')
server_name=$(jexec __SITE_SERVER_JAIL__ ps -p "$server_pid" -o comm= 2>/dev/null | sed 's/^[[:space:]]*//;s/[[:space:]]*$//')
test "$relay_name" = sow-relay || fail "relay child $relay_pid is not running sow-relay"
test "$server_name" = sow-server || fail "server child $server_pid is not running sow-server"
jexec __SITE_SERVER_JAIL__ service sow_relay onestatus >/dev/null 2>&1 || fail "relay service is not running"
probe() {
    printf 'header = "Authorization: Bearer %s"\n' "$1" | curl --noproxy '*' -sS --max-time 10 --config - \
        -o /dev/null -w '%{http_code}' -H 'Content-Type: application/octet-stream' --data-binary invalid "$db"
}
code=$(probe "$dedicated"); test "$code" = 400 || fail "dedicated secret probe returned $code, want 400"
code=$(probe "$general"); test "$code" = 401 || fail "general secret probe returned $code, want 401"
code=$(probe ''); test "$code" = 401 || fail "empty secret probe returned $code, want 401"
http_port=$(awk -F '"' -v host="__SITE_HOST__" '$2 == host { gsub(/[^0-9]/, "", $3); print $3; exit }' /usr/local/etc/nginx/__SITE_MAP_PREFIX__sow-server-active-http.map 2>/dev/null || true)
[ -n "$http_port" ] || http_port=25566
for retired in 25585/internal/match-legacy-journal/invalid "$http_port"/internal/replay/verify/invalid; do
    code=$(curl -sS --max-time 10 -o /dev/null -w '%{http_code}' -X POST "http://__SITE_LOOPBACK__:$retired"); test "$code" = 404 || fail "retired route $retired returned $code, want 404"
done
listener=$(jexec __SITE_SERVER_JAIL__ sockstat -4l -p "$1" | awk '/sow-relay/ {print $6}'); test "$listener" = "__SITE_LOOPBACK__:$1" || fail "relay listener is '$listener'"
"#;
    run_root(config, script, &[&PORT.to_string()])
        .context("verify loopback relay settlement authorization and listeners")?;
    let public = format!("{}/internal/match-turns", config.public_origin);
    let status = output(
        "curl",
        &[
            "--silent",
            "--show-error",
            "--max-time",
            "10",
            "-o",
            "/dev/null",
            "-w",
            "%{http_code}",
            "--data-binary",
            "invalid",
            &public,
        ],
    )?;
    ensure!(
        matches!(status.as_str(), "403" | "404"),
        "relay settlement route is public ({status})"
    );
    Ok(())
}

pub(super) fn verify_certificate(config: &Config) -> Result<()> {
    let host = name();
    let loopback = site::current().loopback();
    let tls_lineage = tls_lineage();
    let command = format!(
        r#"
set -eu
sudo openssl x509 -in {tls_lineage}/fullchain.pem -noout -checkend 1209600 >/dev/null
expected=$(sudo openssl x509 -in {tls_lineage}/fullchain.pem -noout -fingerprint -sha256)
actual=$(openssl s_client -connect {loopback}:{PORT} -servername {host} -verify_hostname {host} -verify_return_error </dev/null 2>/dev/null | openssl x509 -noout -fingerprint -sha256)
test "$expected" = "$actual"
sudo jexec __SITE_SERVER_JAIL__ sockstat -4l -p {PORT} | awk -v endpoint="{loopback}:{PORT}" '
NR > 1 {{ if ($6 != endpoint || $1 != "sowrelay") exit 1; found = 1 }}
END {{ if (!found) exit 1 }}
'
sudo test -x {TLS_HOOK}
"#
    );
    run("ssh", &[&config.control_host, &command], None)
        .context("verify served relay certificate and renewal hook")
}
