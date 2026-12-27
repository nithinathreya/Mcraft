// MCraft Hybrid Edge Backend — Zero-Dependency MIT ES-Module Cloudflare Worker
// Includes:
//   - SchoolRoomDO (Durable Object using WebSocket Hibernation API — zero idle cost)
//   - D1 SQLite endpoints for Staff Chat, Stickies Board, and Published .ics Calendar
//   - DPDP Act 2023 compliant: zero student PII is ever accepted or stored here.

const DEFAULT_CHANNELS = [
  { id: "announcements", name: "announcements", kind: "announcement" },
  { id: "staffroom", name: "staffroom", kind: "public" },
  { id: "exams", name: "exams-coord", kind: "department" },
];

function jsonResp(data, status = 200, extraHeaders = {}) {
  return new Response(JSON.stringify(data), {
    status,
    headers: {
      "Content-Type": "application/json; charset=utf-8",
      "Cache-Control": "no-store, no-cache, must-revalidate",
      "X-Content-Type-Options": "nosniff",
      "Referrer-Policy": "no-referrer",
      "Access-Control-Allow-Origin": "*",
      "Access-Control-Allow-Headers": "Authorization, Content-Type, X-MCraft-Actor, X-MCraft-Role",
      "Access-Control-Allow-Methods": "GET, POST, PUT, DELETE, OPTIONS",
      ...extraHeaders,
    },
  });
}

async function constantTimeEqual(a, b) {
  const enc = new TextEncoder();
  const [ha, hb] = await Promise.all([
    crypto.subtle.digest("SHA-256", enc.encode(String(a ?? ""))),
    crypto.subtle.digest("SHA-256", enc.encode(String(b ?? ""))),
  ]);
  const va = new Uint8Array(ha);
  const vb = new Uint8Array(hb);
  let diff = 0;
  for (let i = 0; i < va.length; i++) {
    diff |= va[i] ^ vb[i];
  }
  return diff === 0;
}

async function verifyBearerAuth(request, env) {
  if (!env.SCHOOL_SYNC_SECRET) return false;
  const auth = request.headers.get("Authorization") || "";
  if (auth.startsWith("Bearer ")) {
    const token = auth.slice(7).trim();
    return constantTimeEqual(token, env.SCHOOL_SYNC_SECRET);
  }
  // Allow query token fallback solely for browser WebSocket upgrades (cannot set custom headers)
  const url = new URL(request.url);
  if (url.pathname === "/api/edge/ws") {
    const qToken = url.searchParams.get("token") || "";
    return qToken.length > 0 && constantTimeEqual(qToken, env.SCHOOL_SYNC_SECRET);
  }
  return false;
}

async function ensureDefaultChannels(db) {
  const now = new Date().toISOString();
  for (const ch of DEFAULT_CHANNELS) {
    await db
      .prepare(
        "INSERT OR IGNORE INTO edge_channels (id, name, kind, created_by, created_at) VALUES (?, ?, ?, ?, ?)"
      )
      .bind(ch.id, ch.name, ch.kind, "system", now)
      .run();
  }
}

export class SchoolRoomDO {
  constructor(ctx, env) {
    this.ctx = ctx;
    this.env = env;
  }

  async fetch(request) {
    const upgradeHeader = request.headers.get("Upgrade");
    if (upgradeHeader !== "websocket") {
      return new Response("Expected Upgrade: websocket", { status: 426 });
    }
    const url = new URL(request.url);
    const room = url.searchParams.get("room") || "chat:staffroom";
    const actor = url.searchParams.get("actor") || "Teacher";
    const role = url.searchParams.get("role") || "teacher";

    const pair = new WebSocketPair();
    const client = pair[0];
    const server = pair[1];

    // WebSocket Hibernation API: zero idle Durable Object billing
    this.ctx.acceptWebSocket(server);
    server.serializeAttachment({ room, actor, role, joinedAt: Date.now() });

    // Broadcast updated presence count to peers in the room
    this.broadcastPresence();

    return new Response(null, { status: 101, webSocket: client });
  }

