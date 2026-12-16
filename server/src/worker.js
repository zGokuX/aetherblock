// AetherBlock online services: accounts (Microsoft sign-in), unique names,
// friends, presence, invites and relay rooms for multiplayer.

const SESSION_DAYS = 7;
const ONLINE_SECS = 75;
const MS_JWKS = "https://login.microsoftonline.com/consumers/discovery/v2.0/keys";
const CONSUMERS_TID = "9188040d-6c67-4c5b-b112-36a304b66dad";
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

async function authUser(req, env, url) {
  const h = req.headers.get("authorization") || "";
  const token = h.startsWith("Bearer ") ? h.slice(7) : url.searchParams.get("token");
  const s = await readSession(env, token);
  if (!s) return null;
  const u = await env.DB.prepare("SELECT id, name FROM users WHERE id = ?").bind(s.uid).first();
  if (!u) return null;
  return { id: u.id, name: u.name, expires: s.exp };
}

let jwksCache = null;
let jwksTime = 0;
async function verifyMicrosoft(env, idToken) {
  const parts = idToken.split(".");
  if (parts.length !== 3) throw new Error("bad token");
  const header = JSON.parse(dec.decode(b64urlDecode(parts[0])));
  const payload = JSON.parse(dec.decode(b64urlDecode(parts[1])));
  if (!jwksCache || Date.now() - jwksTime > 3600_000) {
    jwksCache = await (await fetch(MS_JWKS)).json();
    jwksTime = Date.now();
  }
  const jwk = jwksCache.keys.find((k) => k.kid === header.kid);
  if (!jwk) throw new Error("unknown key");
  const key = await crypto.subtle.importKey("jwk", { kty: jwk.kty, n: jwk.n, e: jwk.e, alg: "RS256", ext: true }, { name: "RSASSA-PKCS1-v1_5", hash: "SHA-256" }, false, ["verify"]);
  const ok = await crypto.subtle.verify("RSASSA-PKCS1-v1_5", key, b64urlDecode(parts[2]), enc.encode(parts[0] + "." + parts[1]));
  if (!ok) throw new Error("bad signature");
  if (payload.aud !== env.MS_CLIENT_ID) throw new Error("wrong audience");
  if (!payload.exp || payload.exp < now() - 60) throw new Error("expired");
  if (payload.tid && payload.tid !== CONSUMERS_TID) throw new Error("only personal Microsoft accounts");
  return payload.oid || payload.sub;
}

async function login(env, uid) {
  const id = "ms:" + uid;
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

export default {
  async fetch(req, env) {
    const url = new URL(req.url);
    const p = url.pathname;
    try {
      if (req.method === "OPTIONS") return new Response(null, { headers: { "access-control-allow-origin": "*", "access-control-allow-headers": "*" } });
      if (p === "/" || p === "/health") return json({ ok: true, service: "aetherblock", time: now() });
      if (p === "/config") return json({ ms_client_id: env.MS_CLIENT_ID, session_days: SESSION_DAYS });

      if (p === "/auth/microsoft" && req.method === "POST") {
        const { id_token } = await req.json();
        let uid;
        try {
          uid = await verifyMicrosoft(env, id_token || "");
        } catch (e) {
          return err("Microsoft sign-in failed: " + e.message, 401);
        }
        return login(env, uid);
      }
      if (p === "/auth/dev" && req.method === "POST") {
        if (env.DEV_LOGIN !== "1") return err("disabled", 404);
        const { id } = await req.json();
        return login(env, "dev-" + id);
      }

      const me = await authUser(req, env, url);
      if (!me) return err("not signed in", 401);

      if (p === "/me") return json({ name: me.name, expires: me.expires });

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
        return json({ ok: true });
      }

      if (p === "/friends" && req.method === "GET") {
        const rows = await env.DB.prepare(
          `SELECT f.a, f.b, f.status, ua.name AS an, ub.name AS bn, p.last_seen, p.status AS pst, p.room, p.world
           FROM friends f JOIN users ua ON ua.id = f.a JOIN users ub ON ub.id = f.b
           LEFT JOIN presence p ON p.user = (CASE WHEN f.a = ? THEN f.b ELSE f.a END)
           WHERE f.a = ? OR f.b = ?`
        ).bind(me.id, me.id, me.id).all();
        const friends = [], incoming = [], outgoing = [];
        for (const r of rows.results) {
          const other = r.a === me.id ? r.bn : r.an;
          if (r.status === "accepted") {
            const online = r.last_seen && r.last_seen > now() - ONLINE_SECS;
            friends.push({ name: other, online: !!online, status: online ? r.pst : "offline", room: online ? r.room : null, world: online ? r.world : null });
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

      const m = p.match(/^\/rooms\/([A-Z0-9]{6})\/ws$/);
      if (m) {
        if (req.headers.get("upgrade") !== "websocket") return err("expected websocket", 426);
        const room = await env.DB.prepare("SELECT host FROM rooms WHERE code = ?").bind(m[1]).first();
        if (!room) return err("This world is no longer open", 404);
        const role = room.host === me.id ? "host" : "client";
        const stub = env.ROOMS.get(env.ROOMS.idFromName(m[1]));
        const h = new Headers(req.headers);
        h.set("x-role", role);
        h.set("x-name", me.name);
        return stub.fetch(new Request(req.url, { headers: h }));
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
export class Room {
  constructor(state, env) {
    this.state = state;
  }

  sockets(role) {
    return this.state.getWebSockets().filter((ws) => {
      const a = ws.deserializeAttachment();
      return a && a.role === role;
    });
  }

  async fetch(req) {
    const role = req.headers.get("x-role");
    const name = req.headers.get("x-name");
    const pair = new WebSocketPair();
    const [client, server] = Object.values(pair);
    if (role === "host") {
      for (const old of this.sockets("host")) old.close(4001, "host reconnected");
      this.state.acceptWebSocket(server);
      server.serializeAttachment({ role, name, id: 0 });
      server.send(JSON.stringify({ t: "hosting" }));
    } else {
      const hosts = this.sockets("host");
      this.state.acceptWebSocket(server);
      if (hosts.length === 0) {
        server.serializeAttachment({ role: "dead", name, id: -1 });
        server.send(JSON.stringify({ t: "error", msg: "The host is offline" }));
        server.close(4004, "host offline");
      } else {
        const next = ((await this.state.storage.get("next")) || 0) + 1;
        await this.state.storage.put("next", next);
        server.serializeAttachment({ role: "client", name, id: next });
        server.send(JSON.stringify({ t: "joined", id: next }));
        hosts[0].send(JSON.stringify({ t: "join", id: next, name }));
      }
    }
    return new Response(null, { status: 101, webSocket: client });
  }

  webSocketMessage(ws, msg) {
    const a = ws.deserializeAttachment();
    if (!a || typeof msg === "string") return;
    const data = new Uint8Array(msg);
    if (a.role === "client") {
      const host = this.sockets("host")[0];
      if (!host) return;
      const out = new Uint8Array(data.length + 4);
      new DataView(out.buffer).setUint32(0, a.id, true);
      out.set(data, 4);
      host.send(out);
    } else if (a.role === "host") {
      if (data.length < 4) return;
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
