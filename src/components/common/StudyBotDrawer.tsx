import React, { useEffect, useState } from "react";
import { Bot, RotateCcw, Send } from "lucide-react";
import { ResponsiveModal } from "./ResponsiveModal";
import { tauriApi } from "@/lib/tauriApi";
import type { ChatbotStepResult } from "@/lib/types";

interface StudyBotDrawerProps {
  open: boolean;
  onClose: () => void;
  onOpenDialResult?: (entityType: string, entityId: string) => void;
}

interface ChatTurn {
  role: "bot" | "user";
  text: string;
}

export const StudyBotDrawer: React.FC<StudyBotDrawerProps> = ({
  open,
  onClose,
  onOpenDialResult,
}) => {
  const flowKey = "mcraft_study_faq_v1";
  const [step, setStep] = useState<ChatbotStepResult | null>(null);
  const [history, setHistory] = useState<ChatTurn[]>([]);
  const [input, setInput] = useState("");
  const [loading, setLoading] = useState(false);

  const start = async () => {
    setLoading(true);
    try {
      const res = await tauriApi.stepChatbotFlow(flowKey, null, null);
      setStep(res);
      setHistory([{ role: "bot", text: res.text }]);
    } catch {
      setHistory([
        {
          role: "bot",
          text: "Offline Study Bot is ready once the vault is unlocked.",
        },
      ]);
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    if (open && history.length === 0) {
      void start();
    }
  }, [open]);

  const sendValue = async (text: string) => {
    const trimmed = text.trim();
    if (!trimmed || !step) return;
    setHistory((h) => [...h, { role: "user", text: trimmed }]);
    setInput("");
    setLoading(true);
    try {
      const res = await tauriApi.stepChatbotFlow(flowKey, step.node_id, trimmed);
      setStep(res);
      const botReplies: ChatTurn[] = [];
      if (res.feedback) botReplies.push({ role: "bot", text: res.feedback });
      if (res.dial_code_lookup) {
        const dial = await tauriApi.resolveDialCode(res.dial_code_lookup);
        if (dial?.payload) {
          botReplies.push({
            role: "bot",
            text: `Found DIAL ${dial.payload.code}: ${dial.payload.label} (${dial.payload.target_entity_type}).`,
          });
          onOpenDialResult?.(dial.payload.target_entity_type, dial.payload.target_entity_id);
        } else {
          botReplies.push({
            role: "bot",
            text: `No offline resource found for DIAL code "${res.dial_code_lookup}".`,
          });
        }
      }
      botReplies.push({ role: "bot", text: res.text });
      setHistory((h) => [...h, ...botReplies]);
    } finally {
      setLoading(false);
    }
  };

  return (
    <ResponsiveModal
      open={open}
      onClose={onClose}
      title={
        <span className="inline-flex items-center gap-2">
          <Bot className="h-4 w-4 text-[var(--accent-primary)]" />
          Offline Study & FAQ Bot
        </span>
      }
      subtitle="Deterministic decision-tree helper · 100% offline"
      maxWidthClass="sm:max-w-md"
      footer={
        <button
          type="button"
          onClick={() => void start()}
          className="inline-flex items-center gap-1 rounded-[var(--radius-md)] border border-[var(--border-default)] px-3 py-1.5 text-xs font-medium text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
        >
          <RotateCcw className="h-3.5 w-3.5" /> Restart
        </button>
      }
    >
      <div className="flex max-h-[55vh] flex-col gap-3">
        <div className="flex-1 space-y-2 overflow-y-auto pr-1">
          {history.map((turn, idx) => (
            <div
              key={idx}
              className={`rounded-[var(--radius-md)] px-3 py-2 text-xs leading-relaxed ${
                turn.role === "user"
                  ? "ms-8 bg-[var(--accent-primary)] text-white"
                  : "me-8 border border-[var(--border-subtle)] bg-[var(--bg-canvas)] text-[var(--text-primary)]"
              }`}
            >
              {turn.text}
            </div>
          ))}
        </div>

        {step && step.choices.length > 0 && (
          <div className="flex flex-wrap gap-1.5">
            {step.choices.map((c) => (
              <button
                key={c.label}
                type="button"
                disabled={loading}
                onClick={() => void sendValue(c.value || c.label)}
                className="rounded-full border border-[var(--accent-primary)]/40 bg-[var(--accent-subtle)] px-2.5 py-1 text-[11px] font-medium text-[var(--accent-primary)] hover:bg-[var(--accent-primary)] hover:text-white"
              >
                {c.label}
              </button>
            ))}
          </div>
        )}

        <form
          onSubmit={(e) => {
            e.preventDefault();
            void sendValue(input);
          }}
          className="flex items-center gap-2 pt-1"
        >
          <input
            value={input}
            onChange={(e) => setInput(e.target.value)}
            placeholder={
              step?.kind === "dial_lookup"
                ? "Enter DIAL code (e.g. MC-CB10-SCI-4F9A)"
                : "Type answer or option…"
            }
            className="flex-1 rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-3 py-1.5 text-xs"
          />
          <button
            type="submit"
            disabled={loading || !input.trim()}
            className="inline-flex h-8 w-8 items-center justify-center rounded-[var(--radius-md)] bg-[var(--accent-primary)] text-white disabled:opacity-50"
            aria-label="Send message"
          >
            <Send className="h-3.5 w-3.5" />
          </button>
        </form>
      </div>
    </ResponsiveModal>
  );
};
