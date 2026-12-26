import React, { useCallback, useEffect, useState } from "react";
import { MessageSquare, Check, EyeOff, Send } from "lucide-react";
import { SurfaceCard } from "@/components/common/SurfaceCard";
import { tauriApi } from "@/lib/tauriApi";
import type { ForumPostPayload, JsonDocument } from "@/lib/types";

interface ClassForumTabProps {
  forumId: string;
}

export const ClassForumTab: React.FC<ClassForumTabProps> = ({ forumId }) => {
  const [posts, setPosts] = useState<JsonDocument<ForumPostPayload>[]>([]);
  const [title, setTitle] = useState("");
  const [body, setBody] = useState("");

  const load = useCallback(async () => {
    const list = await tauriApi.listForumPosts(forumId);
    setPosts(list);
  }, [forumId]);

  useEffect(() => {
    load();
  }, [load]);

  const handlePost = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!title.trim() || !body.trim()) return;
    await tauriApi.createForumPost({
      forum_id: forumId,
      author_id: "teacher",
      author_name: "Teacher",
      title: title.trim(),
      body: body.trim(),
      moderation_status: "approved",
      posted_at: new Date().toISOString(),
    });
    setTitle("");
    setBody("");
    await load();
  };

  const handleModerate = async (postId: string, status: "approved" | "hidden") => {
    await tauriApi.moderateForumPost(postId, status);
    await load();
  };

  return (
    <div className="space-y-4">
      <SurfaceCard className="p-4">
        <form onSubmit={handlePost} className="space-y-2 text-xs">
          <div className="flex items-center gap-2 font-semibold">
            <MessageSquare className="h-4 w-4 text-[var(--accent-primary)]" />
            <span>Class Q&amp;A Forum &amp; Announcements</span>
          </div>
          <input
            value={title}
            onChange={(e) => setTitle(e.target.value)}
            placeholder="Announcement or question title…"
            className="w-full rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 py-1.5"
          />
          <textarea
            value={body}
            onChange={(e) => setBody(e.target.value)}
            rows={2}
            placeholder="Write a message (supports Indic scripts)…"
            className="w-full rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 py-1.5"
          />
          <button
            type="submit"
            className="inline-flex items-center gap-1.5 rounded-[var(--radius-sm)] bg-[var(--accent-primary)] px-3.5 py-1.5 font-medium text-[var(--text-on-accent)]"
          >
            <Send className="h-3.5 w-3.5" /> Post Announcement
          </button>
        </form>
      </SurfaceCard>

      <SurfaceCard className="divide-y divide-[var(--border-subtle)] text-xs">
        {posts.length === 0 ? (
          <div className="p-6 text-center text-[var(--text-muted)]">No forum posts yet.</div>
        ) : (
          posts.map((p) => (
            <div key={p.id} className="flex items-start justify-between gap-4 px-4 py-3">
              <div className="space-y-1">
                <div className="flex items-center gap-2">
                  <span className="font-semibold">{p.payload.title}</span>
                  <span className="rounded-[var(--radius-sm)] bg-[var(--bg-hover)] px-1.5 py-0.5 text-[10px] capitalize text-[var(--text-muted)]">
                    {p.payload.moderation_status}
                  </span>
                </div>
                <p className="text-[var(--text-secondary)]">{p.payload.body}</p>
                <div className="text-[11px] text-[var(--text-muted)]">{p.payload.author_name}</div>
              </div>
              <div className="flex shrink-0 items-center gap-1">
                {p.payload.moderation_status !== "approved" && (
                  <button
                    type="button"
                    onClick={() => handleModerate(p.id, "approved")}
                    className="rounded p-1.5 text-[var(--status-success)] hover:bg-[var(--status-success-bg)]"
                    title="Approve post"
                  >
                    <Check className="h-3.5 w-3.5" />
                  </button>
                )}
                {p.payload.moderation_status !== "hidden" && (
                  <button
                    type="button"
                    onClick={() => handleModerate(p.id, "hidden")}
                    className="rounded p-1.5 text-[var(--text-muted)] hover:bg-[var(--bg-hover)]"
                    title="Hide post"
                  >
                    <EyeOff className="h-3.5 w-3.5" />
                  </button>
                )}
              </div>
            </div>
          ))
        )}
      </SurfaceCard>
    </div>
  );
};
