// AetherBlock online services: accounts (Google sign-in), unique names,
// friends, presence, invites and relay rooms for multiplayer.

const SESSION_DAYS = 90;
const ONLINE_SECS = 75;
const NAME_RE = /^[A-Za-z0-9_]{3,16}$/;

const now = () => Math.floor(Date.now() / 1000);
const json = (obj, status = 200) =>
  new Response(JSON.stringify(obj), { status, headers: { "content-type": "application/json", "access-control-allow-origin": "*" } });
const err = (msg, status = 400) => json({ error: msg }, status);

function b64urlEncode(bytes) {
  let s = "";
  for (const b of new Uint8Array(bytes)) s += String.fromCharCode(b);
  return btoa(s).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}
function b64urlDecode(str) {
  str = str.replace(/-/g, "+").replace(/_/g, "/");
  while (str.length % 4) str += "=";
  const bin = atob(str);
  const out = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
  return out;
}
const enc = new TextEncoder();
const dec = new TextDecoder();

async function secret(env) {
  const row = await env.DB.prepare("SELECT v FROM kv WHERE k = 'session_secret'").first();
  if (row) return row.v;
  const bytes = crypto.getRandomValues(new Uint8Array(32));
  const v = b64urlEncode(bytes);
  await env.DB.prepare("INSERT OR IGNORE INTO kv (k, v) VALUES ('session_secret', ?)").bind(v).run();
  const again = await env.DB.prepare("SELECT v FROM kv WHERE k = 'session_secret'").first();
  return again.v;
}

async function hmacKey(env) {
  return crypto.subtle.importKey("raw", enc.encode(await secret(env)), { name: "HMAC", hash: "SHA-256" }, false, ["sign", "verify"]);
}

async function makeSession(env, uid) {
  const exp = now() + SESSION_DAYS * 86400;
  const body = b64urlEncode(enc.encode(JSON.stringify({ uid, exp })));
  const sig = await crypto.subtle.sign("HMAC", await hmacKey(env), enc.encode(body));
  return { token: body + "." + b64urlEncode(sig), expires: exp };
}

async function readSession(env, token) {
  if (!token || token.indexOf(".") < 0) return null;
  const [body, sig] = token.split(".");
  const ok = await crypto.subtle.verify("HMAC", await hmacKey(env), b64urlDecode(sig), enc.encode(body));
  if (!ok) return null;
  const data = JSON.parse(dec.decode(b64urlDecode(body)));
  if (!data.exp || data.exp < now()) return null;
  return data;
}

// Short-lived, single-room join tickets: the long-lived session token never travels in a URL.
async function makeTicket(env, data) {
  const body = b64urlEncode(enc.encode(JSON.stringify({ ...data, exp: now() + 60, n: b64urlEncode(crypto.getRandomValues(new Uint8Array(9))), k: "ticket" })));
  const sig = await crypto.subtle.sign("HMAC", await hmacKey(env), enc.encode(body));
  return body + "." + b64urlEncode(sig);
}
async function readTicket(env, t) {
  const d = await readSession(env, t);
  return d && d.k === "ticket" ? d : null;
}

async function authUser(req, env, url) {
  const h = req.headers.get("authorization") || "";
  const token = h.startsWith("Bearer ") ? h.slice(7) : null;
  const s = await readSession(env, token);
  if (!s || s.k) return null;
  const u = await env.DB.prepare("SELECT id, name FROM users WHERE id = ?").bind(s.uid).first();
  if (!u) return null;
  return { id: u.id, name: u.name, expires: s.exp };
}

const GOOGLE_DEVICE = "https://oauth2.googleapis.com/device/code";
const GOOGLE_TOKEN = "https://oauth2.googleapis.com/token";

