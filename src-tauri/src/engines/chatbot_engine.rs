//! Pure-Rust Deterministic Offline Chatbot Flow Executor (Sunbird UCI pattern).
//! Evaluates JSON node graphs (`message`, `choice`, `quiz_question`, `dial_lookup`, `branch`, `end`)
//! 100% offline with zero external LLM required.

use crate::domain::sunbird::{ChatbotChoice, ChatbotFlowPayload, ChatbotNode};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatbotStepResult {
    pub flow_key: String,
    pub node_id: String,
    pub kind: String,
    pub text: String,
    pub choices: Vec<ChatbotChoice>,
    pub feedback: Option<String>,
    pub dial_code_lookup: Option<String>,
    pub done: bool,
    pub needs_ai_fallback: bool,
}

fn find_node<'a>(flow: &'a ChatbotFlowPayload, id: &str) -> Option<&'a ChatbotNode> {
    flow.nodes.iter().find(|n| n.id == id)
}

/// Advances a deterministic chatbot flow given the current node ID and optional user input.
pub fn step_flow(
    flow: &ChatbotFlowPayload,
    current_node_id: Option<&str>,
    user_input: Option<&str>,
) -> ChatbotStepResult {
    let start_id = current_node_id
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(&flow.start_node_id);

    let Some(node) = find_node(flow, start_id) else {
        return ChatbotStepResult {
            flow_key: flow.flow_key.clone(),
            node_id: start_id.to_string(),
            kind: "end".into(),
            text: "Conversation node not found. Restarting is recommended.".into(),
            choices: Vec::new(),
            feedback: None,
            dial_code_lookup: None,
            done: true,
            needs_ai_fallback: false,
        };
    };

    // Initial render when no user input is provided
    let Some(input_raw) = user_input.map(str::trim).filter(|s| !s.is_empty()) else {
        return ChatbotStepResult {
            flow_key: flow.flow_key.clone(),
            node_id: node.id.clone(),
            kind: node.kind.clone(),
            text: node.text.clone(),
            choices: node.choices.clone(),
            feedback: None,
            dial_code_lookup: None,
            done: node.kind == "end",
            needs_ai_fallback: false,
        };
    };

    match node.kind.as_str() {
        "choice" => {
            let input_lower = input_raw.to_ascii_lowercase();
            let matched = node.choices.iter().find(|c| {
                c.next_node_id == input_raw
                    || c.label.to_ascii_lowercase() == input_lower
                    || c.value
                        .as_deref()
                        .is_some_and(|v| v.to_ascii_lowercase() == input_lower)
            });
            if let Some(choice) = matched {
                let next = find_node(flow, &choice.next_node_id);
                if let Some(n) = next {
                    return ChatbotStepResult {
                        flow_key: flow.flow_key.clone(),
                        node_id: n.id.clone(),
                        kind: n.kind.clone(),
                        text: n.text.clone(),
                        choices: n.choices.clone(),
                        feedback: None,
                        dial_code_lookup: None,
                        done: n.kind == "end",
                        needs_ai_fallback: false,
                    };
                }
            }
            ChatbotStepResult {
                flow_key: flow.flow_key.clone(),
                node_id: node.id.clone(),
                kind: node.kind.clone(),
                text: node.text.clone(),
                choices: node.choices.clone(),
                feedback: Some("Please pick one of the listed options.".into()),
                dial_code_lookup: None,
                done: false,
                needs_ai_fallback: true,
            }
        }
        "quiz_question" => {
            let is_correct = node
                .correct_option
                .as_deref()
                .is_some_and(|ans| ans.eq_ignore_ascii_case(input_raw));
            let fb = if is_correct {
                format!(
                    "Correct! {}",
                    node.explanation.as_deref().unwrap_or("")
                )
                .trim()
                .to_string()
            } else {
                format!(
                    "Not quite. Correct answer: {}. {}",
                    node.correct_option.as_deref().unwrap_or("-"),
                    node.explanation.as_deref().unwrap_or("")
                )
                .trim()
                .to_string()
            };
            if let Some(next_id) = &node.next_node_id {
                if let Some(n) = find_node(flow, next_id) {
                    return ChatbotStepResult {
                        flow_key: flow.flow_key.clone(),
                        node_id: n.id.clone(),
                        kind: n.kind.clone(),
                        text: n.text.clone(),
                        choices: n.choices.clone(),
                        feedback: Some(fb),
                        dial_code_lookup: None,
                        done: n.kind == "end",
                        needs_ai_fallback: false,
                    };
                }
            }
            ChatbotStepResult {
                flow_key: flow.flow_key.clone(),
                node_id: node.id.clone(),
                kind: "end".into(),
                text: "Quiz check complete.".into(),
                choices: Vec::new(),
                feedback: Some(fb),
                dial_code_lookup: None,
                done: true,
                needs_ai_fallback: false,
            }
        }
        "dial_lookup" => {
            let code = input_raw.to_ascii_uppercase();
            let next = node
                .next_node_id
                .as_deref()
                .and_then(|id| find_node(flow, id));
            ChatbotStepResult {
                flow_key: flow.flow_key.clone(),
                node_id: next.map(|n| n.id.clone()).unwrap_or_else(|| node.id.clone()),
                kind: next.map(|n| n.kind.clone()).unwrap_or_else(|| "dial_lookup".into()),
                text: next
                    .map(|n| n.text.clone())
                    .unwrap_or_else(|| format!("Looking up DIAL code {code}…")),
                choices: next.map(|n| n.choices.clone()).unwrap_or_default(),
                feedback: Some(format!("Lookup requested for DIAL code {code}")),
                dial_code_lookup: Some(code),
                done: next.is_some_and(|n| n.kind == "end"),
                needs_ai_fallback: false,
            }
        }
        "branch" => {
            let needle = node
                .branch_contains
                .as_deref()
                .unwrap_or("")
                .to_ascii_lowercase();
            let hit = !needle.is_empty() && input_raw.to_ascii_lowercase().contains(&needle);
            let target_id = if hit {
                node.next_node_id.as_deref()
            } else {
                node.branch_false_node_id.as_deref()
            };
            if let Some(n) = target_id.and_then(|id| find_node(flow, id)) {
                return ChatbotStepResult {
                    flow_key: flow.flow_key.clone(),
                    node_id: n.id.clone(),
                    kind: n.kind.clone(),
                    text: n.text.clone(),
                    choices: n.choices.clone(),
                    feedback: None,
                    dial_code_lookup: None,
                    done: n.kind == "end",
                    needs_ai_fallback: false,
                };
            }
            ChatbotStepResult {
                flow_key: flow.flow_key.clone(),
                node_id: node.id.clone(),
                kind: node.kind.clone(),
                text: node.text.clone(),
                choices: node.choices.clone(),
                feedback: None,
                dial_code_lookup: None,
                done: false,
                needs_ai_fallback: true,
            }
        }
        _ => {
            if let Some(next_id) = &node.next_node_id {
                if let Some(n) = find_node(flow, next_id) {
                    return ChatbotStepResult {
                        flow_key: flow.flow_key.clone(),
                        node_id: n.id.clone(),
                        kind: n.kind.clone(),
                        text: n.text.clone(),
                        choices: n.choices.clone(),
                        feedback: None,
                        dial_code_lookup: None,
                        done: n.kind == "end",
                        needs_ai_fallback: false,
                    };
                }
            }
            ChatbotStepResult {
                flow_key: flow.flow_key.clone(),
                node_id: node.id.clone(),
                kind: "end".into(),
                text: node.text.clone(),
                choices: Vec::new(),
                feedback: None,
                dial_code_lookup: None,
                done: true,
                needs_ai_fallback: false,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chatbot_deterministic_branching_and_quiz() {
        let flow = ChatbotFlowPayload {
            flow_key: "test_flow".into(),
            title: "Test".into(),
            description: "".into(),
            audience_type: "student".into(),
            is_active: true,
            start_node_id: "start".into(),
            nodes: vec![
                ChatbotNode {
                    id: "start".into(),
                    kind: "choice".into(),
                    text: "Pick mode".into(),
                    choices: vec![
                        ChatbotChoice {
                            label: "Quiz".into(),
                            next_node_id: "q1".into(),
                            value: Some("quiz".into()),
                        },
                        ChatbotChoice {
                            label: "DIAL".into(),
                            next_node_id: "dial".into(),
                            value: Some("dial".into()),
                        },
                    ],
                    next_node_id: None,
                    correct_option: None,
                    explanation: None,
                    branch_contains: None,
                    branch_false_node_id: None,
                },
                ChatbotNode {
                    id: "q1".into(),
                    kind: "quiz_question".into(),
                    text: "2 + 2 = ?".into(),
                    choices: vec![],
                    next_node_id: Some("end".into()),
                    correct_option: Some("4".into()),
                    explanation: Some("Basic arithmetic".into()),
                    branch_contains: None,
                    branch_false_node_id: None,
                },
                ChatbotNode {
                    id: "dial".into(),
                    kind: "dial_lookup".into(),
                    text: "Enter code".into(),
                    choices: vec![],
                    next_node_id: Some("end".into()),
                    correct_option: None,
                    explanation: None,
                    branch_contains: None,
                    branch_false_node_id: None,
                },
                ChatbotNode {
                    id: "end".into(),
                    kind: "end".into(),
                    text: "Done!".into(),
                    choices: vec![],
                    next_node_id: None,
                    correct_option: None,
                    explanation: None,
                    branch_contains: None,
                    branch_false_node_id: None,
                },
            ],
        };

        let s0 = step_flow(&flow, None, None);
        assert_eq!(s0.node_id, "start");
        let s1 = step_flow(&flow, Some("start"), Some("quiz"));
        assert_eq!(s1.node_id, "q1");
        let s2 = step_flow(&flow, Some("q1"), Some("4"));
        assert!(s2.done);
        assert!(s2.feedback.unwrap().contains("Correct!"));
        let s3 = step_flow(&flow, Some("dial"), Some("mc-cb10-sci-4f9a"));
        assert_eq!(s3.dial_code_lookup.as_deref(), Some("MC-CB10-SCI-4F9A"));
    }
}
