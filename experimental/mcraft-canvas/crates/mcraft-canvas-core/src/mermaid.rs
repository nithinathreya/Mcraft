use crate::geometry::estimate_text_width;
use crate::schema::{CanvasElement, ElementType};
use crate::skeleton::{expand_skeletons, BindingEndpointSpec, ElementSkeleton, LabelSpec};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone)]
struct FlowNode {
    id: String,
    label: String,
    kind: ElementType,
    subgraph: Option<String>,
}

#[derive(Debug, Clone)]
struct FlowEdge {
    from: String,
    to: String,
    stroke_style: String,
    stroke_width: f64,
}

fn parse_node_token(raw: &str) -> Option<(String, Option<String>, ElementType)> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }
    let id_end = s
        .find(|c: char| ['[', '(', '{'].contains(&c))
        .unwrap_or(s.len());
    let id = s[..id_end].trim().to_string();
    if id.is_empty() {
        return None;
    }
    let rest = s[id_end..].trim();
    if rest.is_empty() {
        return Some((id, None, ElementType::Rectangle));
    }
    let (kind, inner) = if rest.starts_with("((") && rest.ends_with("))") && rest.len() >= 4 {
        (ElementType::Ellipse, &rest[2..rest.len() - 2])
    } else if rest.starts_with('[') && rest.ends_with(']') && rest.len() >= 2 {
        (ElementType::Rectangle, &rest[1..rest.len() - 1])
    } else if rest.starts_with('(') && rest.ends_with(')') && rest.len() >= 2 {
        (ElementType::Rectangle, &rest[1..rest.len() - 1])
    } else if rest.starts_with('{') && rest.ends_with('}') && rest.len() >= 2 {
        (ElementType::Diamond, &rest[1..rest.len() - 1])
    } else {
        (ElementType::Rectangle, rest)
    };
    let clean = inner.trim().trim_matches('"').trim_matches('\'').to_string();
    Some((id, Some(clean), kind))
}

fn split_edge_line(line: &str) -> Option<(&str, &str, &'static str, f64)> {
    for (op, style, width) in [
        ("-.->", "dashed", 2.0),
        ("==>", "solid", 3.0),
        ("-->", "solid", 2.0),
        ("---", "solid", 2.0),
    ] {
        if let Some(pos) = line.find(op) {
            let lhs = line[..pos].trim();
            let mut rhs = line[pos + op.len()..].trim();
            if rhs.starts_with('|') {
                if let Some(end_pipe) = rhs[1..].find('|') {
                    rhs = rhs[end_pipe + 2..].trim();
                }
            }
            if !lhs.is_empty() && !rhs.is_empty() {
                return Some((lhs, rhs, style, width));
            }
        }
    }
    None
}