const SCHEMA = [
  "CREATE TABLE IF NOT EXISTS kv (k TEXT PRIMARY KEY, v TEXT NOT NULL)",
  "CREATE TABLE IF NOT EXISTS users (id TEXT PRIMARY KEY, name TEXT UNIQUE COLLATE NOCASE, created INTEGER NOT NULL)",
  "CREATE TABLE IF NOT EXISTS friends (a TEXT NOT NULL, b TEXT NOT NULL, status TEXT NOT NULL, created INTEGER NOT NULL, PRIMARY KEY (a, b))",
  "CREATE TABLE IF NOT EXISTS presence (user TEXT PRIMARY KEY, last_seen INTEGER NOT NULL, status TEXT, room TEXT, world TEXT)",
  "CREATE TABLE IF NOT EXISTS invites (id INTEGER PRIMARY KEY AUTOINCREMENT, from_user TEXT NOT NULL, to_user TEXT NOT NULL, room TEXT NOT NULL, created INTEGER NOT NULL)",
  "CREATE TABLE IF NOT EXISTS rooms (code TEXT PRIMARY KEY, host TEXT NOT NULL, world TEXT, created INTEGER NOT NULL)",
  "CREATE TABLE IF NOT EXISTS messages (id INTEGER PRIMARY KEY AUTOINCREMENT, from_user TEXT NOT NULL, to_user TEXT NOT NULL, text TEXT NOT NULL, created INTEGER NOT NULL, seen INTEGER NOT NULL DEFAULT 0)",
  "CREATE INDEX IF NOT EXISTS messages_to ON messages (to_user, seen)",
  "CREATE TABLE IF NOT EXISTS profiles (user TEXT PRIMARY KEY, look TEXT, ach TEXT, updated INTEGER NOT NULL)",
  // which game / launcher version each player last used (for the owner's player list)
  "CREATE TABLE IF NOT EXISTS clients (user TEXT PRIMARY KEY, game TEXT, launcher INTEGER, os TEXT, updated INTEGER NOT NULL)",
];

// a player's look: up to 64 numbers 0-255; achievements: up to 64 numbers 0-63
const LOOK_RE = /^\d{1,3}(,\d{1,3}){0,63}$/;
const ACH_RE = /^(\d{1,2}(,\d{1,2}){0,63})?$/;
let schemaReady = false;
async function ensureSchema(env) {
  if (schemaReady) return;
  await env.DB.batch(SCHEMA.map((q) => env.DB.prepare(q)));
  schemaReady = true;
}

const googleReady = (env) => !!(env.GOOGLE_CLIENT_ID && !env.GOOGLE_CLIENT_ID.startsWith("__") && env.GOOGLE_CLIENT_SECRET);

async function googleForm(url, fields) {
  const r = await fetch(url, { method: "POST", headers: { "content-type": "application/x-www-form-urlencoded" }, body: new URLSearchParams(fields).toString() });
  return { status: r.status, body: await r.json().catch(() => ({})) };
}

async function login(env, uid) {
  const id = uid;
  await env.DB.prepare("INSERT OR IGNORE INTO users (id, name, created) VALUES (?, NULL, ?)").bind(id, now()).run();
  const u = await env.DB.prepare("SELECT name FROM users WHERE id = ?").bind(id).first();
  const s = await makeSession(env, id);
  return json({ token: s.token, expires: s.expires, name: u.name });
}

async function userByName(env, name) {
  return env.DB.prepare("SELECT id, name FROM users WHERE name = ? COLLATE NOCASE").bind(name).first();
}

async function areFriends(env, a, b) {
  const r = await env.DB.prepare("SELECT 1 FROM friends WHERE ((a = ? AND b = ?) OR (a = ? AND b = ?)) AND status = 'accepted'").bind(a, b, b, a).first();
  return !!r;
}

function roomCode() {
  const chars = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
  const b = crypto.getRandomValues(new Uint8Array(6));
  return Array.from(b, (x) => chars[x % chars.length]).join("");
}

