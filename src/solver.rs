//! 到達局面グラフの列挙と後退解析．

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, OnceLock};

use crate::game::{Capacity, Evaluation, Game, Mark, Rule, Settings, better_for_mover};

const PLAYER_BITS: u32 = 20;
const PLAYER_MASK: u64 = (1 << PLAYER_BITS) - 1;
const LENGTH_SHIFT: u32 = 16;
const INFINITE_SHIFT: u32 = 19;
const TURN_SHIFT: u32 = 40;
const WIN_MASKS: [u16; 8] = [
    0b000_000_111,
    0b000_111_000,
    0b111_000_000,
    0b001_001_001,
    0b010_010_010,
    0b100_100_100,
    0b100_010_001,
    0b001_010_100,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct State(u64);

impl State {
    fn initial(settings: Settings) -> Self {
        let mut packed = 0;
        if settings.kx == Capacity::Infinite {
            packed |= 1 << INFINITE_SHIFT;
        }
        if settings.ko == Capacity::Infinite {
            packed |= 1 << (PLAYER_BITS + INFINITE_SHIFT);
        }
        Self(packed)
    }

    fn to_move(self) -> Mark {
        if self.0 & (1 << TURN_SHIFT) == 0 { Mark::X } else { Mark::O }
    }

    fn part(self, mark: Mark) -> u64 {
        (self.0 >> player_shift(mark)) & PLAYER_MASK
    }

    fn mask(self, mark: Mark) -> u16 {
        let part = self.part(mark);
        if part & (1 << INFINITE_SHIFT) != 0 {
            (part & 0x1ff) as u16
        } else {
            let len = ((part >> LENGTH_SHIFT) & 0x7) as usize;
            (0..len).fold(0, |mask, index| mask | (1 << ((part >> (index * 4)) & 0xf)))
        }
    }

    fn queue(self, mark: Mark, output: &mut [u8; 10]) -> usize {
        let part = self.part(mark);
        if part & (1 << INFINITE_SHIFT) != 0 {
            let mask = (part & 0x1ff) as u16;
            let mut len = 0;
            for cell in 0..9 {
                if mask & (1 << cell) != 0 {
                    output[len] = cell;
                    len += 1;
                }
            }
            len
        } else {
            let len = ((part >> LENGTH_SHIFT) & 0x7) as usize;
            for (index, slot) in output.iter_mut().take(len).enumerate() {
                *slot = ((part >> (index * 4)) & 0xf) as u8;
            }
            len
        }
    }

    fn count(self, mark: Mark) -> usize {
        let part = self.part(mark);
        if part & (1 << INFINITE_SHIFT) != 0 {
            (part & 0x1ff).count_ones() as usize
        } else {
            ((part >> LENGTH_SHIFT) & 0x7) as usize
        }
    }

    fn oldest(self, mark: Mark) -> Option<u8> {
        (self.count(mark) != 0).then(|| (self.part(mark) & 0xf) as u8)
    }

    fn with_queue(mut self, mark: Mark, queue: &[u8], capacity: Capacity) -> Self {
        let shift = player_shift(mark);
        self.0 &= !(PLAYER_MASK << shift);
        let part = match capacity {
            Capacity::Infinite => {
                let mask = queue.iter().fold(0_u64, |mask, &cell| mask | (1 << cell));
                (1 << INFINITE_SHIFT) | mask
            }
            Capacity::Finite(_) => {
                let cells = queue
                    .iter()
                    .enumerate()
                    .fold(0_u64, |packed, (index, &cell)| packed | (u64::from(cell) << (index * 4)));
                cells | ((queue.len() as u64) << LENGTH_SHIFT)
            }
        };
        self.0 |= part << shift;
        self
    }

    fn toggle(mut self) -> Self {
        self.0 ^= 1 << TURN_SHIFT;
        self
    }
}

const fn player_shift(mark: Mark) -> u32 {
    match mark {
        Mark::X => 0,
        Mark::O => PLAYER_BITS,
    }
}

fn legal_moves(state: State, settings: Settings) -> Vec<u8> {
    let mover = state.to_move();
    let mut occupied = state.mask(Mark::X) | state.mask(Mark::O);
    if settings.rule == Rule::T1
        && let Capacity::Finite(limit) = settings.capacity(mover)
        && state.count(mover) == usize::from(limit)
    {
        occupied &= !(1 << state.oldest(mover).expect("a full finite queue has an oldest cell"));
    }
    (0..9).filter(|cell| occupied & (1 << cell) == 0).collect()
}

fn step(state: State, cell: u8, settings: Settings) -> (State, bool) {
    let mover = state.to_move();
    let capacity = settings.capacity(mover);
    let mut queue = [0_u8; 10];
    let mut len = state.queue(mover, &mut queue);
    let wins = match settings.rule {
        Rule::T1 => {
            remove_at_capacity(&mut queue, &mut len, capacity);
            queue[len] = cell;
            len += 1;
            has_line(&queue[..len])
        }
        Rule::T2 => {
            queue[len] = cell;
            len += 1;
            let wins = has_line(&queue[..len]);
            remove_over_capacity(&mut queue, &mut len, capacity);
            wins
        }
        Rule::T3 => {
            queue[len] = cell;
            len += 1;
            remove_over_capacity(&mut queue, &mut len, capacity);
            has_line(&queue[..len])
        }
    };
    (state.with_queue(mover, &queue[..len], capacity).toggle(), wins)
}

fn remove_at_capacity(queue: &mut [u8; 10], len: &mut usize, capacity: Capacity) {
    if let Capacity::Finite(limit) = capacity
        && *len == usize::from(limit)
    {
        queue.copy_within(1..*len, 0);
        *len -= 1;
    }
}

fn remove_over_capacity(queue: &mut [u8; 10], len: &mut usize, capacity: Capacity) {
    if let Capacity::Finite(limit) = capacity
        && *len > usize::from(limit)
    {
        queue.copy_within(1..*len, 0);
        *len -= 1;
    }
}

fn has_line(queue: &[u8]) -> bool {
    let mask = queue.iter().fold(0_u16, |mask, &cell| mask | (1 << cell));
    for line in WIN_MASKS {
        if mask & line == line {
            return true;
        }
    }
    false
}

#[derive(Clone, Copy, Debug)]
struct Edge {
    to: u32,
    cell: u8,
    wins: bool,
}

#[derive(Clone, Copy, Debug)]
struct ReverseEdge {
    from: u32,
    continues: bool,
}

struct Graph {
    states: Vec<State>,
    ids: HashMap<u64, u32>,
    offsets: Vec<u32>,
    edges: Vec<Edge>,
    continuing: Vec<bool>,
    reverse_offsets: Vec<u32>,
    reverse_edges: Vec<ReverseEdge>,
}

impl Graph {
    fn enumerate(settings: Settings) -> Self {
        let root = State::initial(settings);
        let mut states = vec![root];
        let mut ids = HashMap::from([(root.0, 0)]);
        let mut adjacency = vec![Vec::new()];
        let mut continuing = vec![true];
        let mut queued = vec![true];
        let mut queue = VecDeque::from([0_u32]);

        while let Some(from) = queue.pop_front() {
            let state = states[from as usize];
            let mut outgoing = Vec::new();
            for cell in legal_moves(state, settings) {
                let (next, wins) = step(state, cell, settings);
                let to = if let Some(&id) = ids.get(&next.0) {
                    id
                } else {
                    let id = u32::try_from(states.len()).expect("state count fits in u32");
                    states.push(next);
                    ids.insert(next.0, id);
                    adjacency.push(Vec::new());
                    continuing.push(false);
                    queued.push(false);
                    id
                };
                if !wins {
                    continuing[to as usize] = true;
                    if !queued[to as usize] {
                        queued[to as usize] = true;
                        queue.push_back(to);
                    }
                }
                outgoing.push(Edge { to, cell, wins });
            }
            adjacency[from as usize] = outgoing;
        }

        let (offsets, edges) = flatten(adjacency);
        let mut reverse = vec![Vec::new(); states.len()];
        for from in 0..states.len() {
            for edge in &edges[offsets[from] as usize..offsets[from + 1] as usize] {
                reverse[edge.to as usize].push(ReverseEdge {
                    from: from as u32,
                    continues: !edge.wins,
                });
            }
        }
        let (reverse_offsets, reverse_edges) = flatten_reverse(reverse);
        Self {
            states,
            ids,
            offsets,
            edges,
            continuing,
            reverse_offsets,
            reverse_edges,
        }
    }

    fn successors(&self, state: u32) -> &[Edge] {
        &self.edges[self.offsets[state as usize] as usize..self.offsets[state as usize + 1] as usize]
    }

    fn predecessors(&self, state: u32) -> &[ReverseEdge] {
        &self.reverse_edges[self.reverse_offsets[state as usize] as usize..self.reverse_offsets[state as usize + 1] as usize]
    }
}

fn flatten(adjacency: Vec<Vec<Edge>>) -> (Vec<u32>, Vec<Edge>) {
    let mut offsets = Vec::with_capacity(adjacency.len() + 1);
    let mut edges = Vec::with_capacity(adjacency.iter().map(Vec::len).sum());
    offsets.push(0);
    for mut outgoing in adjacency {
        edges.append(&mut outgoing);
        offsets.push(edges.len() as u32);
    }
    (offsets, edges)
}

fn flatten_reverse(adjacency: Vec<Vec<ReverseEdge>>) -> (Vec<u32>, Vec<ReverseEdge>) {
    let mut offsets = Vec::with_capacity(adjacency.len() + 1);
    let mut edges = Vec::with_capacity(adjacency.iter().map(Vec::len).sum());
    offsets.push(0);
    for mut outgoing in adjacency {
        edges.append(&mut outgoing);
        offsets.push(edges.len() as u32);
    }
    (offsets, edges)
}

#[derive(Clone, Debug)]
pub struct Solution {
    settings: Settings,
    states: Vec<State>,
    ids: HashMap<u64, u32>,
    offsets: Vec<u32>,
    edges: Vec<Edge>,
    values: Vec<i8>,
    plies: Vec<Option<u32>>,
}

impl Solution {
    fn build(settings: Settings) -> Self {
        assert!(settings.is_valid(), "solver requires a valid capacity");
        let graph = Graph::enumerate(settings);
        let (values, plies) = retrograde(&graph);
        Self {
            settings,
            states: graph.states,
            ids: graph.ids,
            offsets: graph.offsets,
            edges: graph.edges,
            values,
            plies,
        }
    }

    pub fn settings(&self) -> Settings {
        self.settings
    }

    pub fn reachable_positions(&self) -> usize {
        self.states.len()
    }

    pub fn initial_value(&self) -> Evaluation {
        self.evaluation(0)
    }

    pub fn value_for(&self, game: &Game) -> Evaluation {
        assert_eq!(game.settings, self.settings, "game and solution settings differ");
        self.evaluation(self.state_id(game))
    }

    pub fn evaluations(&self, game: &Game) -> [Option<Evaluation>; 9] {
        let mut result = [None; 9];
        if game.is_over() {
            return result;
        }
        let state = self.state_id(game);
        for edge in self.successors(state) {
            result[edge.cell as usize] = Some(self.edge_evaluation(*edge));
        }
        result
    }

    pub fn best_moves(&self, game: &Game) -> Vec<usize> {
        best_cells(self.evaluations(game))
    }

    pub fn best_moves_for_initial(&self) -> Vec<usize> {
        best_cells(self.state_evaluations(0))
    }

    pub fn principal_variation(&self) -> Vec<usize> {
        let mut result = Vec::new();
        let mut state = 0_u32;
        for _ in 0..self.states.len() {
            let evaluations = self.state_evaluations(state);
            let Some(cell) = best_cells(evaluations).first().copied() else {
                break;
            };
            result.push(cell);
            let edge = self
                .successors(state)
                .iter()
                .find(|edge| usize::from(edge.cell) == cell)
                .expect("a best move has a graph edge");
            if edge.wins {
                break;
            }
            state = edge.to;
            if self.evaluation(state) == Evaluation::Draw {
                break;
            }
        }
        result
    }

    fn state_id(&self, game: &Game) -> u32 {
        *self
            .ids
            .get(&game.packed_position())
            .expect("a played position belongs to its configuration graph")
    }

    fn successors(&self, state: u32) -> &[Edge] {
        &self.edges[self.offsets[state as usize] as usize..self.offsets[state as usize + 1] as usize]
    }

    fn evaluation(&self, state: u32) -> Evaluation {
        match self.values[state as usize] {
            1 => Evaluation::Win(self.plies[state as usize].expect("wins have a distance")),
            -1 => Evaluation::Loss(self.plies[state as usize].expect("losses have a distance")),
            _ => Evaluation::Draw,
        }
    }

    fn edge_evaluation(&self, edge: Edge) -> Evaluation {
        if edge.wins {
            Evaluation::Win(1)
        } else {
            match self.evaluation(edge.to) {
                Evaluation::Win(plies) => Evaluation::Loss(plies + 1),
                Evaluation::Draw => Evaluation::Draw,
                Evaluation::Loss(plies) => Evaluation::Win(plies + 1),
            }
        }
    }

    fn state_evaluations(&self, state: u32) -> [Option<Evaluation>; 9] {
        let mut result = [None; 9];
        for edge in self.successors(state) {
            result[edge.cell as usize] = Some(self.edge_evaluation(*edge));
        }
        result
    }
}

fn best_cells(evaluations: [Option<Evaluation>; 9]) -> Vec<usize> {
    let Some(best) = evaluations.iter().flatten().copied().reduce(
        |current, candidate| {
            if better_for_mover(candidate, current) { candidate } else { current }
        },
    ) else {
        return Vec::new();
    };
    evaluations
        .iter()
        .enumerate()
        .filter_map(|(cell, &evaluation)| (evaluation == Some(best)).then_some(cell))
        .collect()
}

fn retrograde(graph: &Graph) -> (Vec<i8>, Vec<Option<u32>>) {
    let count = graph.states.len();
    let mut values = vec![0_i8; count];
    let mut plies = vec![None; count];
    let mut unresolved: Vec<usize> = (0..count)
        .map(|state| graph.successors(state as u32).iter().filter(|edge| !edge.wins).count())
        .collect();
    let mut longest_winning_child = vec![0_u32; count];
    let mut queue = VecDeque::new();

    for state in 0..count {
        if !graph.continuing[state] {
            values[state] = -1;
            plies[state] = Some(0);
            queue.push_back(state as u32);
        }
    }
    for state in 0..count {
        if values[state] == 0 && graph.successors(state as u32).iter().any(|edge| edge.wins) {
            values[state] = 1;
            plies[state] = Some(1);
            queue.push_back(state as u32);
        }
    }

    while let Some(solved) = queue.pop_front() {
        let distance = plies[solved as usize].expect("decisive states have a distance");
        for incoming in graph.predecessors(solved) {
            if !incoming.continues {
                continue;
            }
            let predecessor = incoming.from as usize;
            if values[predecessor] != 0 {
                continue;
            }
            if values[solved as usize] == -1 {
                values[predecessor] = 1;
                plies[predecessor] = Some(distance + 1);
                queue.push_back(predecessor as u32);
            } else {
                unresolved[predecessor] -= 1;
                longest_winning_child[predecessor] = longest_winning_child[predecessor].max(distance);
                if unresolved[predecessor] == 0 {
                    values[predecessor] = -1;
                    plies[predecessor] = Some(longest_winning_child[predecessor] + 1);
                    queue.push_back(predecessor as u32);
                }
            }
        }
    }
    (values, plies)
}

type SolutionSlot = Arc<OnceLock<Arc<Solution>>>;

static CACHE: OnceLock<Mutex<HashMap<Settings, SolutionSlot>>> = OnceLock::new();

pub fn solve_configuration(settings: Settings) -> Arc<Solution> {
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let slot = cache
        .lock()
        .expect("solver cache lock is not poisoned")
        .entry(settings)
        .or_insert_with(|| Arc::new(OnceLock::new()))
        .clone();
    Arc::clone(slot.get_or_init(|| Arc::new(Solution::build(settings))))
}
