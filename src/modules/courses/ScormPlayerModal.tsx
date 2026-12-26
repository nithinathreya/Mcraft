import React, { useEffect } from "react";
import { X } from "lucide-react";
import { tauriApi } from "@/lib/tauriApi";

interface ScormPlayerModalProps {
  open: boolean;
  onClose: () => void;
  title: string;
  srcUrl: string;
  studentId?: string;
  packageId?: string;
  courseId?: string;
}

/**
 * Lightweight SCORM 1.2 runtime wrapper exposing `window.API` for offline e-learning packages.
 */
export const ScormPlayerModal: React.FC<ScormPlayerModalProps> = ({
  open,
  onClose,
  title,
  srcUrl,
  studentId,
  packageId,
  courseId,
}) => {
  useEffect(() => {
    if (!open) return;
    const cmi: Record<string, string> = {};
    (window as unknown as { API?: Record<string, unknown> }).API = {
      LMSInitialize: () => "true",
      LMSFinish: () => {
        tauriApi.scormCommitCmi(cmi, studentId, packageId, courseId).catch(() => {});
        return "true";
      },
      LMSGetValue: (k: string) => cmi[k] ?? "",
      LMSSetValue: (k: string, v: string) => {
        cmi[k] = String(v);
        return "true";
      },
      LMSCommit: () => {
        tauriApi.scormCommitCmi(cmi, studentId, packageId, courseId).catch(() => {});
        return "true";
      },
      LMSGetLastError: () => "0",
      LMSGetErrorString: () => "",
      LMSGetDiagnostic: () => "",
    };
  }, [open, studentId, packageId, courseId]);

  if (!open) return null;

  return (
    <div className="fixed inset-0 z-50 flex flex-col bg-[var(--bg-canvas)]">
      <div className="flex h-11 items-center justify-between border-b border-[var(--border-subtle)] bg-[var(--bg-surface)] px-4">
        <span className="text-sm font-semibold">{title}</span>
        <button
          type="button"
          onClick={onClose}
          className="rounded p-1 hover:bg-[var(--bg-hover)]"
          aria-label="Close SCORM player"
        >
          <X className="h-4 w-4" />
        </button>
      </div>
      <iframe title={title} src={srcUrl} className="flex-1 border-0 bg-white" sandbox="allow-scripts allow-same-origin" />
    </div>
  );
};