const PAGES = {
  "/": ["AetherBlock", `<p>AetherBlock is a free voxel sandbox game for Windows. This server provides player accounts, friends and multiplayer for the game.</p>
<p>Download the game and its source code on <a href="https://github.com/zGokuX/aetherblock">GitHub</a>.</p>
<p><a href="/privacy">Privacy Policy</a> &middot; <a href="/terms">Terms of Service</a></p>`],
  "/privacy": ["Privacy Policy", `<p>When you sign in with Google, AetherBlock receives only a unique account identifier from Google. We do not store your email address, name, photo or any other Google data.</p>
<p>We store: the player name you choose, your character's look and your achievements, your friends list, pending invites, your online status (last seen time and the world you are playing) and the private messages you send to friends (deleted after 30 days). This data is used only to run multiplayer and friends features.</p>
<p>Game traffic between players is relayed through this server and is not stored. Data is not sold or shared with anyone.</p>
<p>To delete your account and data, open an issue on <a href="https://github.com/zGokuX/aetherblock/issues">GitHub</a> or write to gbuono814@gmail.com.</p>`],
  "/terms": ["Terms of Service", `<p>AetherBlock is provided free of charge and "as is", without warranty of any kind.</p>
<p>Be respectful: do not use offensive player names or chat messages, and do not abuse or attack the service. Accounts that break these rules may be removed.</p>
<p>The service may change or stop at any time.</p>`],
};
function page(p) {
  const [title, body] = PAGES[p];
  const html = `<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>${title}</title>
<style>body{font-family:system-ui,sans-serif;max-width:680px;margin:40px auto;padding:0 20px;line-height:1.6;background:#141428;color:#e8e8ff}a{color:#7fe8ff}h1{color:#7fe8ff}</style></head>
<body><h1>${title}</h1>${body}</body></html>`;
  return new Response(html, { headers: { "content-type": "text/html; charset=utf-8" } });
}

