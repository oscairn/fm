// SPDX-License-Identifier: AGPL-3.0-or-later
//! The algorithm widget's table (`Layouts/widgets/algorithm.slint`) is the 88 routings of `fm_core::routing` laid out as
//! a signal flow, packed into integers: this test makes the table and fails when the file's differs (set `FM_WRITE_TABLE=1`
//! to rewrite it). The layout (`algorithm_layout`, below) is the host's FM view's (oscairn/oscairn `ui/src/fm.rs`, which is
//! AGPL-3.0-or-later like this repository), ported so the widget draws what that view drew.
//!
//! Per routing the table holds: a header (columns, rows, the feedback's operator from and to, from 1, 0 for none), each
//! operator's column and row (in quarter rows) and the wires as segments between nodes (a wire that skips a column
//! passes through a node in it, as in the host's picture), a segment's last column being the output line's, and two flags
//! for whether it starts and ends at a box.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]

use fm_core::routing::ROUTINGS;
use std::fmt::Write;

/// A place in the flow: an operator, or a point a long wire passes through in a column it skips.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlowNode {
    pub op: Option<usize>,
    /// 0 is the leftmost; the carriers are in the last.
    pub column: usize,
    /// In rows from the top, at least one apart within a column.
    pub y: f32,
}

/// One wire as the nodes it passes: from operator `source` to operator `target`, or to the output line.
#[derive(Clone, Debug, PartialEq)]
pub struct Chain {
    pub source: usize,
    pub target: Option<usize>,
    pub nodes: Vec<usize>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Flow {
    pub columns: usize,
    /// The operators first (operator n at n - 1), then the pass-through points.
    pub nodes: Vec<FlowNode>,
    pub chains: Vec<Chain>,
    /// Wires that run backward (modulation inside a cycle) and the routing's feedback: (from, to) operators,
    /// drawn as loops.
    pub loops: Vec<(usize, usize)>,
    /// The rows the flow spans.
    pub rows: f32,
}

/// The flow of the first `count` (at most 8) operators of `routing` (eight operators' input masks, the
/// carriers' mask, the feedback's operator from and to). An operator's column is its distance from the
/// output: the carriers are in the last, what modulates a carrier one column left, and so on (a cycle is cut
/// after eight passes and its backward wires are loops). A wire that skips a column passes through a point
/// in it, which keeps its row clear of boxes. Rows are found by repeated sweeps that put each node at the
/// mean row of what it is wired to, which keeps wires from crossing where the routing allows it.
pub fn algorithm_layout(routing: &[u8; 11], count: usize) -> Flow {
    let count = count.min(8);
    let modulates = |m: usize, t: usize| m != t && routing[t] & (1 << m) != 0;
    let mut layer = vec![-1i32; count];
    for (n, l) in layer.iter_mut().enumerate() {
        if routing[8] & (1 << n) != 0 {
            *l = 0;
        }
    }
    let spread = |layer: &mut Vec<i32>| {
        for _ in 0..8 {
            for t in 0..count {
                for m in 0..count {
                    if layer[t] >= 0 && modulates(m, t) && layer[m] < layer[t] + 1 {
                        layer[m] = (layer[t] + 1).min(7);
                    }
                }
            }
        }
    };
    spread(&mut layer);
    // What no path reaches the output from stands where a carrier does, with its own modulators before it.
    for l in &mut layer {
        *l = (*l).max(0);
    }
    spread(&mut layer);
    let mut distinct = layer.clone();
    distinct.sort_unstable();
    distinct.dedup();
    let columns = distinct.len();
    let column = |n: usize| columns - 1 - distinct.iter().position(|&l| l == layer[n]).unwrap_or(0);
    let mut flow = Flow {
        columns,
        ..Default::default()
    };
    for n in 0..count {
        flow.nodes.push(FlowNode {
            op: Some(n),
            column: column(n),
            y: 0.,
        });
    }
    let pass = |flow: &mut Flow, from: usize, to_column: usize| -> Vec<usize> {
        let mut nodes = vec![from];
        for c in flow.nodes[from].column + 1..to_column {
            flow.nodes.push(FlowNode {
                op: None,
                column: c,
                y: 0.,
            });
            nodes.push(flow.nodes.len() - 1);
        }
        nodes
    };
    for t in 0..count {
        for m in 0..count {
            if !modulates(m, t) {
                continue;
            }
            if layer[m] > layer[t] {
                let mut nodes = pass(&mut flow, m, column(t));
                nodes.push(t);
                flow.chains.push(Chain {
                    source: m,
                    target: Some(t),
                    nodes,
                });
            } else {
                flow.loops.push((m, t));
            }
        }
    }
    for n in 0..count {
        if routing[8] & (1 << n) != 0 {
            let nodes = pass(&mut flow, n, columns);
            flow.chains.push(Chain {
                source: n,
                target: None,
                nodes,
            });
        }
    }
    let (from, to) = (usize::from(routing[9]), usize::from(routing[10]));
    if (1..=count).contains(&from) && (1..=count).contains(&to) {
        flow.loops.push((from - 1, to - 1));
    }
    sweep(&mut flow);
    flow
}

/// Puts the nodes of a column at least a row apart, each as near the mean row of its neighbors (`want`)
/// as that allows, the column shifted to keep the mean of the wanted rows.
fn settle(nodes: &mut [FlowNode], column: &[usize], want: &dyn Fn(&[FlowNode], usize) -> Option<f32>) {
    if column.is_empty() {
        return;
    }
    let mut order: Vec<(f32, f32, usize)> = column
        .iter()
        .map(|&i| (want(nodes, i).unwrap_or(nodes[i].y), nodes[i].y, i))
        .collect();
    order.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)).then(a.2.cmp(&b.2)));
    let mut placed = Vec::with_capacity(order.len());
    let mut previous = f32::MIN / 2.;
    for (wanted, _, _) in &order {
        let y = wanted.max(previous + 1.);
        placed.push(y);
        previous = y;
    }
    let shift = order
        .iter()
        .zip(&placed)
        .map(|((wanted, _, _), y)| wanted - y)
        .sum::<f32>()
        / order.len() as f32;
    for ((_, _, i), y) in order.iter().zip(placed) {
        nodes[*i].y = y + shift;
    }
}