  broadcastPresence() {
    const sockets = this.ctx.getWebSockets();
    const members = [];
    const seen = new Set();
    for (const ws of sockets) {
      const meta = ws.deserializeAttachment() || {};
      const label = String(meta.actor || "Teacher");
      if (!seen.has(label)) {
        seen.add(label);
        members.push({ actor: label, role: meta.role || "teacher" });
      }
    }
    const payload = JSON.stringify({ type: "presence", count: sockets.length, members });
    for (const ws of sockets) {
      try {
        ws.send(payload);
      } catch {
        // Ignore stale sockets
      }
    }
  }

  async webSocketMessage(ws, message) {
    const meta = ws.deserializeAttachment() || { room: "chat:staffroom", actor: "Teacher", role: "teacher" };
    const room = String(meta.room || "");

    // Binary frames: Yjs / CRDT live co-editing update relay for collab:<doc_id>
    if (typeof message !== "string") {
      for (const peer of this.ctx.getWebSockets()) {
        if (peer !== ws) {
          try {
            peer.send(message);
          } catch {
            // Ignore closed sockets
          }
        }
      }
      return;
    }

    let parsed;
    try {
      parsed = JSON.parse(message);
    } catch {
      return;
    }

    // Real-time staff chat message persistence + broadcast
    if (room.startsWith("chat:") && parsed.type === "message" && typeof parsed.body === "string") {
      const channelId = room.slice(5);
      const cleanBody = parsed.body.trim().slice(0, 4000);
      if (!cleanBody) return;
      const msgRecord = {
        id: typeof parsed.id === "string" && parsed.id ? parsed.id : crypto.randomUUID(),
        channel_id: channelId,
        sender_id: String(parsed.sender_id || meta.actor || "unknown"),
        sender_name: String(parsed.sender_name || meta.actor || "Teacher"),
        sender_role: String(parsed.sender_role || meta.role || "teacher"),
        body: cleanBody,
        attachment_ref: parsed.attachment_ref ? String(parsed.attachment_ref) : null,
        created_at: new Date().toISOString(),
      };
      if (this.env.DB) {
        await this.env.DB.prepare(
          `INSERT OR IGNORE INTO edge_messages
           (id, channel_id, sender_id, sender_name, sender_role, body, attachment_ref, created_at)
           VALUES (?, ?, ?, ?, ?, ?, ?, ?)`
        )
          .bind(
            msgRecord.id,
            msgRecord.channel_id,
            msgRecord.sender_id,
            msgRecord.sender_name,
            msgRecord.sender_role,
            msgRecord.body,
            msgRecord.attachment_ref,
            msgRecord.created_at
          )
          .run();
      }
      const out = JSON.stringify({ type: "message", data: msgRecord });
      for (const peer of this.ctx.getWebSockets()) {
        try {
          peer.send(out);
        } catch {
          // Ignore stale sockets
        }
      }
      return;
    }

    // Typing indicators or JSON CRDT updates (relay only, do not persist)
    if (parsed.type === "typing" || parsed.type === "yjs_update" || parsed.type === "sticky_changed") {
      const out = JSON.stringify({ ...parsed, actor: meta.actor, role: meta.role });
      for (const peer of this.ctx.getWebSockets()) {
        if (peer !== ws) {
          try {
            peer.send(out);
          } catch {
            // Ignore stale sockets
          }
        }
      }
    }
  }

  async webSocketClose(ws) {
    try {
      ws.close(1000, "closed");
    } catch {
      // Ignore already closed
    }
    this.broadcastPresence();
  }
}