export default {
  async fetch(req, env) {
    const url = new URL(req.url);
    const p = url.pathname;
    try {
      if (req.method === "OPTIONS") return new Response(null, { headers: { "access-control-allow-origin": "*", "access-control-allow-headers": "*" } });
      if (p === "/health") return json({ ok: true, service: "aetherblock", time: now() });
      if (p === "/" || p === "/privacy" || p === "/terms") return page(p);
      await ensureSchema(env);
      if (p === "/config")
        return json({
          google: googleReady(env),
          session_days: SESSION_DAYS,
          now: now(),
          // Christmas event: 24 Dec 00:00 - 31 Dec 23:59:59 (Italian time)
          xmas: { start: Number(env.XMAS_START || 1798066800), end: Number(env.XMAS_END || 1798757999) },
        });
      // the address the internet sees for the caller (for direct connections to a hosted world)
      if (p === "/myip") return json({ ip: req.headers.get("cf-connecting-ip") || "" });

      // Google sign-in ("TV and limited input" device flow). The client secret stays on the server.
      if (p === "/auth/google/start" && req.method === "POST") {
        if (!googleReady(env)) return err("Google sign-in is not configured on the server yet", 503);
        const r = await googleForm(GOOGLE_DEVICE, { client_id: env.GOOGLE_CLIENT_ID, scope: "openid email profile" });
        if (r.status !== 200) return err("Google: " + (r.body.error_description || r.body.error || "error"), 502);
        return json({ device_code: r.body.device_code, user_code: r.body.user_code, verification_url: r.body.verification_url, interval: r.body.interval || 5, expires_in: r.body.expires_in });
      }
      if (p === "/auth/google/poll" && req.method === "POST") {
        if (!googleReady(env)) return err("Google sign-in is not configured on the server yet", 503);
        const { device_code } = await req.json();
        const r = await googleForm(GOOGLE_TOKEN, {
          client_id: env.GOOGLE_CLIENT_ID,
          client_secret: env.GOOGLE_CLIENT_SECRET,
          device_code: String(device_code || ""),
          grant_type: "urn:ietf:params:oauth:grant-type:device_code",
        });
        if (r.status !== 200) {
          const e = r.body.error || "error";
          if (e === "authorization_pending" || e === "slow_down") return json({ pending: true, slow: e === "slow_down" });
          if (e === "access_denied") return err("Sign-in was cancelled", 401);
          if (e === "expired_token") return err("The code expired - please try again", 401);
          return err("Google: " + (r.body.error_description || e), 401);
        }
        // the id_token comes straight from Google over TLS, so its claims can be trusted
        const parts = String(r.body.id_token || "").split(".");
        if (parts.length !== 3) return err("Google sign-in failed", 401);
        const claims = JSON.parse(dec.decode(b64urlDecode(parts[1])));
        if (claims.aud !== env.GOOGLE_CLIENT_ID || !claims.sub) return err("Google sign-in failed", 401);
        return login(env, "g:" + claims.sub);
      }
      if (p === "/auth/dev" && req.method === "POST") {
        if (env.DEV_LOGIN !== "1") return err("disabled", 404);
        const { id } = await req.json();
        return login(env, "dev:" + id);
      }

      // ---- joining a room: verified with a one-minute ticket
      const wsm = p.match(/^\/rooms\/([A-Z0-9]{6})\/ws$/);
      if (wsm) {
        if (req.headers.get("upgrade") !== "websocket") return err("expected websocket", 426);
        const t = await readTicket(env, url.searchParams.get("ticket"));
        if (!t || t.room !== wsm[1]) return err("invalid or expired ticket", 401);
        const room = await env.DB.prepare("SELECT host FROM rooms WHERE code = ?").bind(wsm[1]).first();
        if (!room) return err("This world is no longer open", 404);
        const stub = env.ROOMS.get(env.ROOMS.idFromName(wsm[1]));
        const h = new Headers();
        h.set("upgrade", "websocket");
        h.set("x-role", room.host === t.uid ? "host" : "client");
        h.set("x-name", t.name);
        h.set("x-uid", t.uid);
        return stub.fetch(new Request("https://room.internal/ws", { headers: h }));
      }

      const me = await authUser(req, env, url);
      if (!me) return err("not signed in", 401);

      if (p === "/me") return json({ name: me.name, expires: me.expires });

      // the player's profile (character look, achievements), the same on every computer
      if (p === "/profile" && req.method === "GET") {
        const r = await env.DB.prepare("SELECT look, ach, updated FROM profiles WHERE user = ?").bind(me.id).first();
        return json({ look: r ? r.look : null, ach: r ? r.ach : null, updated: r ? r.updated : 0 });
      }
      if (p === "/profile" && req.method === "POST") {
        const b = await req.json().catch(() => ({}));
        const look = typeof b.look === "string" && LOOK_RE.test(b.look) && b.look.split(",").every((x) => +x <= 255) ? b.look : null;
        const ach = typeof b.ach === "string" && ACH_RE.test(b.ach) ? b.ach : null;
        if (look === null && ach === null) return err("nothing to save");
        await env.DB.prepare(
          "INSERT INTO profiles (user, look, ach, updated) VALUES (?, ?, ?, ?) ON CONFLICT(user) DO UPDATE SET look = COALESCE(excluded.look, profiles.look), ach = COALESCE(excluded.ach, profiles.ach), updated = excluded.updated"
        ).bind(me.id, look, ach, now()).run();
        return json({ ok: true });
      }

      if (p === "/name" && req.method === "POST") {
        const { name } = await req.json();
        if (me.name) return err("you already have a name");
        if (!NAME_RE.test(name || "")) return err("Name must be 3-16 letters, numbers or _");
        if (await userByName(env, name)) return err("That name is already taken");
        try {
          await env.DB.prepare("UPDATE users SET name = ? WHERE id = ? AND name IS NULL").bind(name, me.id).run();
        } catch (e) {
          return err("That name is already taken");
        }
        return json({ name });
      }
      if (!me.name) return err("choose a name first", 403);

      if (p === "/presence" && req.method === "POST") {
        const b = await req.json().catch(() => ({}));
        await env.DB.prepare("INSERT INTO presence (user, last_seen, status, room, world) VALUES (?, ?, ?, ?, ?) ON CONFLICT(user) DO UPDATE SET last_seen = excluded.last_seen, status = excluded.status, room = excluded.room, world = excluded.world")
          .bind(me.id, now(), String(b.status || "online").slice(0, 40), b.room ? String(b.room).slice(0, 12) : null, b.world ? String(b.world).slice(0, 40) : null)
          .run();
        const game = /^\d{1,3}\.\d{1,3}\.\d{1,3}$/.test(String(b.game || "")) ? String(b.game) : null;
        const launcher = Number.isInteger(b.launcher) && b.launcher > 0 && b.launcher < 10000 ? b.launcher : null;
        const os = ["Windows", "Linux"].includes(b.os) ? b.os : null;
        if (game || launcher || os) {
          await env.DB.prepare("INSERT INTO clients (user, game, launcher, os, updated) VALUES (?, ?, ?, ?, ?) ON CONFLICT(user) DO UPDATE SET game = COALESCE(excluded.game, game), launcher = COALESCE(excluded.launcher, launcher), os = COALESCE(excluded.os, os), updated = excluded.updated")
            .bind(me.id, game, launcher, os, now())
            .run();
        }
        return json({ ok: true });
      }

      // ---- the owner's view of every player (only for the accounts named in ADMIN_NAMES)
      if (p === "/admin/players" && req.method === "GET") {
        const admins = String(env.ADMIN_NAMES || "").split(",").map((s) => s.trim().toLowerCase()).filter(Boolean);
        if (!admins.includes(String(me.name).toLowerCase())) return err("not allowed", 403);
        const rows = await env.DB.prepare(
          `SELECT u.name, u.created, p.last_seen, p.status, p.world, p.room, c.game, c.launcher, c.os
           FROM users u LEFT JOIN presence p ON p.user = u.id LEFT JOIN clients c ON c.user = u.id
           WHERE u.name IS NOT NULL ORDER BY p.last_seen DESC`
        ).all();
        const t = now();
        const players = rows.results.map((r) => ({
          name: r.name,
          online: !!(r.last_seen && r.last_seen > t - ONLINE_SECS),
          seen: r.last_seen ? t - r.last_seen : null,
          since: t - r.created,
          status: r.status || null,
          world: r.world || null,
          hosting: !!r.room,
          game: r.game || null,
          launcher: r.launcher || null,
          os: r.os || null,
        }));
        const unnamed = await env.DB.prepare("SELECT COUNT(*) AS n FROM users WHERE name IS NULL").first();
        return json({ now: t, players, unnamed: unnamed ? unnamed.n : 0 });
      }

      if (p === "/friends" && req.method === "GET") {
        const rows = await env.DB.prepare(
          `SELECT f.a, f.b, f.status, ua.name AS an, ub.name AS bn, p.last_seen, p.status AS pst, p.room, p.world
           FROM friends f JOIN users ua ON ua.id = f.a JOIN users ub ON ub.id = f.b
           LEFT JOIN presence p ON p.user = (CASE WHEN f.a = ? THEN f.b ELSE f.a END)
           WHERE f.a = ? OR f.b = ?`
        ).bind(me.id, me.id, me.id).all();
        const friends = [], incoming = [], outgoing = [];
        const unreadRows = await env.DB.prepare("SELECT u.name AS name, COUNT(*) AS n FROM messages m JOIN users u ON u.id = m.from_user WHERE m.to_user = ? AND m.seen = 0 GROUP BY m.from_user").bind(me.id).all();
        const unread = {};
        for (const u of unreadRows.results) unread[u.name] = u.n;
        for (const r of rows.results) {
          const other = r.a === me.id ? r.bn : r.an;
          if (r.status === "accepted") {
            const online = r.last_seen && r.last_seen > now() - ONLINE_SECS;
            friends.push({ name: other, online: !!online, status: online ? r.pst : "offline", room: online ? r.room : null, world: online ? r.world : null, unread: unread[other] || 0, seen: r.last_seen ? Math.max(0, now() - r.last_seen) : null });
          } else if (r.b === me.id) incoming.push(other);
          else outgoing.push(other);
        }
        friends.sort((x, y) => (y.online - x.online) || x.name.localeCompare(y.name));
        return json({ friends, incoming, outgoing });
      }
      if (p === "/friends/add" && req.method === "POST") {
        const { name } = await req.json();
        const u = await userByName(env, name || "");
        if (!u) return err("No player called " + name);
        if (u.id === me.id) return err("You can't add yourself");
        const rev = await env.DB.prepare("SELECT status FROM friends WHERE a = ? AND b = ?").bind(u.id, me.id).first();
        if (rev) {
          await env.DB.prepare("UPDATE friends SET status = 'accepted' WHERE a = ? AND b = ?").bind(u.id, me.id).run();
          return json({ ok: true, accepted: true });
        }
        await env.DB.prepare("INSERT OR IGNORE INTO friends (a, b, status, created) VALUES (?, ?, 'pending', ?)").bind(me.id, u.id, now()).run();
        return json({ ok: true, pending: true });
      }
      if (p === "/friends/accept" && req.method === "POST") {
        const { name } = await req.json();
        const u = await userByName(env, name || "");
        if (!u) return err("No player called " + name);
        await env.DB.prepare("UPDATE friends SET status = 'accepted' WHERE a = ? AND b = ?").bind(u.id, me.id).run();
        return json({ ok: true });
      }
      if (p === "/friends/decline" && req.method === "POST") {
        const { name } = await req.json();
        const u = await userByName(env, name || "");
        if (!u) return err("No player called " + name);
        await env.DB.prepare("DELETE FROM friends WHERE a = ? AND b = ? AND status = 'pending'").bind(u.id, me.id).run();
        return json({ ok: true });
      }

      // ---- private messages between friends (kept 30 days)
      if (p === "/messages" && req.method === "POST") {
        const b = await req.json().catch(() => ({}));
        const text = String(b.text || "").replace(/[\u0000-\u001f]/g, " ").trim().slice(0, 240);
        if (!text) return err("Empty message");
        const u = await userByName(env, b.name || "");
        if (!u) return err("No player called " + b.name);
        if (!(await areFriends(env, me.id, u.id))) return err("You can only write to friends");
        const recent = await env.DB.prepare("SELECT COUNT(*) AS n FROM messages WHERE from_user = ? AND created > ?").bind(me.id, now() - 60).first();
        if (recent && recent.n >= 20) return err("Slow down a little", 429);
        await env.DB.prepare("INSERT INTO messages (from_user, to_user, text, created) VALUES (?, ?, ?, ?)").bind(me.id, u.id, text, now()).run();
        await env.DB.prepare("DELETE FROM messages WHERE created < ?").bind(now() - 30 * 86400).run();
        return json({ ok: true });
      }
      if (p === "/messages" && req.method === "GET") {
        const u = await userByName(env, url.searchParams.get("with") || "");
        if (!u) return err("No such player");
        if (!(await areFriends(env, me.id, u.id))) return err("You can only write to friends");
        const rows = await env.DB.prepare(
          "SELECT id, from_user, text, created FROM messages WHERE (from_user = ? AND to_user = ?) OR (from_user = ? AND to_user = ?) ORDER BY id DESC LIMIT 60"
        ).bind(me.id, u.id, u.id, me.id).all();
        await env.DB.prepare("UPDATE messages SET seen = 1 WHERE from_user = ? AND to_user = ? AND seen = 0").bind(u.id, me.id).run();
        const messages = rows.results.reverse().map((m) => ({ mine: m.from_user === me.id, text: m.text, at: m.created }));
        return json({ messages });
      }

      if (p === "/friends/remove" && req.method === "POST") {
        const { name } = await req.json();
        const u = await userByName(env, name || "");
        if (!u) return err("No player called " + name);
        await env.DB.prepare("DELETE FROM friends WHERE (a = ? AND b = ?) OR (a = ? AND b = ?)").bind(me.id, u.id, u.id, me.id).run();
        return json({ ok: true });
      }

      if (p === "/rooms" && req.method === "POST") {
        const b = await req.json().catch(() => ({}));
        await env.DB.prepare("DELETE FROM rooms WHERE host = ?").bind(me.id).run();
        let code = roomCode();
        for (let i = 0; i < 5 && (await env.DB.prepare("SELECT 1 FROM rooms WHERE code = ?").bind(code).first()); i++) code = roomCode();
        await env.DB.prepare("INSERT INTO rooms (code, host, world, created) VALUES (?, ?, ?, ?)").bind(code, me.id, String(b.world || "").slice(0, 40), now()).run();
        return json({ room: code });
      }
      if (p === "/invite" && req.method === "POST") {
        const { name, room } = await req.json();
        const u = await userByName(env, name || "");
        if (!u) return err("No player called " + name);
        if (!(await areFriends(env, me.id, u.id))) return err("You can only invite friends");
        const r = await env.DB.prepare("SELECT 1 FROM rooms WHERE code = ? AND host = ?").bind(room, me.id).first();
        if (!r) return err("Open your world to friends first");
        await env.DB.prepare("INSERT INTO invites (from_user, to_user, room, created) VALUES (?, ?, ?, ?)").bind(me.id, u.id, room, now()).run();
        return json({ ok: true });
      }
      if (p === "/invites" && req.method === "GET") {
        const rows = await env.DB.prepare(
          "SELECT i.id, u.name AS from_name, i.room, r.world FROM invites i JOIN users u ON u.id = i.from_user JOIN rooms r ON r.code = i.room WHERE i.to_user = ? AND i.created > ? ORDER BY i.id DESC LIMIT 10"
        ).bind(me.id, now() - 900).all();
        return json({ invites: rows.results });
      }
      if (p === "/invites/dismiss" && req.method === "POST") {
        const { id } = await req.json();
        await env.DB.prepare("DELETE FROM invites WHERE id = ? AND to_user = ?").bind(id, me.id).run();
        return json({ ok: true });
      }

      // direct connections: the host checks the ticket a player brought (it never sees their session)
      const rm = p.match(/^\/rooms\/([A-Z0-9]{6})\/redeem$/);
      if (rm && req.method === "POST") {
        const room = await env.DB.prepare("SELECT host FROM rooms WHERE code = ?").bind(rm[1]).first();
        if (!room || room.host !== me.id) return err("Not your world", 403);
        const b = await req.json().catch(() => ({}));
        const t = await readTicket(env, String(b.ticket || ""));
        // (the owner of a dedicated server joins it with the same account)
        if (!t || t.room !== rm[1]) return err("invalid or expired ticket", 401);
        const stub = env.ROOMS.get(env.ROOMS.idFromName(rm[1]));
        const r = await stub.fetch(new Request("https://room.internal/banned?uid=" + encodeURIComponent(t.uid)));
        const banned = (await r.json()).banned;
        if (banned) return err("You were removed from this world", 403);
        return json({ uid: t.uid, name: t.name });
      }

      const tm = p.match(/^\/rooms\/([A-Z0-9]{6})\/ticket$/);
      if (tm && req.method === "POST") {
        const room = await env.DB.prepare("SELECT host FROM rooms WHERE code = ?").bind(tm[1]).first();
        if (!room) return err("This world is no longer open", 404);
        if (room.host !== me.id) {
          // only friends of the host, or people the host invited, may join
          const invited = await env.DB.prepare("SELECT 1 FROM invites WHERE to_user = ? AND from_user = ? AND room = ?").bind(me.id, room.host, tm[1]).first();
          if (!invited && !(await areFriends(env, me.id, room.host))) return err("Only the host's friends can join this world", 403);
        }
        return json({ ticket: await makeTicket(env, { uid: me.id, name: me.name, room: tm[1] }) });
      }
      return err("not found", 404);
    } catch (e) {
      return err("server error: " + e.message, 500);
    }
  },
};