fn sweep(flow: &mut Flow) {
    let mut by_column: Vec<Vec<usize>> = vec![vec![]; flow.columns];
    for (i, n) in flow.nodes.iter().enumerate() {
        by_column[n.column].push(i);
    }
    for column in &by_column {
        for (k, &i) in column.iter().enumerate() {
            flow.nodes[i].y = k as f32;
        }
    }
    let (mut next, mut before) = (vec![vec![]; flow.nodes.len()], vec![vec![]; flow.nodes.len()]);
    for chain in &flow.chains {
        for pair in chain.nodes.windows(2) {
            next[pair[0]].push(pair[1]);
            before[pair[1]].push(pair[0]);
        }
    }
    let mean = |neighbors: &Vec<Vec<usize>>| {
        let neighbors = neighbors.clone();
        move |nodes: &[FlowNode], i: usize| {
            let list = &neighbors[i];
            (!list.is_empty()).then(|| list.iter().map(|&j| nodes[j].y).sum::<f32>() / list.len() as f32)
        }
    };
    let (toward_output, toward_input) = (mean(&next), mean(&before));
    for _ in 0..8 {
        for c in (0..flow.columns.saturating_sub(1)).rev() {
            settle(&mut flow.nodes, &by_column[c], &toward_output);
        }
        for column in by_column.iter().skip(1) {
            settle(&mut flow.nodes, column, &toward_input);
        }
    }
    let low = flow.nodes.iter().map(|n| n.y).fold(f32::MAX, f32::min);
    for n in &mut flow.nodes {
        n.y -= low;
    }
    flow.rows = flow.nodes.iter().map(|n| n.y).fold(0., f32::max) + 1.;
}

