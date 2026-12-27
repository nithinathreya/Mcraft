import React, { useCallback, useEffect, useRef, useState } from "react";
import { Hash, Plus, RefreshCw, Send, Users, Wifi, WifiOff } from "lucide-react";
import { SurfaceCard } from "@/components/common/SurfaceCard";
import { tauriApi } from "@/lib/tauriApi";
import type { EdgeChannel, EdgeMessage } from "@/lib/types";
import { useAppStore } from "@/store/appStore";

interface StaffChatTabProps {
  edgeConfigured: boolean;
}

export const StaffChatTab: React.FC<StaffChatTabProps> = ({ edgeConfigured }) => {
  const activeSession = useAppStore((s) => s.activeSession);
  const transportMode = useAppStore((s) => s.transportMode);
  const lanHostRunning = useAppStore((s) => Boolean(s.lanHost?.running));
  const collabSyncRev = useAppStore((s) => s.lanSyncRevisions.collab ?? 0);
  const isLanClient = transportMode !== "local_tauri";
  const [channels, setChannels] = useState<EdgeChannel[]>([]);
  const [activeChannelId, setActiveChannelId] = useState("staffroom");
  const [messages, setMessages] = useState<EdgeMessage[]>([]);
  const [draft, setDraft] = useState("");
  const [newChannelName, setNewChannelName] = useState("");
  const [showAddChannel, setShowAddChannel] = useState(false);
  const [sending, setSending] = useState(false);
  const [syncing, setSyncing] = useState(false);
  const [wsConnected, setWsConnected] = useState(false);
  const [onlineCount, setOnlineCount] = useState(1);
  const wsRef = useRef<WebSocket | null>(null);
  const bottomRef = useRef<HTMLDivElement | null>(null);

  const loadChannels = useCallback(async () => {
    try {
      const list = await tauriApi.cfListChannels();
      setChannels(list);
      if (list.length > 0 && !list.some((c) => c.id === activeChannelId)) {
        setActiveChannelId(list[0].id);
      }
    } catch {
      // Offline cache fallback handled by Rust
    }
  }, [activeChannelId]);

  const syncMessages = useCallback(async (channelId: string) => {
    setSyncing(true);
    try {
      const list = await tauriApi.cfSyncMessages(channelId);
      setMessages(list);
    } finally {
      setSyncing(false);
    }
  }, []);

  useEffect(() => {
    loadChannels();
  }, [loadChannels]);

  useEffect(() => {
    syncMessages(activeChannelId);
  }, [activeChannelId, syncMessages]);

  // Real-time refresh when ANY peer over School LAN posts a message or creates a channel (SSE)
  useEffect(() => {
    if (collabSyncRev === 0) return;
    loadChannels();
    syncMessages(activeChannelId);
  }, [collabSyncRev, activeChannelId, loadChannels, syncMessages]);

  // Lightweight local SQLCipher poll on Host PC while School LAN server is active
  useEffect(() => {
    if (!lanHostRunning || isLanClient) return;
    const timer = window.setInterval(() => {
      syncMessages(activeChannelId);
    }, 2500);
    return () => window.clearInterval(timer);
  }, [lanHostRunning, isLanClient, activeChannelId, syncMessages]);

  useEffect(() => {
    bottomRef.current?.scrollIntoView({ behavior: "smooth" });
  }, [messages.length]);

  // Connect to Cloudflare Durable Object WebSocket (Hibernation API) for real-time updates
  useEffect(() => {
    let cancelled = false;
    setWsConnected(false);
    wsRef.current?.close();
    wsRef.current = null;

    if (!edgeConfigured || isLanClient) return;

    (async () => {
      try {
        const info = await tauriApi.cfGetWsConnectInfo();
        if (cancelled || !info.configured || !info.ws_base_url || !info.sync_secret) return;
        const actor = encodeURIComponent(activeSession?.display_name || "Teacher");
        const role = encodeURIComponent(activeSession?.role || "teacher");
        const room = encodeURIComponent(`chat:${activeChannelId}`);
        const token = encodeURIComponent(info.sync_secret);
        const ws = new WebSocket(
          `${info.ws_base_url}/api/edge/ws?room=${room}&actor=${actor}&role=${role}&token=${token}`
        );
        wsRef.current = ws;
        ws.onopen = () => {
          if (!cancelled) setWsConnected(true);
        };
        ws.onclose = () => {
          if (!cancelled) setWsConnected(false);
        };
        ws.onerror = () => {
          if (!cancelled) setWsConnected(false);
        };
        ws.onmessage = (evt) => {
          try {
            const payload = JSON.parse(String(evt.data)) as {
              type?: string;
              count?: number;
              data?: EdgeMessage;
            };
            if (payload.type === "presence" && typeof payload.count === "number") {
              setOnlineCount(Math.max(1, payload.count));
            } else if (payload.type === "message" && payload.data) {
              const incoming = payload.data;
              setMessages((prev) =>
                prev.some((m) => m.id === incoming.id) ? prev : [...prev, incoming]
              );
            }
          } catch {
            // ignore non-JSON frames
          }
        };
      } catch {
        setWsConnected(false);
      }
    })();

    return () => {
      cancelled = true;
      wsRef.current?.close();
      wsRef.current = null;
    };
  }, [edgeConfigured, isLanClient, activeChannelId, activeSession?.display_name, activeSession?.role]);

  const handleSend = async (e: React.FormEvent) => {
    e.preventDefault();
    const body = draft.trim();
    if (!body || sending) return;
    setSending(true);
    setDraft("");
    try {
      const saved = await tauriApi.cfSendMessage(activeChannelId, body);
      setMessages((prev) => (prev.some((m) => m.id === saved.id) ? prev : [...prev, saved]));
      if (wsRef.current && wsRef.current.readyState === WebSocket.OPEN) {
        wsRef.current.send(
          JSON.stringify({
            type: "message",
            id: saved.id,
            sender_id: saved.sender_id,
            sender_name: saved.sender_name,
            sender_role: saved.sender_role,
            body: saved.body,
          })
        );
      }
    } catch {
      setDraft(body);
    } finally {
      setSending(false);
    }
  };

  const handleCreateChannel = async (e: React.FormEvent) => {
    e.preventDefault();
    const name = newChannelName.trim();
    if (!name) return;
    const ch = await tauriApi.cfCreateChannel(name, "department");
    setChannels((prev) => (prev.some((c) => c.id === ch.id) ? prev : [...prev, ch]));
    setActiveChannelId(ch.id);
    setNewChannelName("");
    setShowAddChannel(false);
  };

  const activeChannel = channels.find((c) => c.id === activeChannelId);

  return (
    <div className="grid grid-cols-1 gap-3 md:grid-cols-12">
      {/* Channels sidebar (horizontal pills on mobile, vertical column on desktop) */}
      <SurfaceCard className="p-2.5 md:col-span-3">
        <div className="mb-2 flex items-center justify-between px-1">
          <span className="text-[11px] font-semibold uppercase tracking-wider text-[var(--text-muted)]">
            Channels
          </span>
          <button
            type="button"
            onClick={() => setShowAddChannel((v) => !v)}
            className="inline-flex h-6 w-6 items-center justify-center rounded-[var(--radius-sm)] text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
            title="New channel"
          >
            <Plus className="h-3.5 w-3.5" />
          </button>
        </div>

        {showAddChannel && (
          <form onSubmit={handleCreateChannel} className="mb-2 flex gap-1.5">
            <input
              type="text"
              value={newChannelName}
              onChange={(e) => setNewChannelName(e.target.value)}
              placeholder="science-dept"
              className="h-8 min-w-0 flex-1 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 text-xs"
            />
            <button
              type="submit"
              className="h-8 rounded-[var(--radius-sm)] bg-[var(--accent-primary)] px-2.5 text-xs font-medium text-[var(--text-on-accent)]"
            >
              Add
            </button>
          </form>
        )}

        <div className="no-scrollbar flex gap-1 overflow-x-auto md:flex-col md:overflow-visible">
          {channels.map((ch) => {
            const active = ch.id === activeChannelId;
            return (
              <button
                key={ch.id}
                type="button"
                onClick={() => setActiveChannelId(ch.id)}
                className={`touch-target flex shrink-0 items-center gap-1.5 rounded-[var(--radius-sm)] px-2.5 py-2 text-left text-xs font-medium transition-colors md:w-full ${
                  active
                    ? "bg-[var(--accent-soft)] text-[var(--accent-primary)]"
                    : "text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]"
                }`}
              >
                <Hash className="h-3.5 w-3.5 shrink-0" />
                <span className="truncate">{ch.name}</span>
              </button>
            );
          })}
        </div>
      </SurfaceCard>

      {/* Active chat pane */}
      <SurfaceCard className="flex h-[60dvh] flex-col overflow-hidden md:col-span-9 md:h-[68dvh]">
        <div className="flex items-center justify-between gap-2 border-b border-[var(--border-subtle)] px-3 py-2.5">
          <div className="flex min-w-0 items-center gap-1.5">
            <Hash className="h-4 w-4 shrink-0 text-[var(--accent-primary)]" />
            <span className="truncate text-sm font-semibold">
              {activeChannel?.name || activeChannelId}
            </span>
          </div>
          <div className="flex shrink-0 items-center gap-2 text-[11px] text-[var(--text-secondary)]">
            <span className="inline-flex items-center gap-1">
              {wsConnected || isLanClient || lanHostRunning ? (
                <Wifi className="h-3.5 w-3.5 text-[var(--status-success)]" />
              ) : (
                <WifiOff className="h-3.5 w-3.5 text-[var(--text-muted)]" />
              )}
              <span className="hidden sm:inline">
                {wsConnected
                  ? "Live Edge"
                  : isLanClient || lanHostRunning
                  ? "School LAN Live"
                  : "Local Cache"}
              </span>
            </span>
            <span className="inline-flex items-center gap-1 rounded-full bg-[var(--bg-canvas)] px-2 py-0.5 tabular-nums">
              <Users className="h-3 w-3" />
              {onlineCount}
            </span>
            <button
              type="button"
              onClick={() => syncMessages(activeChannelId)}
              className="inline-flex h-7 w-7 items-center justify-center rounded-[var(--radius-sm)] hover:bg-[var(--bg-hover)]"
              title="Sync channel"
            >
              <RefreshCw className={`h-3.5 w-3.5 ${syncing ? "animate-spin" : ""}`} />
            </button>
          </div>
        </div>

        <div className="flex-1 space-y-2.5 overflow-y-auto p-3">
          {messages.length === 0 ? (
            <div className="flex h-full flex-col items-center justify-center text-center text-xs text-[var(--text-muted)]">
              <p className="font-medium text-[var(--text-secondary)]">
                No messages in #{activeChannel?.name || activeChannelId} yet.
              </p>
              <p className="mt-1 max-w-xs text-[11px]">
                Messages are cached locally in SQLCipher and sync across staff devices when Cloudflare Edge is connected.
              </p>
            </div>
          ) : (
            messages.map((m) => {
              const isMine =
                activeSession &&
                (m.sender_id === activeSession.profile_id ||
                  m.sender_name === activeSession.display_name);
              return (
                <div
                  key={m.id}
                  className={`flex flex-col ${isMine ? "items-end" : "items-start"}`}
                >
                  <div className="mb-0.5 flex items-center gap-1.5 text-[10px] text-[var(--text-muted)]">
                    <span className="font-semibold text-[var(--text-secondary)]">
                      {m.sender_name}
                    </span>
                    <span className="capitalize">{m.sender_role.replace(/_/g, " ")}</span>
                    <span>
                      {new Date(m.created_at).toLocaleTimeString([], {
                        hour: "2-digit",
                        minute: "2-digit",
                      })}
                    </span>
                  </div>
                  <div
                    className={`max-w-[85%] rounded-[var(--radius-md)] px-3 py-2 text-xs leading-relaxed sm:max-w-[72%] ${
                      isMine
                        ? "bg-[var(--accent-primary)] text-[var(--text-on-accent)]"
                        : "border border-[var(--border-subtle)] bg-[var(--bg-canvas)] text-[var(--text-primary)]"
                    }`}
                  >
                    <p className="whitespace-pre-wrap break-words">{m.body}</p>
                  </div>
                </div>
              );
            })
          )}
          <div ref={bottomRef} />
        </div>

        <form
          onSubmit={handleSend}
          className="flex items-center gap-2 border-t border-[var(--border-subtle)] bg-[var(--bg-sidebar)] p-2.5"
        >
          <input
            type="text"
            value={draft}
            onChange={(e) => setDraft(e.target.value)}
            placeholder={`Message #${activeChannel?.name || activeChannelId}…`}
            className="h-10 min-w-0 flex-1 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 text-xs text-[var(--text-primary)]"
          />
          <button
            type="submit"
            disabled={!draft.trim() || sending}
            className="touch-target inline-flex h-10 shrink-0 items-center gap-1.5 rounded-[var(--radius-sm)] bg-[var(--accent-primary)] px-3.5 text-xs font-medium text-[var(--text-on-accent)] hover:bg-[var(--accent-primary-hover)] disabled:opacity-50"
          >
            <Send className="h-3.5 w-3.5" />
            <span className="hidden sm:inline">Send</span>
          </button>
        </form>
      </SurfaceCard>
    </div>
  );
};