// One relay room per hosted world. The host is authoritative; this object only
// forwards messages: client -> host is prefixed with the client's id (u32 LE),
// host -> clients starts with the target id (0 = everyone).
// 24 players in a world: the host and 23 friends
const MAX_CLIENTS = 23;
const CLIENT_MAX_BYTES = 8 * 1024; // a client never needs to send more than this at once
const HOST_MAX_BYTES = 1024 * 1024;
const CLIENT_RATE = 80; // messages per second (burst bucket)
const HOST_RATE = 400;

export class Room {
  constructor(state, env) {
    this.state = state;
    this.buckets = new Map();
  }

  sockets(role) {
    return this.state.getWebSockets().filter((ws) => {
      const a = ws.deserializeAttachment();
      return a && a.role === role;
    });
  }

  // token bucket per socket: true if the message may pass
  allow(ws, a, rate) {
    const key = a.role + ":" + a.id;
    const t = Date.now() / 1000;
    let b = this.buckets.get(key);
    if (!b) b = { tokens: rate, t };
    b.tokens = Math.min(rate, b.tokens + (t - b.t) * rate);
    b.t = t;
    b.tokens -= 1;
    this.buckets.set(key, b);
    if (b.tokens < -rate) {
      ws.close(4008, "Too many messages");
      return false;
    }
    return b.tokens >= 0;
  }