/// The host's sweep leaves a gap of several empty rows in a few routings (29, 30, 65), which a picture that fits its rows to
/// the room would draw as a band of nothing: every gap between rows with nodes is closed to one and a half rows (order kept,
/// so no wire crosses that did not).
fn close_gaps(flow: &mut Flow) {
    let mut ys: Vec<f32> = flow.nodes.iter().map(|n| n.y).collect();
    ys.sort_by(f32::total_cmp);
    ys.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
    let mut shift = 0.;
    let mut moved = vec![(ys[0], 0.)];
    for w in ys.windows(2) {
        shift += (w[1] - w[0] - 1.5).max(0.);
        moved.push((w[1], shift));
    }
    for n in &mut flow.nodes {
        n.y -= moved.iter().rev().find(|(y, _)| n.y >= *y - 1e-3).map_or(0., |m| m.1);
    }
    flow.rows = flow.nodes.iter().map(|n| n.y).fold(0., f32::max) + 1.;
}

/// The table's text for the widget file: four arrays, as `property` lines.
fn table() -> String {
    let (mut heads, mut ops, mut starts, mut segs) = (vec![], vec![], vec![0usize], vec![]);
    for r in &ROUTINGS {
        let mut routing = [0u8; 11];
        routing[..8].copy_from_slice(&r.mods);
        routing[8] = r.carriers;
        routing[9] = r.fb_from + 1;
        routing[10] = r.fb_to + 1;
        let mut flow = algorithm_layout(&routing, 8);
        close_gaps(&mut flow);
        let quarter = |y: f32| (y * 4.).round() as usize;
        assert!(
            flow.columns <= 8 && flow.rows <= 15.,
            "the packing holds 8 columns and 15 rows: {} and {}",
            flow.columns,
            flow.rows
        );
        heads.push(
            flow.columns
                + 16 * flow.rows.ceil() as usize
                + 256 * usize::from(routing[9])
                + 4096 * usize::from(routing[10]),
        );
        for n in &flow.nodes[..8] {
            assert!(quarter(n.y) < 64);
            ops.push(n.column + 8 * quarter(n.y));
        }
        for chain in &flow.chains {
            let at = |i: usize| (flow.nodes[i].column, quarter(flow.nodes[i].y));
            let mut pairs: Vec<((usize, usize), (usize, usize))> =
                chain.nodes.windows(2).map(|p| (at(p[0]), at(p[1]))).collect();
            if chain.target.is_none() {
                let last = at(*chain.nodes.last().unwrap());
                pairs.push((last, (flow.columns, last.1)));
            }
            // Bits 22 and 23: the segment starts at an operator's box, ends at one (the widget stops a wire at a box's edge).
            let last = pairs.len() - 1;
            for (k, (a, b)) in pairs.into_iter().enumerate() {
                let (from_box, to_box) = (usize::from(k == 0), usize::from(k == last && chain.target.is_some()));
                segs.push(
                    chain.source
                        + 8 * a.0
                        + 64 * b.0
                        + 1024 * a.1
                        + 65536 * b.1
                        + (1 << 22) * from_box
                        + (1 << 23) * to_box,
                );
            }
        }
        starts.push(segs.len());
    }
    let most = starts.windows(2).map(|w| w[1] - w[0]).max().unwrap();
    let mut out = String::new();
    let list = |v: &[usize]| {
        v.chunks(24)
            .map(|c| c.iter().map(ToString::to_string).collect::<Vec<_>>().join(","))
            .collect::<Vec<_>>()
            .join(",\n        ")
    };
    writeln!(out, "    // At most {most} segments a routing.").unwrap();
    for (name, v) in [("heads", &heads), ("ops", &ops), ("starts", &starts), ("segs", &segs)] {
        writeln!(out, "    property <[int]> {name}: [\n        {}\n    ];", list(v)).unwrap();
    }
    out
}

#[test]
fn the_algorithm_widgets_table_is_the_routings() {
    let path = "../../Layouts/widgets/algorithm.slint";
    let file = std::fs::read_to_string(path).unwrap().replace("\r\n", "\n");
    let (begin, end) = ("    // TABLE-BEGIN\n", "    // TABLE-END\n");
    let (a, b) = (file.find(begin).unwrap() + begin.len(), file.find(end).unwrap());
    let made = table();
    if std::env::var_os("FM_WRITE_TABLE").is_some() {
        std::fs::write(path, format!("{}{}{}", &file[..a], made, &file[b..])).unwrap();
    } else {
        assert!(
            file[a..b] == *made,
            "{path}: its table is not the routings' (FM_WRITE_TABLE=1 cargo test -p fm-clap --test widget_tables)"
        );
    }
}