export default {
  async fetch(request, env) {
    if (request.method === "OPTIONS") {
      return jsonResp({ ok: true }, 204);
    }

    const url = new URL(request.url);
    const path = url.pathname;

    // 1. Public health check (no secret required; returns zero PII)
    if (path === "/api/edge/health" && request.method === "GET") {
      let d1Ok = false;
      try {
        if (env.DB) {
          const row = await env.DB.prepare("SELECT 1 AS ok").first();
          d1Ok = Boolean(row && row.ok === 1);
        }
      } catch {
        d1Ok = false;
      }
      return jsonResp({
        ok: true,
        d1_ok: d1Ok,
        version: "1.0.0",
        region: env.REGION_HINT || "apac",
        server_time: new Date().toISOString(),
      });
    }

    // 2. Token-protected read-only iCalendar subscription feed
    if (path === "/api/edge/calendar.ics" && request.method === "GET") {
      const feedToken = url.searchParams.get("token") || "";
      if (!env.ICS_FEED_TOKEN || !(await constantTimeEqual(feedToken, env.ICS_FEED_TOKEN))) {
        return new Response("Forbidden: invalid calendar feed token", { status: 403 });
      }
      const row = await env.DB.prepare(
        "SELECT ics_content FROM edge_published_calendar WHERE id = 'primary' LIMIT 1"
      ).first();
      const ics =
        (row && row.ics_content) ||
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//MCraft//School Calendar//EN\r\nEND:VCALENDAR\r\n";
      return new Response(ics, {
        status: 200,
        headers: {
          "Content-Type": "text/calendar; charset=utf-8",
          "Content-Disposition": 'inline; filename="mcraft-school-calendar.ics"',
          "Cache-Control": "no-cache, max-age=300",
          "X-Content-Type-Options": "nosniff",
        },
      });
    }

    // 3. All remaining endpoints require SCHOOL_SYNC_SECRET bearer auth
    const authorized = await verifyBearerAuth(request, env);
    if (!authorized) {
      return jsonResp({ ok: false, error: "Unauthorized: invalid school sync secret" }, 401);
    }

    // 4. WebSocket upgrade routed to Durable Object room
    if (path === "/api/edge/ws") {
      const room = url.searchParams.get("room") || "chat:staffroom";
      const id = env.CHAT_ROOM.idFromName(room);
      const stub = env.CHAT_ROOM.get(id);
      return stub.fetch(request);
    }

    // 5. Channels
    if (path === "/api/edge/channels" && request.method === "GET") {
      await ensureDefaultChannels(env.DB);
      const res = await env.DB.prepare(
        "SELECT id, name, kind, created_by, created_at FROM edge_channels ORDER BY created_at ASC"
      ).all();
      return jsonResp({ ok: true, channels: res.results || [] });
    }

    if (path === "/api/edge/channels" && request.method === "POST") {
      const body = await request.json();
      const rawName = String(body.name || "").trim().toLowerCase().replace(/[^a-z0-9-_]/g, "-");
      if (!rawName) return jsonResp({ ok: false, error: "Channel name is required" }, 400);
      const id = String(body.id || rawName).slice(0, 64);
      const kind = String(body.kind || "department");
      const createdBy = String(body.created_by || "staff");
      const now = new Date().toISOString();
      await env.DB.prepare(
        "INSERT OR IGNORE INTO edge_channels (id, name, kind, created_by, created_at) VALUES (?, ?, ?, ?, ?)"
      )
        .bind(id, rawName, kind, createdBy, now)
        .run();
      return jsonResp({ ok: true, channel: { id, name: rawName, kind, created_by: createdBy, created_at: now } });
    }

    // 6. Messages (delta fetch & insert)
    if (path === "/api/edge/messages" && request.method === "GET") {
      const channelId = url.searchParams.get("channel_id") || "staffroom";
      const since = url.searchParams.get("since") || "";
      const limit = Math.min(200, Math.max(1, Number(url.searchParams.get("limit") || 100)));
      const res = since
        ? await env.DB.prepare(
            `SELECT id, channel_id, sender_id, sender_name, sender_role, body, attachment_ref, created_at
             FROM edge_messages WHERE channel_id = ? AND created_at > ?
             ORDER BY created_at ASC LIMIT ?`
          )
            .bind(channelId, since, limit)
            .all()
        : await env.DB.prepare(
            `SELECT id, channel_id, sender_id, sender_name, sender_role, body, attachment_ref, created_at
             FROM edge_messages WHERE channel_id = ?
             ORDER BY created_at DESC LIMIT ?`
          )
            .bind(channelId, limit)
            .all();
      const rows = res.results || [];
      if (!since) rows.reverse();
      return jsonResp({ ok: true, messages: rows });
    }

    if (path === "/api/edge/messages" && request.method === "POST") {
      const body = await request.json();
      const channelId = String(body.channel_id || "staffroom");
      const cleanBody = String(body.body || "").trim().slice(0, 4000);
      if (!cleanBody) return jsonResp({ ok: false, error: "Message body required" }, 400);
      const record = {
        id: String(body.id || crypto.randomUUID()),
        channel_id: channelId,
        sender_id: String(body.sender_id || "unknown"),
        sender_name: String(body.sender_name || "Teacher"),
        sender_role: String(body.sender_role || "teacher"),
        body: cleanBody,
        attachment_ref: body.attachment_ref ? String(body.attachment_ref) : null,
        created_at: new Date().toISOString(),
      };
      await env.DB.prepare(
        `INSERT OR REPLACE INTO edge_messages
         (id, channel_id, sender_id, sender_name, sender_role, body, attachment_ref, created_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?)`
      )
        .bind(
          record.id,
          record.channel_id,
          record.sender_id,
          record.sender_name,
          record.sender_role,
          record.body,
          record.attachment_ref,
          record.created_at
        )
        .run();
      return jsonResp({ ok: true, message: record });
    }

    // 7. Stickies / Task Board
    if (path === "/api/edge/stickies" && request.method === "GET") {
      const res = await env.DB.prepare(
        `SELECT id, column_id, title, notes, assignee_name, color, updated_by, updated_at, deleted
         FROM edge_stickies WHERE deleted = 0 ORDER BY updated_at DESC LIMIT 250`
      ).all();
      return jsonResp({ ok: true, stickies: res.results || [] });
    }

    if (path === "/api/edge/stickies" && request.method === "POST") {
      const s = await request.json();
      const id = String(s.id || crypto.randomUUID());
      const columnId = ["todo", "doing", "done"].includes(s.column_id) ? s.column_id : "todo";
      const title = String(s.title || "").trim().slice(0, 200);
      if (!title && !s.deleted) return jsonResp({ ok: false, error: "Title required" }, 400);
      const notes = String(s.notes || "").slice(0, 2000);
      const assigneeName = s.assignee_name ? String(s.assignee_name).slice(0, 120) : null;
      const color = String(s.color || "paper");
      const updatedBy = String(s.updated_by || "Teacher");
      const updatedAt = new Date().toISOString();
      const deleted = s.deleted ? 1 : 0;
      await env.DB.prepare(
        `INSERT OR REPLACE INTO edge_stickies
         (id, column_id, title, notes, assignee_name, color, updated_by, updated_at, deleted)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)`
      )
        .bind(id, columnId, title, notes, assigneeName, color, updatedBy, updatedAt, deleted)
        .run();
      return jsonResp({
        ok: true,
        sticky: {
          id,
          column_id: columnId,
          title,
          notes,
          assignee_name: assigneeName,
          color,
          updated_by: updatedBy,
          updated_at: updatedAt,
          deleted,
        },
      });
    }

    // 8. Publish non-PII school calendar (.ics) to D1
    if (path === "/api/edge/calendar/publish" && request.method === "POST") {
      const body = await request.json();
      const icsContent = String(body.ics_content || "");
      if (!icsContent.includes("BEGIN:VCALENDAR")) {
        return jsonResp({ ok: false, error: "Invalid RFC 5545 iCalendar payload" }, 400);
      }
      const now = new Date().toISOString();
      await env.DB.prepare(
        "INSERT OR REPLACE INTO edge_published_calendar (id, ics_content, updated_at) VALUES ('primary', ?, ?)"
      )
        .bind(icsContent, now)
        .run();
      return jsonResp({ ok: true, updated_at: now });
    }

    return jsonResp({ ok: false, error: "Not found" }, 404);
  },
};