  async fetch(req) {
    const u = new URL(req.url);
    if (u.pathname === "/banned") {
      const banned = (await this.state.storage.get("banned")) || [];
      return new Response(JSON.stringify({ banned: banned.includes(u.searchParams.get("uid")) }), { headers: { "content-type": "application/json" } });
    }
    const role = req.headers.get("x-role");
    const name = req.headers.get("x-name");
    const uid = req.headers.get("x-uid");
    const pair = new WebSocketPair();
    const [client, server] = Object.values(pair);
    const refuse = (msg) => {
      this.state.acceptWebSocket(server);
      server.serializeAttachment({ role: "dead", name, id: -1 });
      server.send(JSON.stringify({ t: "error", msg }));
      server.close(4004, msg);
      return new Response(null, { status: 101, webSocket: client });
    };
    if (role === "host") {
      for (const old of this.sockets("host")) old.close(4001, "host reconnected");
      this.state.acceptWebSocket(server);
      server.serializeAttachment({ role, name, uid, id: 0 });
      server.send(JSON.stringify({ t: "hosting" }));
    } else {
      const hosts = this.sockets("host");
      const banned = (await this.state.storage.get("banned")) || [];
      if (banned.includes(uid)) return refuse("You were removed from this world");
      if (hosts.length === 0) return refuse("The host is offline");
      // one connection per account
      for (const c of this.sockets("client")) if (c.deserializeAttachment().uid === uid) c.close(4002, "Joined from another place");
      if (this.sockets("client").length >= MAX_CLIENTS) return refuse("This world is full");
      this.state.acceptWebSocket(server);
      const next = ((await this.state.storage.get("next")) || 0) + 1;
      await this.state.storage.put("next", next);
      server.serializeAttachment({ role: "client", name, uid, id: next });
      server.send(JSON.stringify({ t: "joined", id: next }));
      hosts[0].send(JSON.stringify({ t: "join", id: next, name }));
    }
    return new Response(null, { status: 101, webSocket: client });
  }

