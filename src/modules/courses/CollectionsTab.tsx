import React, { useEffect, useState } from "react";
import { BookOpen, FolderPlus, Layers, QrCode, Send, Tag, Trash2 } from "lucide-react";
import { SurfaceCard } from "@/components/common/SurfaceCard";
import { TaxonomyTagModal } from "@/components/common/TaxonomyTagModal";
import { DialCodeBadge } from "@/components/common/DialCodeBadge";
import { tauriApi } from "@/lib/tauriApi";
import type { ContentCollectionPayload, DialCodePayload, JsonDocument } from "@/lib/types";

const KINDS = [
  { value: "textbook", label: "Textbook (Non-trackable)" },
  { value: "playlist", label: "Playlist (Non-trackable)" },
  { value: "course", label: "Course (Trackable)" },
  { value: "cpd_training", label: "Teacher CPD Training (50h NEP)" },
  { value: "bridge_course", label: "Bridge Course (Trackable)" },
];

export const CollectionsTab: React.FC = () => {
  const [items, setItems] = useState<JsonDocument<ContentCollectionPayload>[]>([]);
  const [dialMap, setDialMap] = useState<Record<string, DialCodePayload>>({});
  const [title, setTitle] = useState("");
  const [kind, setKind] = useState("course");
  const [hours, setHours] = useState("4");
  const [isTrackable, setIsTrackable] = useState(true);
  const [subject, setSubject] = useState("Science");
  const [grade, setGrade] = useState("10");
  const [unitTitle, setUnitTitle] = useState("");
  const [saving, setSaving] = useState(false);
  const [taxTarget, setTaxTarget] = useState<{ id: string; title: string; subject?: string | null; grade?: string | null } | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const load = async () => {
    try {
      const [cols, dials] = await Promise.all([
        tauriApi.listContentCollections(),
        tauriApi.listDialCodes("collection"),
      ]);
      setItems(cols);
      const map: Record<string, DialCodePayload> = {};
      for (const d of dials) {
        if (d.payload.status === "active") map[d.payload.target_entity_id] = d.payload;
      }
      setDialMap(map);
    } catch {
      // ignore on locked state
    }
  };

  useEffect(() => {
    void load();
  }, []);

  const handleCreate = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!title.trim()) return;
    setSaving(true);
    setNotice(null);
    try {
      const nodes = unitTitle.trim()
        ? [
            {
              id: `unit_${Date.now()}`,
              title: unitTitle.trim(),
              node_kind: "unit",
              sort_order: 1,
              children: [],
            },
          ]
        : [];
      await tauriApi.upsertContentCollection({
        title: title.trim(),
        description: "",
        collection_kind: kind,
        is_trackable: isTrackable,
        review_status: "draft",
        owner_id: "",
        board_code: "CBSE",
        grade_level: grade,
        subject_code: subject,
        estimated_hours: Number(hours) || 1,
        nodes,
      });
      setTitle("");
      setUnitTitle("");
      await load();
      setNotice("Collection created.");
    } finally {
      setSaving(false);
    }
  };

  const mintDial = async (col: JsonDocument<ContentCollectionPayload>) => {
    try {
      await tauriApi.generateDialCode({
        target_entity_type: "collection",
        target_entity_id: col.id,
        label: col.payload.title,
        board_code: col.payload.board_code ?? "CBSE",
        grade: col.payload.grade_level ?? "10",
        subject_code: col.payload.subject_code ?? "GEN",
      });
      await load();
      setNotice(`Generated offline DIAL QR for "${col.payload.title}".`);
    } catch (e) {
      setNotice(e instanceof Error ? e.message : String(e));
    }
  };

  const submitForReview = async (col: JsonDocument<ContentCollectionPayload>) => {
    try {
      await tauriApi.submitAssetForReview({
        entityType: "collection",
        entityId: col.id,
        title: col.payload.title,
        department: col.payload.subject_code ?? "General",
      });
      setNotice(`Submitted "${col.payload.title}" to Content Review Queue.`);
    } catch (e) {
      setNotice(e instanceof Error ? e.message : String(e));
    }
  };

  const remove = async (id: string) => {
    await tauriApi.deleteContentCollection(id);
    await load();
  };

  return (
    <div className="space-y-4">
      {notice && (
        <div className="rounded-[var(--radius-md)] border border-[var(--accent-primary)]/30 bg-[var(--accent-subtle)] px-3 py-2 text-xs text-[var(--accent-primary)]">
          {notice}
        </div>
      )}

      <SurfaceCard className="p-4">
        <div className="mb-3 flex items-center gap-2 text-sm font-semibold text-[var(--text-primary)]">
          <FolderPlus className="h-4 w-4 text-[var(--accent-primary)]" />
          New Organised Collection (Textbook / Course / NEP CPD)
        </div>
        <form onSubmit={handleCreate} className="grid grid-cols-1 gap-2.5 text-xs sm:grid-cols-6">
          <input
            value={title}
            onChange={(e) => setTitle(e.target.value)}
            placeholder="Collection title (e.g. Class 10 Science Term 1)"
            className="rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-1.5 sm:col-span-2"
          />
          <select
            value={kind}
            onChange={(e) => {
              setKind(e.target.value);
              setIsTrackable(!["textbook", "playlist"].includes(e.target.value));
            }}
            className="rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1.5 sm:col-span-2"
          >
            {KINDS.map((k) => (
              <option key={k.value} value={k.value}>
                {k.label}
              </option>
            ))}
          </select>
          <input
            value={subject}
            onChange={(e) => setSubject(e.target.value)}
            placeholder="Subject"
            className="rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1.5"
          />
          <input
            value={grade}
            onChange={(e) => setGrade(e.target.value)}
            placeholder="Grade"
            className="rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1.5"
          />
          <input
            value={unitTitle}
            onChange={(e) => setUnitTitle(e.target.value)}
            placeholder="Initial Unit / Chapter (optional)"
            className="rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-1.5 sm:col-span-2"
          />
          <input
            type="number"
            min="0.5"
            step="0.5"
            value={hours}
            onChange={(e) => setHours(e.target.value)}
            placeholder="Hours"
            className="rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1.5"
          />
          <label className="flex items-center gap-2 text-[var(--text-secondary)] sm:col-span-2">
            <input
              type="checkbox"
              checked={isTrackable}
              onChange={(e) => setIsTrackable(e.target.checked)}
              className="accent-[var(--accent-primary)]"
            />
            Trackable (enables cohorts & CPD hours)
          </label>
          <button
            type="submit"
            disabled={saving || !title.trim()}
            className="rounded-[var(--radius-md)] bg-[var(--accent-primary)] px-3 py-1.5 font-semibold text-white disabled:opacity-50"
          >
            {saving ? "Creating…" : "Create"}
          </button>
        </form>
      </SurfaceCard>

      <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
        {items.length === 0 ? (
          <SurfaceCard className="p-6 text-center text-xs text-[var(--text-secondary)] md:col-span-2">
            No collections yet. Create a Trackable Course, NEP 2020 CPD module, or Non-Trackable Textbook above.
          </SurfaceCard>
        ) : (
          items.map((col) => {
            const p = col.payload;
            const dial = dialMap[col.id];
            return (
              <SurfaceCard key={col.id} className="flex flex-col gap-2.5 p-4">
                <div className="flex items-start justify-between gap-2">
                  <div>
                    <div className="flex items-center gap-1.5">
                      {p.is_trackable ? (
                        <Layers className="h-3.5 w-3.5 text-[var(--accent-primary)]" />
                      ) : (
                        <BookOpen className="h-3.5 w-3.5 text-[var(--text-tertiary)]" />
                      )}
                      <h3 className="text-sm font-semibold text-[var(--text-primary)]">{p.title}</h3>
                    </div>
                    <div className="mt-1 flex flex-wrap gap-1.5 text-[10px] text-[var(--text-secondary)]">
                      <span className="rounded-full bg-[var(--bg-hover)] px-2 py-0.5 font-medium uppercase">
                        {p.collection_kind.replace("_", " ")}
                      </span>
                      <span className="rounded-full border border-[var(--border-subtle)] px-2 py-0.5">
                        {p.is_trackable ? "Trackable" : "Reference"}
                      </span>
                      <span className="rounded-full border border-[var(--border-subtle)] px-2 py-0.5">
                        {p.estimated_hours}h · {p.review_status}
                      </span>
                    </div>
                  </div>
                  <button
                    type="button"
                    onClick={() => void remove(col.id)}
                    className="p-1 text-[var(--text-tertiary)] hover:text-red-600"
                    aria-label="Delete collection"
                  >
                    <Trash2 className="h-3.5 w-3.5" />
                  </button>
                </div>

                <div className="flex flex-wrap items-center gap-2 pt-1">
                  {dial ? (
                    <DialCodeBadge code={dial.code} label={p.title} scanCount={dial.scan_count} />
                  ) : (
                    <button
                      type="button"
                      onClick={() => void mintDial(col)}
                      className="inline-flex items-center gap-1 rounded-full border border-[var(--border-default)] px-2 py-0.5 text-[10px] font-medium text-[var(--text-secondary)] hover:border-[var(--accent-primary)] hover:text-[var(--accent-primary)]"
                    >
                      <QrCode className="h-3 w-3" /> DIAL QR
                    </button>
                  )}
                  <button
                    type="button"
                    onClick={() =>
                      setTaxTarget({
                        id: col.id,
                        title: p.title,
                        subject: p.subject_code,
                        grade: p.grade_level,
                      })
                    }
                    className="inline-flex items-center gap-1 rounded-full border border-[var(--border-default)] px-2 py-0.5 text-[10px] font-medium text-[var(--text-secondary)] hover:border-[var(--accent-primary)] hover:text-[var(--accent-primary)]"
                  >
                    <Tag className="h-3 w-3" /> Dual Taxonomy
                  </button>
                  {p.review_status === "draft" && (
                    <button
                      type="button"
                      onClick={() => void submitForReview(col)}
                      className="inline-flex items-center gap-1 rounded-full border border-[var(--border-default)] px-2 py-0.5 text-[10px] font-medium text-[var(--accent-primary)] hover:bg-[var(--accent-subtle)]"
                    >
                      <Send className="h-3 w-3" /> Submit Review
                    </button>
                  )}
                </div>
              </SurfaceCard>
            );
          })
        )}
      </div>

      {taxTarget && (
        <TaxonomyTagModal
          open={true}
          onClose={() => setTaxTarget(null)}
          entityType="collection"
          entityId={taxTarget.id}
          entityLabel={taxTarget.title}
          defaultOrg={{
            board: "CBSE",
            grade: taxTarget.grade ?? "10",
            subject: taxTarget.subject ?? "Science",
          }}
        />
      )}
    </div>
  );
};
