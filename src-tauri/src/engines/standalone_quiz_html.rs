use crate::domain::test_exam::{QuestionPayload, QuizRuntimeConfig};
use crate::engines::diagram_svg::render_question_diagram_svg;
use serde::Serialize;

#[derive(Serialize)]
struct HtmlQuizQuestion {
    id: String,
    qtype: String,
    marks: f64,
    stem: String,
    code: Option<String>,
    lang: Option<String>,
    options: Vec<String>,
    correct: Vec<usize>,
    explanation: Option<String>,
    question_svg: Option<String>,
    solution_svg: Option<String>,
    diagram_alt: Option<String>,
}

#[derive(Serialize)]
struct HtmlQuizBundle {
    title: String,
    subject: String,
    exam_date: String,
    config: QuizRuntimeConfig,
    questions: Vec<HtmlQuizQuestion>,
}

fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

/// Safely serializes JSON for embedding inside a `<script>` tag by neutralizing `</script>`
/// and HTML comment openers.
fn escape_json_for_script(json: &str) -> String {
    json.replace("</", "<\\/")
        .replace("<!--", "<\\!--")
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029")
}

/// Compiles any MCraft exam into a single self-contained, zero-dependency offline HTML quiz file.
pub fn compile_standalone_quiz_html(
    title: &str,
    subject_code: &str,
    exam_date: &str,
    questions: &[(String, QuestionPayload)],
    config: &QuizRuntimeConfig,
) -> String {
    let bundle = HtmlQuizBundle {
        title: title.to_string(),
        subject: subject_code.to_string(),
        exam_date: exam_date.to_string(),
        config: config.clone(),
        questions: questions
            .iter()
            .map(|(id, q)| {
                let correct = q.effective_correct_indices();
                let qtype = if correct.len() >= 2 {
                    "mcq_multi".to_string()
                } else {
                    q.question_type.clone()
                };
                let question_svg = q
                    .diagram
                    .as_ref()
                    .map(|d| render_question_diagram_svg(d, "question", &q.language_code));
                let solution_svg = q
                    .solution_diagram
                    .as_ref()
                    .map(|d| render_question_diagram_svg(d, "solution", &q.language_code))
                    .or_else(|| {
                        q.diagram
                            .as_ref()
                            .map(|d| render_question_diagram_svg(d, "solution", &q.language_code))
                    });
                let diagram_alt = q.diagram.as_ref().map(|d| d.alt_text().to_string());
                HtmlQuizQuestion {
                    id: id.clone(),
                    qtype,
                    marks: q.marks,
                    stem: q.stem.clone(),
                    code: q.code_block.clone(),
                    lang: q.code_language.clone(),
                    options: q.options.clone(),
                    correct,
                    explanation: q.explanation.clone(),
                    question_svg,
                    solution_svg,
                    diagram_alt,
                }
            })
            .collect(),
    };

    let raw_json = serde_json::to_string(&bundle).unwrap_or_else(|_| "{}".to_string());
    let safe_json = escape_json_for_script(&raw_json);
    let safe_title = escape_html(title);
    let safe_subject = escape_html(subject_code);
    let safe_date = escape_html(exam_date);

    format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="UTF-8" />
<meta name="viewport" content="width=device-width, initial-scale=1.0" />
<title>{safe_title} — MCraft Offline Quiz</title>
<style>
  :root {{
    --bg: #f8fafc; --card: #ffffff; --text: #0f172a; --muted: #64748b;
    --border: #e2e8f0; --accent: #4f46e5; --accent-soft: #eef2ff;
    --ok: #059669; --ok-bg: #ecfdf5; --warn: #d97706; --warn-bg: #fffbeb;
    --bad: #dc2626; --bad-bg: #fef2f2; --code-bg: #0f172a; --code-fg: #e2e8f0;
  }}
  [data-theme="dark"] {{
    --bg: #0b1120; --card: #111827; --text: #f1f5f9; --muted: #94a3b8;
    --border: #1e293b; --accent: #818cf8; --accent-soft: #1e1b4b;
    --ok: #34d399; --ok-bg: #064e3b; --warn: #fbbf24; --warn-bg: #451a03;
    --bad: #f87171; --bad-bg: #450a0a; --code-bg: #020617; --code-fg: #e2e8f0;
  }}
  * {{ box-sizing: border-box; }}
  body {{
    margin: 0; padding: 16px; background: var(--bg); color: var(--text);
    font-family: "Noto Sans", "Noto Sans Devanagari", "Noto Sans Kannada", "Noto Sans Tamil", "Noto Sans Telugu", system-ui, -apple-system, sans-serif;
    line-height: 1.5;
  }}
  .wrap {{ max-width: 820px; margin: 0 auto; }}
  header {{
    display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between;
    gap: 12px; padding: 16px 20px; background: var(--card); border: 1px solid var(--border);
    border-radius: 14px; margin-bottom: 16px;
  }}
  h1 {{ margin: 0; font-size: 1.2rem; }}
  .meta {{ font-size: 0.8rem; color: var(--muted); }}
  .toolbar {{ display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }}
  .pill {{
    padding: 5px 10px; border-radius: 999px; font-size: 0.8rem; font-weight: 600;
    border: 1px solid var(--border); background: var(--bg); color: var(--text);
  }}
  .pill.timer.low {{ color: var(--bad); border-color: var(--bad); background: var(--bad-bg); }}
  button {{
    cursor: pointer; border: 1px solid var(--border); background: var(--card); color: var(--text);
    border-radius: 8px; padding: 8px 14px; font-size: 0.85rem; font-weight: 600;
  }}
  button.primary {{ background: var(--accent); border-color: var(--accent); color: #fff; }}
  button:disabled {{ opacity: 0.45; cursor: not-allowed; }}
  .card {{
    background: var(--card); border: 1px solid var(--border); border-radius: 14px;
    padding: 20px; margin-bottom: 16px;
  }}
  .qhead {{ display: flex; justify-content: space-between; gap: 12px; font-size: 0.8rem; color: var(--muted); margin-bottom: 8px; }}
  .stem {{ font-size: 1.05rem; font-weight: 600; white-space: pre-wrap; margin: 0 0 12px; }}
  pre.code {{
    background: var(--code-bg); color: var(--code-fg); padding: 12px 14px; border-radius: 10px;
    overflow-x: auto; font-size: 0.85rem; margin: 0 0 14px;
  }}
  .opts {{ display: grid; gap: 8px; }}
  .opt {{
    display: flex; align-items: flex-start; gap: 10px; padding: 10px 12px; border-radius: 10px;
    border: 1px solid var(--border); background: var(--bg); cursor: pointer; text-align: left; width: 100%;
  }}
  .opt.selected {{ border-color: var(--accent); background: var(--accent-soft); }}
  .opt.correct {{ border-color: var(--ok); background: var(--ok-bg); color: var(--ok); }}
  .opt.wrong {{ border-color: var(--bad); background: var(--bad-bg); color: var(--bad); }}
  .feedback {{
    margin-top: 12px; padding: 10px 12px; border-radius: 10px; font-size: 0.85rem;
    border: 1px solid var(--border); background: var(--bg);
  }}
  .feedback.ok {{ background: var(--ok-bg); color: var(--ok); border-color: var(--ok); }}
  .feedback.partial {{ background: var(--warn-bg); color: var(--warn); border-color: var(--warn); }}
  .feedback.bad {{ background: var(--bad-bg); color: var(--bad); border-color: var(--bad); }}
  .nav-grid {{ display: flex; flex-wrap: wrap; gap: 6px; margin-bottom: 14px; }}
  .nav-dot {{
    min-width: 32px; height: 32px; padding: 0 8px; border-radius: 8px; font-size: 0.78rem;
  }}
  .nav-dot.active {{ border-color: var(--accent); background: var(--accent); color: #fff; }}
  .nav-dot.answered {{ background: var(--accent-soft); border-color: var(--accent); }}
  .score-big {{ font-size: 2.2rem; font-weight: 800; }}
  .row {{ display: flex; justify-content: space-between; align-items: center; gap: 10px; flex-wrap: wrap; }}
  .hidden {{ display: none; }}
</style>
</head>
<body>
<div class="wrap">
  <header>
    <div>
      <h1>{safe_title}</h1>
      <div class="meta">{safe_subject} &bull; {safe_date} &bull; MCraft Offline Quiz</div>
    </div>
    <div class="toolbar">
      <span id="timerPill" class="pill timer hidden">00:00</span>
      <button id="themeBtn" type="button">Theme</button>
      <button id="restartBtn" type="button">Restart</button>
    </div>
  </header>

  <div id="introCard" class="card">
    <p id="introSummary" class="meta"></p>
    <div class="toolbar" style="margin-top:12px;">
      <button id="startBtn" class="primary" type="button">Start Quiz</button>
    </div>
  </div>

  <div id="quizArea" class="hidden">
    <div id="navGrid" class="nav-grid"></div>
    <div class="card">
      <div class="qhead">
        <span id="qCounter"></span>
        <span id="qBadge"></span>
      </div>
      <p id="qStem" class="stem"></p>
      <div id="qDiagram" class="hidden" style="margin:0 0 12px;padding:10px;background:#fff;border:1px solid var(--border);border-radius:10px;text-align:center;"></div>
      <pre id="qCode" class="code hidden"><code></code></pre>
      <div id="qOpts" class="opts"></div>
      <div id="qFeedback" class="feedback hidden"></div>
    </div>
    <div class="row">
      <button id="prevBtn" type="button">Previous</button>
      <span class="meta" id="answeredMeta"></span>
      <div class="toolbar">
        <button id="nextBtn" type="button">Next</button>
        <button id="submitBtn" class="primary" type="button">Submit Quiz</button>
      </div>
    </div>
  </div>

  <div id="resultCard" class="card hidden">
    <div class="row">
      <div>
        <div class="meta">Final Score</div>
        <div id="scoreBig" class="score-big"></div>
        <div id="scoreMeta" class="meta"></div>
      </div>
      <div class="toolbar">
        <button id="downloadResultBtn" type="button">Export Result JSON</button>
        <button id="retakeBtn" class="primary" type="button">Retake</button>
      </div>
    </div>
    <div id="reviewList" style="margin-top:16px; display:grid; gap:10px;"></div>
  </div>
</div>

<script id="quizData" type="application/json">{safe_json}</script>
<script>
(function() {{
  const RAW = JSON.parse(document.getElementById("quizData").textContent);
  let session = [];
  let answers = {{}};
  let current = 0;
  let timerId = null;
  let remaining = 0;
  let submitted = false;
  let lastResult = null;

  const $ = (id) => document.getElementById(id);

  function shuffle(arr) {{
    const a = arr.slice();
    for (let i = a.length - 1; i > 0; i--) {{
      const j = Math.floor(Math.random() * (i + 1));
      [a[i], a[j]] = [a[j], a[i]];
    }}
    return a;
  }}

  function buildSession() {{
    let qs = RAW.questions.map((q) => ({{ ...q }}));
    if (RAW.config.shuffle_questions) qs = shuffle(qs);
    if (RAW.config.questions_to_pick && RAW.config.questions_to_pick > 0 && RAW.config.questions_to_pick < qs.length) {{
      qs = qs.slice(0, RAW.config.questions_to_pick);
    }}
    session = qs.map((q) => {{
      const order = RAW.config.shuffle_options ? shuffle(q.options.map((_, i) => i)) : q.options.map((_, i) => i);
      const options = order.map((oi) => q.options[oi]);
      const correct = [];
      order.forEach((origIdx, newIdx) => {{
        if (q.correct.includes(origIdx)) correct.push(newIdx);
      }});
      return {{ ...q, options, correct }};
    }});
    answers = {{}};
    current = 0;
    submitted = false;
    lastResult = null;
  }}

  function gradeQuestion(q, picked) {{
    const pSet = new Set(picked || []);
    const cSet = new Set(q.correct || []);
    if (pSet.size === 0) return {{ status: "unanswered", earned: 0 }};
    if (cSet.size === 0) return {{ status: "unanswered", earned: 0 }};
    const isMulti = q.qtype === "mcq_multi" || cSet.size >= 2;
    const neg = Math.max(0, RAW.config.negative_mark_ratio || 0);
    if (isMulti) {{
      for (const idx of pSet) {{
        if (!cSet.has(idx)) {{
          return {{ status: "wrong", earned: RAW.config.zero_on_wrong_multi && neg > 0 ? -(q.marks * neg) : 0 }};
        }}
      }}
      if (pSet.size === cSet.size) return {{ status: "correct", earned: q.marks }};
      if (RAW.config.allow_partial_credit) {{
        return {{ status: "partial", earned: Math.round((q.marks * (pSet.size / cSet.size)) * 100) / 100 }};
      }}
      return {{ status: "wrong", earned: 0 }};
    }}
    const match = pSet.size === cSet.size && [...pSet].every((x) => cSet.has(x));
    return match ? {{ status: "correct", earned: q.marks }} : {{ status: "wrong", earned: neg > 0 ? -(q.marks * neg) : 0 }};
  }}

  function formatTime(sec) {{
    const m = Math.floor(sec / 60);
    const s = sec % 60;
    return String(m).padStart(2, "0") + ":" + String(s).padStart(2, "0");
  }}

  function renderNav() {{
    const grid = $("navGrid");
    grid.innerHTML = "";
    session.forEach((q, idx) => {{
      const b = document.createElement("button");
      b.type = "button";
      b.className = "nav-dot" + (idx === current ? " active" : "") + ((answers[q.id] && answers[q.id].length) ? " answered" : "");
      b.textContent = String(idx + 1);
      b.onclick = () => {{ current = idx; renderQuestion(); }};
      grid.appendChild(b);
    }});
    const answeredCount = session.filter((q) => (answers[q.id] || []).length > 0).length;
    $("answeredMeta").textContent = answeredCount + " / " + session.length + " answered";
  }}

  function renderQuestion() {{
    const q = session[current];
    if (!q) return;
    const isMulti = q.qtype === "mcq_multi" || q.correct.length >= 2;
    $("qCounter").textContent = "Question " + (current + 1) + " of " + session.length;
    $("qBadge").textContent = (isMulti ? "Multi-Choice" : "Single-Choice") + " • " + q.marks + " mark(s)";
    $("qStem").textContent = q.stem;
    const diagEl = $("qDiagram");
    if (q.question_svg) {{
      diagEl.classList.remove("hidden");
      diagEl.innerHTML = q.question_svg;
      const svg = diagEl.querySelector("svg");
      if (svg) {{ svg.style.maxWidth = "100%"; svg.style.height = "auto"; svg.style.maxHeight = "300px"; }}
    }} else {{
      diagEl.classList.add("hidden");
      diagEl.innerHTML = "";
    }}
    const codeEl = $("qCode");
    if (q.code) {{
      codeEl.classList.remove("hidden");
      codeEl.querySelector("code").textContent = q.code;
    }} else {{
      codeEl.classList.add("hidden");
    }}
    const picked = answers[q.id] || [];
    const showFeedback = RAW.config.instant_feedback && picked.length > 0;
    const opts = $("qOpts");
    opts.innerHTML = "";
    q.options.forEach((opt, idx) => {{
      const isSelected = picked.includes(idx);
      const isCorrect = q.correct.includes(idx);
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "opt";
      if (isSelected) btn.classList.add("selected");
      if (showFeedback) {{
        if (isCorrect && isSelected) btn.classList.add("correct");
        else if (isSelected && !isCorrect) btn.classList.add("wrong");
      }}
      btn.textContent = String.fromCharCode(65 + idx) + ") " + opt;
      btn.onclick = () => {{
        if (submitted) return;
        if (isMulti) {{
          const next = new Set(answers[q.id] || []);
          if (next.has(idx)) next.delete(idx); else next.add(idx);
          answers[q.id] = [...next].sort((a, b) => a - b);
        }} else {{
          answers[q.id] = [idx];
        }}
        renderQuestion();
      }};
      opts.appendChild(btn);
    }});

    const fb = $("qFeedback");
    if (showFeedback) {{
      const g = gradeQuestion(q, picked);
      fb.classList.remove("hidden", "ok", "partial", "bad");
      if (g.status === "correct") {{
        fb.classList.add("ok");
        fb.textContent = "Correct! +" + g.earned + " mark(s)." + (q.explanation ? " " + q.explanation : "");
      }} else if (g.status === "partial") {{
        fb.classList.add("partial");
        fb.textContent = "Partial credit: +" + g.earned + "/" + q.marks + " mark(s). Keep checking other right options." + (q.explanation ? " " + q.explanation : "");
      }} else {{
        fb.classList.add("bad");
        fb.textContent = "Incorrect (" + g.earned + " mark(s))." + (q.explanation ? " " + q.explanation : "");
      }}
    }} else {{
      fb.classList.add("hidden");
    }}

    $("prevBtn").disabled = current === 0;
    $("nextBtn").disabled = current >= session.length - 1;
    renderNav();
  }}

  function submitQuiz() {{
    if (submitted) return;
    submitted = true;
    if (timerId) {{ clearInterval(timerId); timerId = null; }}
    let earned = 0, max = 0, correct = 0, partial = 0, wrong = 0, unanswered = 0;
    const details = session.map((q, idx) => {{
      const g = gradeQuestion(q, answers[q.id] || []);
      earned += g.earned;
      max += q.marks;
      if (g.status === "correct") correct++;
      else if (g.status === "partial") partial++;
      else if (g.status === "wrong") wrong++;
      else unanswered++;
      return {{ number: idx + 1, id: q.id, stem: q.stem, status: g.status, earned: g.earned, max: q.marks, picked: answers[q.id] || [], correct: q.correct, options: q.options, explanation: q.explanation, solution_svg: q.solution_svg }};
    }});
    earned = Math.round(earned * 100) / 100;
    max = Math.round(max * 100) / 100;
    const pct = max > 0 ? Math.max(0, Math.round((earned / max) * 10000) / 100) : 0;
    const passed = pct >= (RAW.config.pass_percentage || 33);
    lastResult = {{ title: RAW.title, completedAt: new Date().toISOString(), earned, max, pct, passed, correct, partial, wrong, unanswered, details }};

    $("quizArea").classList.add("hidden");
    $("resultCard").classList.remove("hidden");
    $("scoreBig").textContent = pct + "% (" + earned + " / " + max + ")";
    $("scoreMeta").textContent = (passed ? "PASSED" : "NEEDS PRACTICE") + " • Correct: " + correct + " • Partial: " + partial + " • Wrong: " + wrong + " • Unanswered: " + unanswered;

    const list = $("reviewList");
    list.innerHTML = "";
    details.forEach((d) => {{
      const div = document.createElement("div");
      div.className = "feedback " + (d.status === "correct" ? "ok" : d.status === "partial" ? "partial" : "bad");
      const rightTxt = d.correct.map((ci) => String.fromCharCode(65 + ci) + ") " + (d.options[ci] || "")).join(" | ");
      div.textContent = "Q" + d.number + " [" + d.status.toUpperCase() + " " + d.earned + "/" + d.max + "] " + d.stem + " — Correct: " + rightTxt + (d.explanation ? " | Note: " + d.explanation : "");
      if (d.solution_svg) {{
        const wrap = document.createElement("div");
        wrap.style.cssText = "margin-top:8px;padding:8px;background:#fff;border-radius:8px;text-align:center;";
        wrap.innerHTML = d.solution_svg;
        const svg = wrap.querySelector("svg");
        if (svg) {{ svg.style.maxWidth = "100%"; svg.style.height = "auto"; svg.style.maxHeight = "260px"; }}
        div.appendChild(wrap);
      }}
      list.appendChild(div);
    }});
  }}

  function startQuiz() {{
    buildSession();
    $("introCard").classList.add("hidden");
    $("resultCard").classList.add("hidden");
    $("quizArea").classList.remove("hidden");
    if (timerId) clearInterval(timerId);
    if (RAW.config.total_time_seconds > 0) {{
      remaining = RAW.config.total_time_seconds;
      $("timerPill").classList.remove("hidden", "low");
      $("timerPill").textContent = formatTime(remaining);
      timerId = setInterval(() => {{
        remaining -= 1;
        $("timerPill").textContent = formatTime(Math.max(0, remaining));
        if (remaining <= 60) $("timerPill").classList.add("low");
        if (remaining <= 0) submitQuiz();
      }}, 1000);
    }} else {{
      $("timerPill").classList.add("hidden");
    }}
    renderQuestion();
  }}

  $("themeBtn").onclick = () => {{
    const cur = document.documentElement.getAttribute("data-theme");
    document.documentElement.setAttribute("data-theme", cur === "dark" ? "light" : "dark");
  }};
  $("startBtn").onclick = startQuiz;
  $("restartBtn").onclick = startQuiz;
  $("retakeBtn").onclick = startQuiz;
  $("prevBtn").onclick = () => {{ if (current > 0) {{ current--; renderQuestion(); }} }};
  $("nextBtn").onclick = () => {{ if (current < session.length - 1) {{ current++; renderQuestion(); }} }};
  $("submitBtn").onclick = submitQuiz;
  $("downloadResultBtn").onclick = () => {{
    if (!lastResult) return;
    const blob = new Blob([JSON.stringify(lastResult, null, 2)], {{ type: "application/json" }});
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = "quiz-result.json";
    a.click();
    URL.revokeObjectURL(url);
  }};

  const pool = (RAW.config.questions_to_pick && RAW.config.questions_to_pick > 0) ? Math.min(RAW.config.questions_to_pick, RAW.questions.length) : RAW.questions.length;
  $("introSummary").textContent = pool + " question(s)" + (RAW.config.total_time_seconds > 0 ? " • Timer: " + formatTime(RAW.config.total_time_seconds) : " • Untimed") + (RAW.config.instant_feedback ? " • Instant feedback enabled" : " • Exam mode (feedback at end)") + " • Pass floor: " + (RAW.config.pass_percentage || 33) + "%.";
}})();
</script>
</body>
</html>
"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_standalone_html_escapes_script_injection() {
        let q = QuestionPayload {
            grade_level: 10,
            subject_code: "CS".into(),
            question_type: "mcq_single".into(),
            difficulty: "medium".into(),
            blooms_level: "apply".into(),
            language_code: "en".into(),
            ncert_chapter_id: None,
            marks: 1.0,
            stem: "Dangerous </script><script>alert(1)</script> stem".into(),
            options: vec!["<b>Safe</b>".into(), "Plain".into()],
            answer_key: "A".into(),
            rubric_keywords: vec![],
            version: 1,
            status: "ready".into(),
            parent_question_id: None,
            correct_option_indices: vec![0],
            code_block: Some("if (a < b) { console.log('</script>'); }".into()),
            code_language: Some("js".into()),
            explanation: Some("Check escaping".into()),
            image_relpath: None,
            bank_id: None,
            category_id: None,
            tags: vec![],
            ncert_lo_code: None,
            secondary_language_code: None,
            secondary_stem: None,
            secondary_options: vec![],
            numerical_answer: None,
            numerical_tolerance: None,
            matching_pairs: vec![],
            diagram: None,
            solution_diagram: None,
        };
        let html = compile_standalone_quiz_html(
            "XSS <Test>",
            "CS",
            "2026-12-22",
            &[("q1".into(), q)],
            &QuizRuntimeConfig::default(),
        );
        assert!(html.contains("<!DOCTYPE html>"));
        assert!(html.contains("XSS &lt;Test&gt;"));
        assert!(!html.contains("</script><script>alert(1)</script>"));
        assert!(html.contains("<\\/script>"));
    }
}