  async webSocketMessage(ws, msg) {
    const a = ws.deserializeAttachment();
    if (!a) return;
    if (typeof msg === "string") {
      // the host can remove a player from its world
      if (a.role !== "host" || msg.length > 200) return;
      let m;
      try {
        m = JSON.parse(msg);
      } catch (e) {
        return;
      }
      // a player banned on a direct connection: remember them here too
      if (m.t === "ban" && typeof m.uid === "string") {
        const banned = (await this.state.storage.get("banned")) || [];
        if (!banned.includes(m.uid)) banned.push(m.uid);
        await this.state.storage.put("banned", banned.slice(-100));
        return;
      }
      if (m.t === "kick") {
        for (const c of this.sockets("client")) {
          const ca = c.deserializeAttachment();
          if (ca.id === m.id) {
            if (m.ban) {
              const banned = (await this.state.storage.get("banned")) || [];
              banned.push(ca.uid);
              await this.state.storage.put("banned", banned.slice(-100));
            }
            try {
              c.send(JSON.stringify({ t: "error", msg: m.full ? "This world is full" : m.ban ? "You were banned from this world" : "You were kicked from this world" }));
            } catch (e) {}
            c.close(4003, "kicked");
          }
        }
      }
      return;
    }
    const data = new Uint8Array(msg);
    if (a.role === "client") {
      if (data.length > CLIENT_MAX_BYTES || !this.allow(ws, a, CLIENT_RATE)) return;
      const host = this.sockets("host")[0];
      if (!host) return;
      const out = new Uint8Array(data.length + 4);
      new DataView(out.buffer).setUint32(0, a.id, true);
      out.set(data, 4);
      host.send(out);
    } else if (a.role === "host") {
      if (data.length < 4 || data.length > HOST_MAX_BYTES || !this.allow(ws, a, HOST_RATE)) return;
      const target = new DataView(data.buffer, data.byteOffset, 4).getUint32(0, true);
      const payload = data.subarray(4);
      for (const c of this.sockets("client")) {
        if (target === 0 || c.deserializeAttachment().id === target) c.send(payload);
      }
    }
  }

  webSocketClose(ws) {
    this.left(ws);
  }
  webSocketError(ws) {
    this.left(ws);
  }

  left(ws) {
    const a = ws.deserializeAttachment();
    if (!a) return;
    this.buckets.delete(a.role + ":" + a.id);
    if (a.role === "client") {
      for (const h of this.sockets("host")) h.send(JSON.stringify({ t: "leave", id: a.id }));
    } else if (a.role === "host") {
      for (const c of this.sockets("client")) {
        try {
          c.send(JSON.stringify({ t: "error", msg: "The host closed the world" }));
          c.close(4000, "host left");
        } catch (e) {}
      }
    }
    ws.serializeAttachment(null);
  }
}
