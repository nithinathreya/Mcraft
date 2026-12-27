/**
 * Lightweight, zero-dependency MIT CRDT Live Co-Editing Provider for MCraft.
 *
 * Connects to Cloudflare Durable Objects (`SchoolRoomDO`, WebSocket Hibernation API)
 * at `/api/edge/ws?room=collab:<docId>` and exchanges deterministic Lamport-clocked
 * state updates so multiple teachers co-editing a shared lesson note or study plan
 * converge identically without merge conflicts or persisting secrets to browser storage.
 */

export interface CollabPeer {
  actor: string;
  role: string;
}

export interface CrdtTextState {
  docId: string;
  content: string;
  clock: number;
  clientId: string;
}

/**
 * Pure deterministic CRDT merge (Lamport timestamp + clientId lexicographic tie-break).
 * Commutative, associative, and idempotent across all connected clients.
 */
export function mergeCrdtState(local: CrdtTextState, remote: CrdtTextState): CrdtTextState {
  if (remote.clock > local.clock) {
    return { ...remote };
  }
  if (remote.clock === local.clock && remote.clientId > local.clientId) {
    return { ...remote };
  }
  return local;
}

export class EdgeCollabProvider {
  private ws: WebSocket | null = null;
  private state: CrdtTextState;
  private closed = false;
  private onRemoteContent?: (content: string, state: CrdtTextState) => void;
  private onPresence?: (peers: CollabPeer[]) => void;

  constructor(opts: {
    docId: string;
    initialContent?: string;
    clientId?: string;
    onRemoteContent?: (content: string, state: CrdtTextState) => void;
    onPresence?: (peers: CollabPeer[]) => void;
  }) {
    this.state = {
      docId: opts.docId,
      content: opts.initialContent ?? "",
      clock: 0,
      clientId: opts.clientId ?? `cli_${Math.random().toString(36).slice(2, 10)}`,
    };
    this.onRemoteContent = opts.onRemoteContent;
    this.onPresence = opts.onPresence;
  }

  connect(params: {
    wsBaseUrl: string;
    syncSecret: string;
    actor: string;
    role: string;
  }): void {
    this.disconnect();
    this.closed = false;
    const room = encodeURIComponent(`collab:${this.state.docId}`);
    const actor = encodeURIComponent(params.actor);
    const role = encodeURIComponent(params.role);
    const token = encodeURIComponent(params.syncSecret);
    const url = `${params.wsBaseUrl.replace(/\/+$/, "")}/api/edge/ws?room=${room}&actor=${actor}&role=${role}&token=${token}`;
    const ws = new WebSocket(url);
    this.ws = ws;

    ws.onmessage = (evt) => {
      try {
        const msg = JSON.parse(String(evt.data)) as {
          type?: string;
          members?: CollabPeer[];
          state?: CrdtTextState;
        };
        if (msg.type === "presence" && Array.isArray(msg.members)) {
          this.onPresence?.(msg.members);
        } else if (msg.type === "yjs_update" && msg.state && msg.state.docId === this.state.docId) {
          const merged = mergeCrdtState(this.state, msg.state);
          if (merged !== this.state) {
            this.state = merged;
            this.onRemoteContent?.(merged.content, merged);
          }
        }
      } catch {
        // Ignore non-JSON frames
      }
    };

    ws.onclose = () => {
      if (!this.closed) {
        this.ws = null;
      }
    };
  }

  pushLocalEdit(content: string): CrdtTextState {
    this.state = {
      ...this.state,
      content,
      clock: this.state.clock + 1,
    };
    if (this.ws && this.ws.readyState === WebSocket.OPEN) {
      this.ws.send(
        JSON.stringify({
          type: "yjs_update",
          state: this.state,
        })
      );
    }
    return this.state;
  }

  getState(): CrdtTextState {
    return { ...this.state };
  }

  disconnect(): void {
    this.closed = true;
    this.ws?.close();
    this.ws = null;
  }
}
