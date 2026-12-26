import React from "react";
import {
  ArrowDown,
  ArrowLeft,
  ArrowRight,
  ArrowUp,
  FilePlus2,
  GitFork,
  Plus,
  Trash2,
} from "lucide-react";
import type { NotePlannerPayload } from "@/lib/types";
import { ACCENT_DOT_COLORS, type EditorThemePalette } from "./noteThemes";

export type PlannerMode = "board" | "grid" | "snowflake" | "timeline";

interface NotePlannerViewsProps {
  mode: PlannerMode;
  theme: EditorThemePalette;
  planner: NotePlannerPayload;
  onChange: (next: NotePlannerPayload) => void;
  onDraftNote: (title: string, synopsis: string) => void;
  onOpenMindMap: () => void;
}

export const NotePlannerViews: React.FC<NotePlannerViewsProps> = ({
  mode,
  theme,
  planner,
  onChange,
  onDraftNote,
  onOpenMindMap,
}) => {
  const uid = (p: string) => `${p}_${Date.now()}_${Math.random().toString(36).slice(2, 6)}`;

  return (
    <div
      style={{ backgroundColor: theme.canvasBg, color: theme.text }}
      className="flex h-full min-h-0 flex-col overflow-hidden p-4 gap-3"
    >
      <div className="flex items-center justify-between">
        <h2 className="text-sm font-semibold capitalize">
          {mode} Curriculum Planner
        </h2>
        <button
          type="button"
          onClick={onOpenMindMap}
          style={{ borderColor: theme.border, backgroundColor: theme.paneBg }}
          className="inline-flex items-center gap-1.5 rounded border px-2.5 py-1 text-xs font-medium hover:opacity-85"
        >
          <GitFork className="h-3.5 w-3.5" /> Open in Mind Map
        </button>
      </div>

      {/* KANBAN BOARD */}
      {mode === "board" && (
        <div className="flex flex-1 min-h-0 gap-3 overflow-x-auto pb-2">
          {planner.board_columns.map((col, colIdx) => {
            const cards = planner.board_cards.filter((c) => c.column_id === col.id);
            return (
              <div
                key={col.id}
                style={{ backgroundColor: theme.sidebarBg, borderColor: theme.border }}
                className="flex w-72 shrink-0 flex-col rounded-lg border p-2.5 gap-2"
              >
                <div className="flex items-center justify-between">
                  <input
                    value={col.title}
                    onChange={(e) => {
                      const cols = planner.board_columns.map((c) =>
                        c.id === col.id ? { ...c, title: e.target.value } : c
                      );
                      onChange({ ...planner, board_columns: cols });
                    }}
                    className="min-w-0 flex-1 bg-transparent text-xs font-semibold outline-none"
                  />
                  <button
                    type="button"
                    onClick={() =>
                      onChange({
                        ...planner,
                        board_cards: [
                          ...planner.board_cards,
                          {
                            id: uid("crd"),
                            column_id: col.id,
                            title: "New Lesson Beat",
                            synopsis: "",
                            color: "amber",
                            sort_order: cards.length,
                          },
                        ],
                      })
                    }
                    className="rounded p-1 hover:bg-black/5"
                    title="Add card"
                  >
                    <Plus className="h-3.5 w-3.5" />
                  </button>
                </div>

                <div className="flex-1 space-y-2 overflow-y-auto">
                  {cards.map((card) => (
                    <div
                      key={card.id}
                      style={{
                        backgroundColor: theme.paneBg,
                        borderColor: theme.border,
                        borderLeftColor: ACCENT_DOT_COLORS[card.color] || theme.accent,
                      }}
                      className="rounded border border-l-4 p-2 space-y-1.5 text-xs"
                    >
                      <input
                        value={card.title}
                        onChange={(e) =>
                          onChange({
                            ...planner,
                            board_cards: planner.board_cards.map((x) =>
                              x.id === card.id ? { ...x, title: e.target.value } : x
                            ),
                          })
                        }
                        className="w-full bg-transparent font-semibold outline-none"
                      />
                      <textarea
                        rows={2}
                        value={card.synopsis}
                        placeholder="Key concepts, outcomes…"
                        onChange={(e) =>
                          onChange({
                            ...planner,
                            board_cards: planner.board_cards.map((x) =>
                              x.id === card.id ? { ...x, synopsis: e.target.value } : x
                            ),
                          })
                        }
                        className="w-full resize-none bg-transparent text-[11px] opacity-75 outline-none"
                      />
                      <div className="flex items-center justify-between pt-1 border-t border-black/5 text-[10px]">
                        <div className="flex gap-1">
                          {colIdx > 0 && (
                            <button
                              type="button"
                              onClick={() =>
                                onChange({
                                  ...planner,
                                  board_cards: planner.board_cards.map((x) =>
                                    x.id === card.id
                                      ? { ...x, column_id: planner.board_columns[colIdx - 1].id }
                                      : x
                                  ),
                                })
                              }
                            >
                              <ArrowLeft className="h-3 w-3" />
                            </button>
                          )}
                          {colIdx < planner.board_columns.length - 1 && (
                            <button
                              type="button"
                              onClick={() =>
                                onChange({
                                  ...planner,
                                  board_cards: planner.board_cards.map((x) =>
                                    x.id === card.id
                                      ? { ...x, column_id: planner.board_columns[colIdx + 1].id }
                                      : x
                                  ),
                                })
                              }
                            >
                              <ArrowRight className="h-3 w-3" />
                            </button>
                          )}
                        </div>
                        <div className="flex items-center gap-2">
                          <button
                            type="button"
                            onClick={() => onDraftNote(card.title, card.synopsis)}
                            className="inline-flex items-center gap-0.5 font-medium hover:underline"
                            style={{ color: theme.accent }}
                          >
                            <FilePlus2 className="h-3 w-3" /> Draft
                          </button>
                          <button
                            type="button"
                            onClick={() =>
                              onChange({
                                ...planner,
                                board_cards: planner.board_cards.filter((x) => x.id !== card.id),
                              })
                            }
                            className="text-rose-500"
                          >
                            <Trash2 className="h-3 w-3" />
                          </button>
                        </div>
                      </div>
                    </div>
                  ))}
                </div>
              </div>
            );
          })}
        </div>
      )}

      {/* 2D GRID MATRIX */}
      {mode === "grid" && (
        <div className="flex-1 overflow-auto space-y-2">
          <div className="flex gap-2 text-xs">
            <button
              type="button"
              onClick={() =>
                onChange({
                  ...planner,
                  grid_planner: {
                    ...planner.grid_planner,
                    rows: [...planner.grid_planner.rows, `Unit ${planner.grid_planner.rows.length + 1}`],
                  },
                })
              }
              style={{ backgroundColor: theme.accent }}
              className="rounded px-2.5 py-1 text-white"
            >
              + Row
            </button>
            <button
              type="button"
              onClick={() =>
                onChange({
                  ...planner,
                  grid_planner: {
                    ...planner.grid_planner,
                    cols: [...planner.grid_planner.cols, `Column ${planner.grid_planner.cols.length + 1}`],
                  },
                })
              }
              style={{ borderColor: theme.border, backgroundColor: theme.paneBg }}
              className="rounded border px-2.5 py-1"
            >
              + Column
            </button>
          </div>
          <table className="w-full border-collapse text-xs">
            <thead>
              <tr>
                <th
                  style={{ borderColor: theme.border, backgroundColor: theme.sidebarBg }}
                  className="border p-2 text-left"
                >
                  Chapter / Week
                </th>
                {planner.grid_planner.cols.map((col, ci) => (
                  <th
                    key={ci}
                    style={{ borderColor: theme.border, backgroundColor: theme.sidebarBg }}
                    className="border p-2 text-left"
                  >
                    <input
                      value={col}
                      onChange={(e) => {
                        const cols = [...planner.grid_planner.cols];
                        cols[ci] = e.target.value;
                        onChange({ ...planner, grid_planner: { ...planner.grid_planner, cols } });
                      }}
                      className="w-full bg-transparent font-semibold outline-none"
                    />
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {planner.grid_planner.rows.map((row, ri) => (
                <tr key={ri}>
                  <td
                    style={{ borderColor: theme.border, backgroundColor: theme.sidebarBg }}
                    className="border p-2 font-medium"
                  >
                    <input
                      value={row}
                      onChange={(e) => {
                        const rows = [...planner.grid_planner.rows];
                        rows[ri] = e.target.value;
                        onChange({ ...planner, grid_planner: { ...planner.grid_planner, rows } });
                      }}
                      className="w-full bg-transparent outline-none"
                    />
                  </td>
                  {planner.grid_planner.cols.map((_, ci) => {
                    const key = `${ri}_${ci}`;
                    return (
                      <td
                        key={key}
                        style={{ borderColor: theme.border, backgroundColor: theme.paneBg }}
                        className="border p-1"
                      >
                        <textarea
                          rows={2}
                          value={planner.grid_planner.cells[key] || ""}
                          onChange={(e) =>
                            onChange({
                              ...planner,
                              grid_planner: {
                                ...planner.grid_planner,
                                cells: { ...planner.grid_planner.cells, [key]: e.target.value },
                              },
                            })
                          }
                          className="w-full resize-none bg-transparent p-1 text-[11px] outline-none"
                        />
                      </td>
                    );
                  })}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}

      {/* SNOWFLAKE EXPANDER */}
      {mode === "snowflake" && (
        <div className="flex-1 overflow-y-auto space-y-2">
          {planner.snowflake_nodes.map((node) => (
            <div
              key={node.id}
              style={{
                backgroundColor: theme.paneBg,
                borderColor: theme.border,
                marginLeft: node.parent_id ? "24px" : "0px",
              }}
              className="rounded border p-3 text-xs space-y-1.5"
            >
              <div className="flex items-center justify-between">
                <span
                  style={{ backgroundColor: theme.accentSoft, color: theme.accent }}
                  className="rounded px-1.5 py-0.5 font-mono text-[9px] font-bold"
                >
                  {node.level}
                </span>
                <div className="flex gap-2 text-[10px]">
                  <button
                    type="button"
                    onClick={() => {
                      const nextLevel =
                        node.level === "PREMISE" ? "UNIT" : node.level === "UNIT" ? "LESSON" : "BEAT";
                      const kids = ["Introduction", "Core Concept", "Practice & Assessment"].map(
                        (lbl) => ({
                          id: uid("sn"),
                          parent_id: node.id,
                          level: nextLevel,
                          title: `${node.title} — ${lbl}`,
                          summary: "",
                        })
                      );
                      onChange({
                        ...planner,
                        snowflake_nodes: [...planner.snowflake_nodes, ...kids],
                      });
                    }}
                    className="font-medium hover:underline"
                    style={{ color: theme.accent }}
                  >
                    + Expand 3
                  </button>
                  <button
                    type="button"
                    onClick={() => onDraftNote(node.title, node.summary)}
                    className="hover:underline"
                  >
                    Send to Note
                  </button>
                </div>
              </div>
              <input
                value={node.title}
                onChange={(e) =>
                  onChange({
                    ...planner,
                    snowflake_nodes: planner.snowflake_nodes.map((x) =>
                      x.id === node.id ? { ...x, title: e.target.value } : x
                    ),
                  })
                }
                className="w-full bg-transparent font-semibold outline-none"
              />
              <textarea
                rows={2}
                value={node.summary}
                placeholder="Outline summary…"
                onChange={(e) =>
                  onChange({
                    ...planner,
                    snowflake_nodes: planner.snowflake_nodes.map((x) =>
                      x.id === node.id ? { ...x, summary: e.target.value } : x
                    ),
                  })
                }
                className="w-full resize-none bg-transparent text-[11px] opacity-75 outline-none"
              />
            </div>
          ))}
        </div>
      )}

      {/* TIMELINE */}
      {mode === "timeline" && (
        <div className="flex-1 overflow-y-auto space-y-3">
          <button
            type="button"
            onClick={() =>
              onChange({
                ...planner,
                timeline_events: [
                  ...planner.timeline_events,
                  {
                    id: uid("ev"),
                    time_label: `Week ${planner.timeline_events.length + 1}`,
                    title: "New Milestone / Event",
                    description: "",
                    participants: "",
                    color: "sage",
                    sort_order: planner.timeline_events.length,
                  },
                ],
              })
            }
            style={{ backgroundColor: theme.accent }}
            className="inline-flex items-center gap-1 rounded px-3 py-1.5 text-xs font-medium text-white"
          >
            <Plus className="h-3.5 w-3.5" /> Add Event
          </button>
          <div className="space-y-2 border-l-2 pl-4" style={{ borderColor: theme.accent }}>
            {planner.timeline_events.map((ev, idx) => (
              <div
                key={ev.id}
                style={{ backgroundColor: theme.paneBg, borderColor: theme.border }}
                className="rounded border p-3 text-xs space-y-1.5"
              >
                <div className="flex items-center justify-between gap-2">
                  <input
                    value={ev.time_label}
                    onChange={(e) =>
                      onChange({
                        ...planner,
                        timeline_events: planner.timeline_events.map((x) =>
                          x.id === ev.id ? { ...x, time_label: e.target.value } : x
                        ),
                      })
                    }
                    style={{ color: theme.accent }}
                    className="w-32 bg-transparent font-mono font-bold outline-none"
                  />
                  <div className="flex gap-1">
                    {idx > 0 && (
                      <button
                        type="button"
                        onClick={() => {
                          const arr = [...planner.timeline_events];
                          [arr[idx - 1], arr[idx]] = [arr[idx], arr[idx - 1]];
                          onChange({ ...planner, timeline_events: arr });
                        }}
                      >
                        <ArrowUp className="h-3 w-3" />
                      </button>
                    )}
                    {idx < planner.timeline_events.length - 1 && (
                      <button
                        type="button"
                        onClick={() => {
                          const arr = [...planner.timeline_events];
                          [arr[idx + 1], arr[idx]] = [arr[idx], arr[idx + 1]];
                          onChange({ ...planner, timeline_events: arr });
                        }}
                      >
                        <ArrowDown className="h-3 w-3" />
                      </button>
                    )}
                    <button
                      type="button"
                      onClick={() =>
                        onChange({
                          ...planner,
                          timeline_events: planner.timeline_events.filter((x) => x.id !== ev.id),
                        })
                      }
                      className="text-rose-500"
                    >
                      <Trash2 className="h-3 w-3" />
                    </button>
                  </div>
                </div>
                <input
                  value={ev.title}
                  onChange={(e) =>
                    onChange({
                      ...planner,
                      timeline_events: planner.timeline_events.map((x) =>
                        x.id === ev.id ? { ...x, title: e.target.value } : x
                      ),
                    })
                  }
                  className="w-full bg-transparent font-semibold outline-none"
                />
                <textarea
                  rows={2}
                  value={ev.description}
                  placeholder="Event summary…"
                  onChange={(e) =>
                    onChange({
                      ...planner,
                      timeline_events: planner.timeline_events.map((x) =>
                        x.id === ev.id ? { ...x, description: e.target.value } : x
                      ),
                    })
                  }
                  className="w-full resize-none bg-transparent text-[11px] opacity-75 outline-none"
                />
              </div>
            ))}
          </div>
        </div>
      )}
    </div>
  );
};
