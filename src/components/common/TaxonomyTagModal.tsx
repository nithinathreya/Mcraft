import React, { useEffect, useState } from "react";
import { Plus, Trash2 } from "lucide-react";
import { ResponsiveModal } from "./ResponsiveModal";
import { tauriApi } from "@/lib/tauriApi";
import type { FrameworkRef, TaxonomyMappingPayload } from "@/lib/types";

const BOARDS = ["NCERT", "CBSE", "ICSE", "KA_KSEAB", "TN_SCERT", "MH_MSBSHSE", "KL_SCERT", "UP_MSP", "NIOS", "IB"];
const MEDIUMS = ["English", "Hindi", "Kannada", "Tamil", "Telugu", "Marathi", "Malayalam", "Bengali", "Urdu"];
const CATEGORIES = [
  "eTextbook",
  "Learning Resource",
  "Explanation Resource",
  "Question Set",
  "Practice Worksheet",
  "Lesson Plan",
  "Course",
  "Teacher CPD",
];

interface TaxonomyTagModalProps {
  open: boolean;
  onClose: () => void;
  entityType: string;
  entityId: string;
  entityLabel: string;
  defaultOrg?: Partial<FrameworkRef>;
  onSaved?: (saved: TaxonomyMappingPayload) => void;
}

export const TaxonomyTagModal: React.FC<TaxonomyTagModalProps> = ({
  open,
  onClose,
  entityType,
  entityId,
  entityLabel,
  defaultOrg,
  onSaved,
}) => {
  const [org, setOrg] = useState<FrameworkRef>({
    board: defaultOrg?.board || "NCERT",
    medium: defaultOrg?.medium || "English",
    grade: defaultOrg?.grade || "10",
    subject: defaultOrg?.subject || "Science",
  });
  const [targets, setTargets] = useState<FrameworkRef[]>([]);
  const [primaryCategory, setPrimaryCategory] = useState("eTextbook");
  const [audienceType, setAudienceType] = useState("student");
  const [programTagsRaw, setProgramTagsRaw] = useState("");
  const [loRaw, setLoRaw] = useState("");
  const [saving, setSaving] = useState(false);
  const [err, setErr] = useState<string | null>(null);

  useEffect(() => {
    if (!open) return;
    setErr(null);
    tauriApi
      .getTaxonomyMapping(entityType, entityId)
      .then((doc) => {
        if (doc?.payload) {
          setOrg(doc.payload.organisational_framework);
          setTargets(doc.payload.target_frameworks || []);
          setPrimaryCategory(doc.payload.primary_category || "Learning Resource");
          setAudienceType(doc.payload.audience_type || "student");
          setProgramTagsRaw((doc.payload.program_tags || []).join(", "));
          setLoRaw((doc.payload.learning_outcomes || []).join(", "));
        } else {
          setOrg({
            board: defaultOrg?.board || "NCERT",
            medium: defaultOrg?.medium || "English",
            grade: defaultOrg?.grade || "10",
            subject: defaultOrg?.subject || "Science",
          });
          setTargets([{ board: "CBSE", medium: "English", grade: defaultOrg?.grade || "10", subject: defaultOrg?.subject || "Science" }]);
        }
      })
      .catch(() => {});
  }, [open, entityType, entityId, defaultOrg]);

  const addTarget = () => {
    setTargets((prev) => [
      ...prev,
      { board: "KA_KSEAB", medium: org.medium, grade: org.grade, subject: org.subject },
    ]);
  };

  const handleSave = async () => {
    setSaving(true);
    setErr(null);
    try {
      const payload: TaxonomyMappingPayload = {
        entity_type: entityType,
        entity_id: entityId,
        primary_category: primaryCategory,
        additional_categories: [],
        audience_type: audienceType,
        program_tags: programTagsRaw
          .split(",")
          .map((s) => s.trim())
          .filter(Boolean),
        learning_outcomes: loRaw
          .split(",")
          .map((s) => s.trim())
          .filter(Boolean),
        organisational_framework: org,
        target_frameworks: targets,
      };
      await tauriApi.upsertTaxonomyMapping(payload);
      onSaved?.(payload);
      onClose();
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    } finally {
      setSaving(false);
    }
  };

  return (
    <ResponsiveModal
      open={open}
      onClose={onClose}
      title="Dual Framework Taxonomy"
      subtitle={`Map source & target boards for ${entityLabel}`}
      maxWidthClass="sm:max-w-xl"
      footer={
        <>
          <button
            type="button"
            onClick={onClose}
            className="rounded-[var(--radius-md)] border border-[var(--border-default)] px-3 py-1.5 text-xs font-medium text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
          >
            Cancel
          </button>
          <button
            type="button"
            disabled={saving}
            onClick={handleSave}
            className="rounded-[var(--radius-md)] bg-[var(--accent-primary)] px-3.5 py-1.5 text-xs font-semibold text-white hover:opacity-95 disabled:opacity-60"
          >
            {saving ? "Saving…" : "Save Taxonomy"}
          </button>
        </>
      }
    >
      <div className="space-y-4 text-xs">
        {err && (
          <div className="rounded-[var(--radius-md)] border border-red-300 bg-red-50 px-3 py-2 text-red-700">
            {err}
          </div>
        )}

        <div className="rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-3">
          <div className="mb-2 text-[11px] font-semibold uppercase tracking-wide text-[var(--accent-primary)]">
            Organisational Framework (Source)
          </div>
          <div className="grid grid-cols-2 gap-2 sm:grid-cols-4">
            <select
              value={org.board}
              onChange={(e) => setOrg({ ...org, board: e.target.value })}
              className="rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 py-1.5"
            >
              {BOARDS.map((b) => (
                <option key={b} value={b}>
                  {b}
                </option>
              ))}
            </select>
            <select
              value={org.medium}
              onChange={(e) => setOrg({ ...org, medium: e.target.value })}
              className="rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 py-1.5"
            >
              {MEDIUMS.map((m) => (
                <option key={m} value={m}>
                  {m}
                </option>
              ))}
            </select>
            <input
              value={org.grade}
              onChange={(e) => setOrg({ ...org, grade: e.target.value })}
              placeholder="Grade (e.g. 10)"
              className="rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 py-1.5"
            />
            <input
              value={org.subject}
              onChange={(e) => setOrg({ ...org, subject: e.target.value })}
              placeholder="Subject"
              className="rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 py-1.5"
            />
          </div>
        </div>

        <div className="space-y-2">
          <div className="flex items-center justify-between">
            <span className="text-[11px] font-semibold uppercase tracking-wide text-[var(--text-secondary)]">
              Target Frameworks (Cross-Board Mapping)
            </span>
            <button
              type="button"
              onClick={addTarget}
              className="inline-flex items-center gap-1 rounded border border-[var(--border-default)] px-2 py-1 text-[11px] font-medium text-[var(--accent-primary)] hover:bg-[var(--bg-hover)]"
            >
              <Plus className="h-3 w-3" /> Add Board
            </button>
          </div>
          {targets.map((tf, idx) => (
            <div key={idx} className="grid grid-cols-[1fr_1fr_70px_1fr_auto] items-center gap-1.5">
              <select
                value={tf.board}
                onChange={(e) =>
                  setTargets((p) => p.map((x, i) => (i === idx ? { ...x, board: e.target.value } : x)))
                }
                className="rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 py-1"
              >
                {BOARDS.map((b) => (
                  <option key={b} value={b}>
                    {b}
                  </option>
                ))}
              </select>
              <select
                value={tf.medium}
                onChange={(e) =>
                  setTargets((p) => p.map((x, i) => (i === idx ? { ...x, medium: e.target.value } : x)))
                }
                className="rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 py-1"
              >
                {MEDIUMS.map((m) => (
                  <option key={m} value={m}>
                    {m}
                  </option>
                ))}
              </select>
              <input
                value={tf.grade}
                onChange={(e) =>
                  setTargets((p) => p.map((x, i) => (i === idx ? { ...x, grade: e.target.value } : x)))
                }
                placeholder="Gr"
                className="rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 py-1"
              />
              <input
                value={tf.subject}
                onChange={(e) =>
                  setTargets((p) => p.map((x, i) => (i === idx ? { ...x, subject: e.target.value } : x)))
                }
                placeholder="Subject"
                className="rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 py-1"
              />
              <button
                type="button"
                onClick={() => setTargets((p) => p.filter((_, i) => i !== idx))}
                className="p-1 text-[var(--text-tertiary)] hover:text-red-600"
                aria-label="Remove target board"
              >
                <Trash2 className="h-3.5 w-3.5" />
              </button>
            </div>
          ))}
        </div>

        <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
          <label className="space-y-1">
            <span className="font-medium text-[var(--text-secondary)]">Primary Category</span>
            <select
              value={primaryCategory}
              onChange={(e) => setPrimaryCategory(e.target.value)}
              className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 py-1.5"
            >
              {CATEGORIES.map((c) => (
                <option key={c} value={c}>
                  {c}
                </option>
              ))}
            </select>
          </label>
          <label className="space-y-1">
            <span className="font-medium text-[var(--text-secondary)]">Audience Persona</span>
            <select
              value={audienceType}
              onChange={(e) => setAudienceType(e.target.value)}
              className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 py-1.5"
            >
              <option value="student">Student</option>
              <option value="teacher">Teacher</option>
              <option value="parent">Parent / Beneficiary</option>
              <option value="administrator">Administrator</option>
            </select>
          </label>
        </div>

        <label className="block space-y-1">
          <span className="font-medium text-[var(--text-secondary)]">Program Tags (comma-separated)</span>
          <input
            value={programTagsRaw}
            onChange={(e) => setProgramTagsRaw(e.target.value)}
            placeholder="FLN, Board Exam 2027, NEP 2020"
            className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 py-1.5"
          />
        </label>
        <label className="block space-y-1">
          <span className="font-medium text-[var(--text-secondary)]">NCERT Learning Outcomes (comma-separated)</span>
          <input
            value={loRaw}
            onChange={(e) => setLoRaw(e.target.value)}
            placeholder="SC1001, SC1004"
            className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 py-1.5"
          />
        </label>
      </div>
    </ResponsiveModal>
  );
};
