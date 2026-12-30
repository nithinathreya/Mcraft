import React, { useEffect, useState } from "react";
import { AlertTriangle, ClipboardCheck, FolderKanban, Plus } from "lucide-react";
import { SurfaceCard } from "@/components/common/SurfaceCard";
import { FormConfigRenderer } from "@/components/common/FormConfigRenderer";
import { ResponsiveModal } from "@/components/common/ResponsiveModal";
import { tauriApi } from "@/lib/tauriApi";
import type {
  FormConfigPayload,
  JsonDocument,
  MlObservationSurveyPayload,
  MlProgramPayload,
  MlProjectPayload,
} from "@/lib/types";

type SubTab = "programs" | "projects" | "observations" | "surveys";

export const ManageLearnTab: React.FC = () => {
  const [sub, setSub] = useState<SubTab>("programs");
  const [programs, setPrograms] = useState<JsonDocument<MlProgramPayload>[]>([]);
  const [projects, setProjects] = useState<JsonDocument<MlProjectPayload>[]>([]);
  const [entries, setEntries] = useState<JsonDocument<MlObservationSurveyPayload>[]>([]);
  const [forms, setForms] = useState<JsonDocument<FormConfigPayload>[]>([]);
  const [notice, setNotice] = useState<string | null>(null);

  const [progTitle, setProgTitle] = useState("");
  const [progCode, setProgCode] = useState("SQAAF-2026");
  const [progCat, setProgCat] = useState("SQAAF");

  const [entryModal, setEntryModal] = useState<"observation" | "survey" | null>(null);
  const [entryTitle, setEntryTitle] = useState("");
  const [formValues, setFormValues] = useState<Record<string, unknown>>({});

  const load = async () => {
    try {
      const [p, j, o, f] = await Promise.all([
        tauriApi.listMlPrograms(),
        tauriApi.listMlProjects(),
        tauriApi.listMlObservationsSurveys(),
        tauriApi.listFormConfigs(),
      ]);
      setPrograms(p);
      setProjects(j);
      setEntries(o);
      setForms(f);
    } catch {
      // ignore if restricted
    }
  };

  useEffect(() => {
    void load();
  }, []);

  const addProgram = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!progTitle.trim()) return;
    await tauriApi.upsertMlProgram({
      program_code: progCode.trim() || `PRG-${Date.now()}`,
      title: progTitle.trim(),
      description: "",
      category: progCat,
      status: "active",
      start_date: "2026-04-01",
      end_date: "2027-03-31",
      target_roles: ["teacher", "hod"],
      tags: [progCat],
    });
    setProgTitle("");
    setNotice("School improvement program created.");
    await load();
  };

  const activeForm = forms.find(
    (f) => f.payload.form_key === (entryModal === "survey" ? "parent_pulse_survey_v1" : "classroom_observation_v1")
  )?.payload;

  const submitEntry = async () => {
    if (!entryModal || !entryTitle.trim()) return;
    const flagged: string[] = [];
    if (formValues["followup_needed"] === "yes") flagged.push("Coaching follow-up requested");
    if (typeof formValues["lesson_objective_clarity"] === "number" && formValues["lesson_objective_clarity"] <= 2) {
      flagged.push("Learning objective clarity scored <= 2/4");
    }
    await tauriApi.upsertMlObservationSurvey({
      entry_kind: entryModal,
      program_id: programs[0]?.id ?? null,
      title: entryTitle.trim(),
      form_key: activeForm?.form_key ?? null,
      has_rubric: entryModal === "observation",
      responses: formValues,
      flagged_items: flagged,
      status: "submitted",
    });
    setEntryModal(null);
    setEntryTitle("");
    setFormValues({});
    setNotice(`${entryModal === "survey" ? "Survey" : "Observation"} recorded.`);
    await load();
  };

  const spawnProject = async (obsId: string) => {
    await tauriApi.createImprovementProjectFromObservation(obsId, "hod_default");
    setNotice("Observation-led Improvement Project created.");
    await load();
    setSub("projects");
  };

  const escalateCapa = async (obsId: string) => {
    const due = new Date(Date.now() + 14 * 86_400_000).toISOString().slice(0, 10);
    await tauriApi.escalateObservationToCapa(obsId, "principal", due, "minor");
    setNotice("Observation escalated to ISO 21001 EOMS CAPA Register.");
    await load();
  };

  const observations = entries.filter((e) => e.payload.entry_kind === "observation");
  const surveys = entries.filter((e) => e.payload.entry_kind === "survey");

  return (
    <div className="space-y-4">
      {notice && (
        <div className="rounded-[var(--radius-md)] border border-[var(--accent-primary)]/30 bg-[var(--accent-subtle)] px-3 py-2 text-xs text-[var(--accent-primary)]">
          {notice}
        </div>
      )}

      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex flex-wrap gap-1.5">
          {(["programs", "projects", "observations", "surveys"] as SubTab[]).map((t) => (
            <button
              key={t}
              type="button"
              onClick={() => setSub(t)}
              className={`rounded-full border px-3 py-1 text-xs font-medium capitalize transition ${
                sub === t
                  ? "border-[var(--accent-primary)] bg-[var(--accent-primary)] text-white"
                  : "border-[var(--border-default)] bg-[var(--bg-surface)] text-[var(--text-secondary)]"
              }`}
            >
              {t}
            </button>
          ))}
        </div>
        <div className="flex gap-2">
          <button
            type="button"
            onClick={() => {
              setFormValues({});
              setEntryModal("observation");
            }}
            className="inline-flex items-center gap-1 rounded-[var(--radius-md)] bg-[var(--accent-primary)] px-3 py-1.5 text-xs font-semibold text-white"
          >
            <ClipboardCheck className="h-3.5 w-3.5" /> New Observation
          </button>
          <button
            type="button"
            onClick={() => {
              setFormValues({});
              setEntryModal("survey");
            }}
            className="inline-flex items-center gap-1 rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-3 py-1.5 text-xs font-medium text-[var(--text-primary)]"
          >
            <Plus className="h-3.5 w-3.5" /> New Survey
          </button>
        </div>
      </div>

      {sub === "programs" && (
        <div className="space-y-3">
          <SurfaceCard className="p-4">
            <form onSubmit={addProgram} className="grid grid-cols-1 gap-2 text-xs sm:grid-cols-4">
              <input
                value={progCode}
                onChange={(e) => setProgCode(e.target.value)}
                placeholder="Code"
                className="rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-1.5"
              />
              <input
                value={progTitle}
                onChange={(e) => setProgTitle(e.target.value)}
                placeholder="Program title (e.g. Foundational Literacy Mission)"
                className="rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-1.5 sm:col-span-2"
              />
              <div className="flex gap-2">
                <select
                  value={progCat}
                  onChange={(e) => setProgCat(e.target.value)}
                  className="flex-1 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1.5"
                >
                  <option value="SQAAF">SQAAF</option>
                  <option value="FLN">FLN</option>
                  <option value="CPD">CPD</option>
                  <option value="Safety">Safety</option>
                  <option value="Inclusion">Inclusion</option>
                </select>
                <button
                  type="submit"
                  className="rounded bg-[var(--accent-primary)] px-3 py-1.5 font-semibold text-white"
                >
                  Add
                </button>
              </div>
            </form>
          </SurfaceCard>
          <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
            {programs.map((p) => (
              <SurfaceCard key={p.id} className="p-4">
                <div className="flex items-center justify-between gap-2">
                  <span className="font-mono text-[10px] font-semibold text-[var(--accent-primary)]">
                    {p.payload.program_code}
                  </span>
                  <span className="rounded-full bg-[var(--bg-hover)] px-2 py-0.5 text-[10px]">
                    {p.payload.category}
                  </span>
                </div>
                <div className="mt-1 text-sm font-semibold text-[var(--text-primary)]">{p.payload.title}</div>
                <div className="mt-1 text-[11px] text-[var(--text-secondary)]">
                  {p.payload.start_date} → {p.payload.end_date} · {p.payload.status}
                </div>
              </SurfaceCard>
            ))}
          </div>
        </div>
      )}

      {sub === "projects" && (
        <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
          {projects.length === 0 ? (
            <SurfaceCard className="p-6 text-center text-xs text-[var(--text-secondary)] md:col-span-2">
              No improvement projects yet. Create one directly from a flagged classroom observation.
            </SurfaceCard>
          ) : (
            projects.map((j) => (
              <SurfaceCard key={j.id} className="p-4">
                <div className="flex items-center gap-1.5 text-sm font-semibold text-[var(--text-primary)]">
                  <FolderKanban className="h-4 w-4 text-[var(--accent-primary)]" />
                  {j.payload.title}
                </div>
                <p className="mt-1 text-xs text-[var(--text-secondary)]">{j.payload.objective}</p>
                <div className="mt-2 text-[11px] text-[var(--text-tertiary)]">
                  {j.payload.tasks.length} checklist task(s) · status: {j.payload.status}
                </div>
              </SurfaceCard>
            ))
          )}
        </div>
      )}

      {sub === "observations" && (
        <div className="space-y-2.5">
          {observations.length === 0 ? (
            <SurfaceCard className="p-6 text-center text-xs text-[var(--text-secondary)]">
              No classroom observations yet. Click &ldquo;New Observation&rdquo; to launch the declarative rubric form.
            </SurfaceCard>
          ) : (
            observations.map((o) => (
              <SurfaceCard key={o.id} className="flex flex-wrap items-center justify-between gap-3 p-4">
                <div>
                  <div className="text-sm font-semibold text-[var(--text-primary)]">{o.payload.title}</div>
                  {o.payload.flagged_items.length > 0 && (
                    <div className="mt-1 flex flex-wrap gap-1">
                      {o.payload.flagged_items.map((item) => (
                        <span
                          key={item}
                          className="inline-flex items-center gap-1 rounded-full bg-amber-100 px-2 py-0.5 text-[10px] font-medium text-amber-800"
                        >
                          <AlertTriangle className="h-2.5 w-2.5" /> {item}
                        </span>
                      ))}
                    </div>
                  )}
                </div>
                <div className="flex flex-wrap gap-1.5 text-[11px]">
                  {!o.payload.linked_project_id && (
                    <button
                      type="button"
                      onClick={() => void spawnProject(o.id)}
                      className="rounded border border-[var(--border-default)] px-2.5 py-1 font-medium hover:bg-[var(--bg-hover)]"
                    >
                      Create Improvement Project
                    </button>
                  )}
                  {!o.payload.escalated_capa_id ? (
                    <button
                      type="button"
                      onClick={() => void escalateCapa(o.id)}
                      className="rounded border border-amber-400 bg-amber-50 px-2.5 py-1 font-medium text-amber-900 hover:bg-amber-100"
                    >
                      Escalate to CAPA
                    </button>
                  ) : (
                    <span className="rounded-full bg-[var(--accent-subtle)] px-2 py-1 text-[10px] font-semibold text-[var(--accent-primary)]">
                      Linked CAPA
                    </span>
                  )}
                </div>
              </SurfaceCard>
            ))
          )}
        </div>
      )}

      {sub === "surveys" && (
        <div className="space-y-2.5">
          {surveys.length === 0 ? (
            <SurfaceCard className="p-6 text-center text-xs text-[var(--text-secondary)]">
              No survey responses recorded yet.
            </SurfaceCard>
          ) : (
            surveys.map((s) => (
              <SurfaceCard key={s.id} className="p-4">
                <div className="text-sm font-semibold text-[var(--text-primary)]">{s.payload.title}</div>
                <div className="mt-1 text-[11px] text-[var(--text-secondary)]">
                  Form: {s.payload.form_key || "custom"} · {s.payload.status}
                </div>
              </SurfaceCard>
            ))
          )}
        </div>
      )}

      <ResponsiveModal
        open={Boolean(entryModal)}
        onClose={() => setEntryModal(null)}
        title={activeForm?.title ?? (entryModal === "survey" ? "New Survey" : "New Classroom Observation")}
        subtitle={activeForm?.description}
        maxWidthClass="sm:max-w-lg"
        footer={
          <>
            <button
              type="button"
              onClick={() => setEntryModal(null)}
              className="rounded-[var(--radius-md)] border border-[var(--border-default)] px-3 py-1.5 text-xs"
            >
              Cancel
            </button>
            <button
              type="button"
              disabled={!entryTitle.trim()}
              onClick={() => void submitEntry()}
              className="rounded-[var(--radius-md)] bg-[var(--accent-primary)] px-3.5 py-1.5 text-xs font-semibold text-white disabled:opacity-50"
            >
              Submit
            </button>
          </>
        }
      >
        <div className="space-y-3 text-xs">
          <label className="block space-y-1">
            <span className="font-medium text-[var(--text-primary)]">Title *</span>
            <input
              value={entryTitle}
              onChange={(e) => setEntryTitle(e.target.value)}
              placeholder={entryModal === "survey" ? "e.g. Term 1 Parent Feedback" : "e.g. Class 9B Science Walkthrough"}
              className="w-full rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-1.5"
            />
          </label>
          {activeForm && (
            <FormConfigRenderer
              fields={activeForm.fields}
              values={formValues}
              onChange={setFormValues}
            />
          )}
        </div>
      </ResponsiveModal>
    </div>
  );
};