/// Parses Mermaid flowchart syntax (`TD|TB|LR|RL|BT`) and lays it out with a layered Sugiyama DAG layout.
pub fn parse_mermaid_to_elements(source: &str) -> Vec<CanvasElement> {
    let mut horizontal = false;
    let mut nodes: HashMap<String, FlowNode> = HashMap::new();
    let mut order: Vec<String> = Vec::new();
    let mut edges: Vec<FlowEdge> = Vec::new();
    let mut current_subgraph: Option<String> = None;

    let mut ensure_node = |id: String, label: Option<String>, kind: ElementType, sg: &Option<String>| {
        if let Some(existing) = nodes.get_mut(&id) {
            if let Some(l) = label {
                if !l.is_empty() {
                    existing.label = l;
                    existing.kind = kind;
                }
            }
            if existing.subgraph.is_none() {
                existing.subgraph = sg.clone();
            }
        } else {
            let lbl = label.filter(|s| !s.is_empty()).unwrap_or_else(|| id.clone());
            order.push(id.clone());
            nodes.insert(
                id.clone(),
                FlowNode {
                    id,
                    label: lbl,
                    kind,
                    subgraph: sg.clone(),
                },
            );
        }
    };

    for raw_line in source.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with("%%") {
            continue;
        }
        let lower = line.to_lowercase();
        if lower.starts_with("flowchart ") || lower.starts_with("graph ") {
            if lower.contains(" lr") || lower.contains(" rl") {
                horizontal = true;
            }
            continue;
        }
        if lower.starts_with("subgraph ") {
            current_subgraph = Some(line["subgraph ".len()..].trim().trim_matches('"').to_string());
            continue;
        }
        if lower == "end" {
            current_subgraph = None;
            continue;
        }

        if let Some((lhs, rhs, style, width)) = split_edge_line(line) {
            if let (Some((lid, llbl, lkind)), Some((rid, rlbl, rkind))) =
                (parse_node_token(lhs), parse_node_token(rhs))
            {
                ensure_node(lid.clone(), llbl, lkind, &current_subgraph);
                ensure_node(rid.clone(), rlbl, rkind, &current_subgraph);
                edges.push(FlowEdge {
                    from: lid,
                    to: rid,
                    stroke_style: style.to_string(),
                    stroke_width: width,
                });
            }
        } else if let Some((id, lbl, kind)) = parse_node_token(line) {
            ensure_node(id, lbl, kind, &current_subgraph);
        }
    }

    if nodes.is_empty() {
        return Vec::new();
    }

    // Cycle-safe longest-path layer assignment
    let mut rank: HashMap<String, usize> = order.iter().map(|id| (id.clone(), 0)).collect();
    let mut visiting = HashSet::new();
    for _ in 0..order.len() {
        let mut changed = false;
        for e in &edges {
            if e.from == e.to {
                continue;
            }
            visiting.insert(&e.from);
            let rf = *rank.get(&e.from).unwrap_or(&0);
            let rt = *rank.get(&e.to).unwrap_or(&0);
            if rf + 1 > rt && rf + 1 <= order.len() {
                rank.insert(e.to.clone(), rf + 1);
                changed = true;
            }
            visiting.remove(&e.from);
        }
        if !changed {
            break;
        }
    }

    let max_rank = rank.values().copied().max().unwrap_or(0);
    let mut layers: Vec<Vec<String>> = vec![Vec::new(); max_rank + 1];
    for id in &order {
        let r = *rank.get(id).unwrap_or(&0);
        layers[r].push(id.clone());
    }

    // Barycenter crossing reduction (4 sweeps)
    let mut parents: HashMap<String, Vec<String>> = HashMap::new();
    for e in &edges {
        parents.entry(e.to.clone()).or_default().push(e.from.clone());
    }
    for _ in 0..4 {
        for r in 1..=max_rank {
            let prev_pos: HashMap<String, usize> = layers[r - 1]
                .iter()
                .enumerate()
                .map(|(i, id)| (id.clone(), i))
                .collect();
            layers[r].sort_by(|a, b| {
                let ba = parents
                    .get(a)
                    .map(|ps| {
                        let sum: usize = ps.iter().filter_map(|p| prev_pos.get(p)).sum();
                        let cnt = ps.iter().filter(|p| prev_pos.contains_key(*p)).count().max(1);
                        sum as f64 / cnt as f64
                    })
                    .unwrap_or(0.0);
                let bb = parents
                    .get(b)
                    .map(|ps| {
                        let sum: usize = ps.iter().filter_map(|p| prev_pos.get(p)).sum();
                        let cnt = ps.iter().filter(|p| prev_pos.contains_key(*p)).count().max(1);
                        sum as f64 / cnt as f64
                    })
                    .unwrap_or(0.0);
                ba.partial_cmp(&bb).unwrap_or(std::cmp::Ordering::Equal)
            });
        }
    }

    let palette = [
        ("#e0e7ff", "#4338ca"),
        ("#fef3c7", "#b45309"),
        ("#dcfce7", "#15803d"),
        ("#e0f2fe", "#0369a1"),
        ("#fce7f3", "#be185d"),
    ];

    let mut skeletons: Vec<ElementSkeleton> = Vec::new();
    let mut sg_bounds: HashMap<String, (f64, f64, f64, f64)> = HashMap::new();

    let gap_x = 56.0;
    let gap_y = 84.0;
    for (r, layer) in layers.iter().enumerate() {
        let mut cursor = 80.0;
        for id in layer {
            let node = &nodes[id];
            let fs = if r == 0 { 16.0 } else { 14.0 };
            let w = (estimate_text_width(&node.label, fs) + 44.0).clamp(160.0, 320.0);
            let h = if node.kind == ElementType::Diamond { 82.0 } else { 62.0 };
            let (x, y) = if horizontal {
                (80.0 + (r as f64) * (260.0 + gap_x), cursor)
            } else {
                (cursor, 80.0 + (r as f64) * (h + gap_y))
            };
            cursor += if horizontal { h + 44.0 } else { w + gap_x };

            if let Some(sg) = &node.subgraph {
                let entry = sg_bounds
                    .entry(sg.clone())
                    .or_insert((x - 24.0, y - 36.0, x + w + 24.0, y + h + 24.0));
                entry.0 = entry.0.min(x - 24.0);
                entry.1 = entry.1.min(y - 36.0);
                entry.2 = entry.2.max(x + w + 24.0);
                entry.3 = entry.3.max(y + h + 24.0);
            }

            let (bg, stroke) = palette[r % palette.len()];
            skeletons.push(ElementSkeleton {
                id: Some(node.id.clone()),
                kind: node.kind,
                x,
                y,
                width: Some(w),
                height: Some(h),
                background_color: Some(bg.to_string()),
                stroke_color: Some(stroke.to_string()),
                fill_style: Some("solid".to_string()),
                stroke_width: Some(2.0),
                stroke_style: None,
                roughness: Some(1.0),
                opacity: None,
                label: Some(LabelSpec {
                    text: node.label.clone(),
                    font_size: Some(fs),
                    font_family: Some(1),
                    stroke_color: Some("#1e293b".to_string()),
                }),
                text: None,
                font_size: None,
                font_family: None,
                points: None,
                start: None,
                end: None,
                start_arrowhead: None,
                end_arrowhead: None,
                name: None,
            });
        }
    }

    // Emit subgraph frames behind nodes
    let mut final_skeletons: Vec<ElementSkeleton> = Vec::new();
    for (i, (sg_name, (min_x, min_y, max_x, max_y))) in sg_bounds.into_iter().enumerate() {
        final_skeletons.push(ElementSkeleton {
            id: Some(format!("sg_{i}")),
            kind: ElementType::Frame,
            x: min_x,
            y: min_y,
            width: Some(max_x - min_x),
            height: Some(max_y - min_y),
            background_color: Some("transparent".to_string()),
            stroke_color: Some("#94a3b8".to_string()),
            fill_style: None,
            stroke_width: Some(1.5),
            stroke_style: Some("dashed".to_string()),
            roughness: Some(0.0),
            opacity: Some(80.0),
            label: None,
            text: None,
            font_size: None,
            font_family: None,
            points: None,
            start: None,
            end: None,
            start_arrowhead: None,
            end_arrowhead: None,
            name: Some(sg_name),
        });
    }
    final_skeletons.extend(skeletons);

    for (i, e) in edges.iter().enumerate() {
        final_skeletons.push(ElementSkeleton {
            id: Some(format!("me_{i}")),
            kind: ElementType::Arrow,
            x: 0.0,
            y: 0.0,
            width: None,
            height: None,
            background_color: None,
            stroke_color: Some("#4f46e5".to_string()),
            fill_style: None,
            stroke_width: Some(e.stroke_width),
            stroke_style: Some(e.stroke_style.clone()),
            roughness: Some(1.0),
            opacity: None,
            label: None,
            text: None,
            font_size: None,
            font_family: None,
            points: None,
            start: Some(BindingEndpointSpec { id: e.from.clone() }),
            end: Some(BindingEndpointSpec { id: e.to.clone() }),
            start_arrowhead: None,
            end_arrowhead: Some("arrow".to_string()),
            name: None,
        });
    }

    expand_skeletons(&final_skeletons)
}
