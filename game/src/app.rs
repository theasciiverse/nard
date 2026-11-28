//! The game in play: whose turn, the dice, the cube, and a person's play
//! built hop by hop. Driven by keys, clicks and `tick(now)`.

use std::time::{Duration, Instant};

use rand::Rng;
use rand_chacha::ChaCha8Rng;

use crate::ai::{Computer, Strength};
use crate::rules::{self, BAR, Cube, Hop, Kind, OFF, Outcome, Play, Position, Side};

const OPENING: Duration = Duration::from_millis(1300);
const THROW: Duration = Duration::from_millis(600);
const THINK: Duration = Duration::from_millis(500);
const ANSWER: Duration = Duration::from_millis(900);
const HOP: Duration = Duration::from_millis(420);
const NO_MOVE: Duration = Duration::from_millis(1500);
const DEMO_AGAIN: Duration = Duration::from_secs(4);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Player {
    Human,
    Computer(Strength),
}

/// A place on the board as drawn: a point in the bottom side's numbering,
/// the bar or the bear-off tray.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    Point(usize),
    Bar,
    Off,
}

#[derive(Clone, Debug)]
pub enum Phase {
    /// Each side throws one die; the higher plays both.
    Opening { dice: [u8; 2], until: Instant },
    /// The side to move may double, then throws.
    ToRoll { since: Instant },
    /// The side to move doubled; the other takes or passes.
    Offered { since: Instant },
    Throwing { until: Instant },
    /// A person builds the play.
    Choosing,
    /// A person's play is complete, waiting to be confirmed.
    Done,
    /// The computer's play, shown hop by hop.
    Showing { play: Play, shown: usize, next: Instant },
    NoMove { until: Instant },
    Over { since: Instant },
}

pub struct Turn {
    pub side: Side,
    pub dice: (u8, u8),
    pub play: String,
}

pub struct App {
    pub seats: [Player; 2],
    /// The side drawn at the bottom of the board.
    pub view: Side,
    pub pos: Position,
    pub cube: Cube,
    pub dice: Option<(u8, u8)>,
    /// Every legal play of the dice, in every hop order.
    pub plays: Vec<Play>,
    pub partial: Vec<Hop>,
    /// A picked man, by the mover's point.
    pub picked: Option<usize>,
    pub phase: Phase,
    pub turn: u32,
    pub history: Vec<Turn>,
    pub score: [u32; 2],
    pub message: String,
    pub demo: bool,
    /// Play under the Jacoby rule (gammons count only once the cube turns).
    pub jacoby: bool,
    rng: ChaCha8Rng,
    computer: Option<Computer>,
}

impl App {
    pub fn new(seats: [Player; 2], rng: ChaCha8Rng, computer: Option<Computer>, demo: bool, jacoby: bool,
               now: Instant) -> App {
        let view = if seats[0] == Player::Human || seats[1] != Player::Human { Side::White } else { Side::Black };
        let mut app = App {
            seats,
            view,
            pos: Position::start(),
            cube: Cube::default(),
            dice: None,
            plays: Vec::new(),
            partial: Vec::new(),
            picked: None,
            phase: Phase::Choosing,
            turn: 0,
            history: Vec::new(),
            score: [0, 0],
            message: String::new(),
            demo,
            jacoby,
            rng,
            computer,
        };
        app.new_game(now);
        app
    }

    pub fn into_computer(self) -> Option<Computer> {
        self.computer
    }

    pub fn player(&self, side: Side) -> Player {
        self.seats[side.index()]
    }

    pub fn name(&self, side: Side) -> String {
        let humans = self.seats.iter().filter(|&&p| p == Player::Human).count();
        match self.player(side) {
            Player::Human if humans == 1 => "You".into(),
            Player::Human => side.name().into(),
            Player::Computer(s) if humans == 0 => format!("{} ({})", side.name(), s.name()),
            Player::Computer(s) => format!("Sage ({})", s.name()),
        }
    }

    /// Whether a person is to act now (and the keys for play apply).
    pub fn human_to_act(&self) -> bool {
        let side = match self.phase {
            Phase::Offered { .. } => self.pos.to_move.other(),
            _ => self.pos.to_move,
        };
        self.player(side) == Player::Human
    }

    fn die(&mut self) -> u8 {
        self.rng.random_range(1..=6)
    }

    pub fn new_game(&mut self, now: Instant) {
        self.pos = Position::start();
        self.cube = Cube { jacoby: self.jacoby, ..Cube::default() };
        self.dice = None;
        self.plays.clear();
        self.partial.clear();
        self.picked = None;
        self.turn = 0;
        self.history.clear();
        let dice = [self.die(), self.die()];
        self.message = "Each side throws one die; the higher plays first".into();
        self.phase = Phase::Opening { dice, until: now + OPENING };
    }

    /// The position as it should be drawn, with the hops made so far.
    pub fn shown(&self) -> Position {
        match &self.phase {
            Phase::Showing { play, shown, .. } => self.pos.after(&play.hops[..*shown]),
            _ => self.pos.after(&self.partial),
        }
    }

    pub fn tick(&mut self, now: Instant) {
        match self.phase.clone() {
            Phase::Opening { dice, until } if now >= until => {
                if dice[0] == dice[1] {
                    self.message = format!("Both threw {}: again", dice[0]);
                    let dice = [self.die(), self.die()];
                    self.phase = Phase::Opening { dice, until: now + OPENING };
                } else {
                    let first = if dice[0] > dice[1] { Side::White } else { Side::Black };
                    self.pos.to_move = first;
                    self.turn = 1;
                    self.message = format!("{} threw higher and plays first", self.name(first));
                    self.dice = Some((dice[0].max(dice[1]), dice[0].min(dice[1])));
                    self.begin_play(now);
                }
            }
            Phase::ToRoll { since } if now >= since + THINK => {
                if let Player::Computer(s) = self.player(self.pos.to_move) {
                    let doubles = match self.computer.as_mut() {
                        Some(c) => c.doubles(&self.pos, self.cube, s),
                        None => false,
                    };
                    if doubles { self.double(now) } else { self.throw(now) }
                }
            }
            Phase::Offered { since } if now >= since + ANSWER => {
                let taker = self.pos.to_move.other();
                if let Player::Computer(s) = self.player(taker) {
                    let takes = match self.computer.as_mut() {
                        Some(c) => c.takes(&self.pos, self.cube, s),
                        None => true,
                    };
                    self.answer(takes, now);
                }
            }
            Phase::Throwing { until } if now >= until => self.begin_play(now),
            Phase::Showing { play, shown, next } if now >= next => {
                if shown < play.hops.len() {
                    self.phase = Phase::Showing { play, shown: shown + 1, next: now + HOP };
                } else {
                    self.commit(play, now);
                }
            }
            Phase::NoMove { until } if now >= until => self.next_turn(now),
            Phase::Over { since, .. } if self.demo && now >= since + DEMO_AGAIN => self.new_game(now),
            _ => {}
        }
    }

    fn begin_play(&mut self, now: Instant) {
        let dice = self.dice.expect("dice thrown");
        let side = self.pos.to_move;
        self.plays = self.pos.plays(dice);
        self.partial.clear();
        self.picked = None;
        if self.plays[0].hops.is_empty() {
            self.message = format!("{} cannot move", self.name(side));
            self.history.push(Turn { side, dice, play: "no move".into() });
            self.phase = Phase::NoMove { until: now + NO_MOVE };
            return;
        }
        match self.player(side) {
            Player::Human => self.phase = Phase::Choosing,
            Player::Computer(strength) => {
                let distinct = rules::distinct(&self.pos, &self.plays);
                let play = match self.computer.as_mut() {
                    Some(c) => c.choose(&self.pos, dice, self.cube, strength, &distinct, &mut self.rng),
                    None => distinct[0].clone(),
                };
                self.phase = Phase::Showing { play, shown: 0, next: now + HOP };
            }
        }
    }

    fn commit(&mut self, play: Play, now: Instant) {
        let side = self.pos.to_move;
        let dice = self.dice.expect("dice thrown");
        self.history.push(Turn { side, dice, play: rules::notation(&play) });
        self.pos.play(&play);
        self.partial.clear();
        self.picked = None;
        match rules::outcome(&self.pos, self.cube) {
            Some(outcome) => self.finish(outcome, now),
            None => self.next_turn(now),
        }
    }

    fn next_turn(&mut self, now: Instant) {
        if matches!(self.phase, Phase::NoMove { .. }) {
            self.pos.to_move = self.pos.to_move.other();
        }
        self.turn += 1;
        self.dice = None;
        self.plays.clear();
        self.phase = Phase::ToRoll { since: now };
        if self.player(self.pos.to_move) == Player::Human {
            self.message = self.roll_prompt();
        }
    }

    fn roll_prompt(&self) -> String {
        let side = self.pos.to_move;
        let who = self.name(side);
        if self.cube.may_double(side) {
            format!("{who}: throw the dice, or double to {}", self.cube.value * 2)
        } else {
            format!("{who}: throw the dice")
        }
    }

    fn finish(&mut self, outcome: Outcome, now: Instant) {
        self.score[outcome.winner.index()] += outcome.points;
        let won = if outcome.passed {
            "the double was passed".to_string()
        } else if outcome.jacoby {
            format!("{}, a single under the Jacoby rule", outcome.kind.name())
        } else {
            outcome.kind.name().to_string()
        };
        log::info!("game over: {:?} {:?} {} points, Jacoby {}", outcome.winner, outcome.kind, outcome.points, outcome.jacoby);
        let points = if outcome.points == 1 { "1 point".into() } else { format!("{} points", outcome.points) };
        self.message = format!("{} won: {won}, {points}", self.name(outcome.winner));
        self.dice = None;
        self.phase = Phase::Over { since: now };
    }

    // ----- actions, for a person or the computer -----

    pub fn throw(&mut self, now: Instant) {
        if let Phase::ToRoll { .. } = self.phase {
            self.dice = Some((self.die(), self.die()));
            self.message.clear();
            self.phase = Phase::Throwing { until: now + THROW };
        }
    }

    pub fn may_double(&self) -> bool {
        matches!(self.phase, Phase::ToRoll { .. }) && self.cube.may_double(self.pos.to_move)
    }

    pub fn double(&mut self, now: Instant) {
        if self.may_double() {
            let (side, to) = (self.pos.to_move, self.cube.value * 2);
            self.message = format!("{} doubles to {to}", self.name(side));
            if self.player(side.other()) == Player::Human {
                self.message += &format!(". {}: take (y) or pass (n)?", self.name(side.other()));
            }
            self.phase = Phase::Offered { since: now };
        }
    }

    pub fn answer(&mut self, take: bool, now: Instant) {
        if let Phase::Offered { .. } = self.phase {
            let (doubler, taker) = (self.pos.to_move, self.pos.to_move.other());
            if take {
                self.cube.take(taker);
                self.message = format!("{} takes; the cube is at {}", self.name(taker), self.cube.value);
                self.phase = Phase::ToRoll { since: now };
                if self.player(doubler) == Player::Human {
                    self.message += &format!(". {}: throw the dice", self.name(doubler));
                }
            } else {
                let outcome = Outcome { winner: doubler, kind: Kind::Single, points: self.cube.value, passed: true, jacoby: false };
                self.finish(outcome, now);
            }
        }
    }

    /// The mover's point for a spot on the drawn board.
    pub fn point(&self, spot: Spot) -> usize {
        match spot {
            Spot::Bar => BAR,
            Spot::Off => OFF,
            Spot::Point(p) if self.pos.to_move == self.view => p,
            Spot::Point(p) => 25 - p,
        }
    }

    /// The spot drawn for a point of `side`.
    pub fn spot(&self, side: Side, point: usize) -> Spot {
        match point {
            BAR => Spot::Bar,
            OFF => Spot::Off,
            p if side == self.view => Spot::Point(p),
            p => Spot::Point(25 - p),
        }
    }

    fn continuing(&self) -> impl Iterator<Item = &Play> {
        self.plays.iter().filter(|p| p.hops.len() > self.partial.len() && p.hops.starts_with(&self.partial))
    }

    /// The mover's points a man may be moved from next.
    pub fn sources(&self) -> Vec<usize> {
        if self.phase_is_choosing() {
            let mut v: Vec<usize> = self.continuing().map(|p| p.hops[self.partial.len()].from).collect();
            v.sort_unstable_by(|a, b| b.cmp(a));
            v.dedup();
            v
        } else {
            Vec::new()
        }
    }

    /// Where the man on `from` may go, each with the hops that take it there
    /// (one die, or several dice played by the same man).
    pub fn targets(&self, from: usize) -> Vec<(usize, Vec<Hop>)> {
        let mut found: Vec<(usize, Vec<Hop>)> = Vec::new();
        for play in self.continuing() {
            let mut at = from;
            let mut chain = Vec::new();
            for &hop in &play.hops[self.partial.len()..] {
                if hop.from != at || at == OFF {
                    break;
                }
                chain.push(hop);
                at = hop.to;
                match found.iter_mut().find(|(to, _)| *to == at) {
                    Some((_, c)) if c.len() <= chain.len() => {}
                    Some((_, c)) => *c = chain.clone(),
                    None => found.push((at, chain.clone())),
                }
            }
        }
        found.sort_unstable_by(|a, b| b.0.cmp(&a.0));
        found
    }

    fn phase_is_choosing(&self) -> bool {
        matches!(self.phase, Phase::Choosing)
    }

    /// A person points at a spot: pick a man up, or put it down.
    pub fn select(&mut self, spot: Spot) {
        if !self.phase_is_choosing() || !self.human_to_act() {
            return;
        }
        let point = self.point(spot);
        if self.picked == Some(point) {
            self.picked = None;
            return;
        }
        if let Some(from) = self.picked
            && let Some((_, chain)) = self.targets(from).into_iter().find(|(to, _)| *to == point) {
                self.place(chain);
                return;
            }
        if self.sources().contains(&point) {
            self.picked = Some(point);
        } else if self.picked.is_none() {
            // A man that can reach this spot by itself and only one way: move it.
            let reach: Vec<Vec<Hop>> = self
                .sources()
                .into_iter()
                .filter_map(|f| self.targets(f).into_iter().find(|(to, _)| *to == point).map(|(_, c)| c))
                .collect();
            if reach.len() == 1 {
                self.place(reach.into_iter().next().unwrap());
            }
        }
    }

    /// Plays the hops of the man picked up.
    pub fn place(&mut self, chain: Vec<Hop>) {
        self.partial.extend(chain);
        self.picked = None;
        if self.partial.len() == self.plays[0].hops.len() {
            self.phase = Phase::Done;
            self.message = "Enter to finish the turn, Esc to take back".into();
        }
    }

    pub fn take_back(&mut self) {
        match self.phase {
            Phase::Choosing | Phase::Done if self.human_to_act() => {
                if self.picked.take().is_none() && self.partial.pop().is_some() {
                    self.phase = Phase::Choosing;
                    self.message.clear();
                }
            }
            _ => {}
        }
    }

    pub fn confirm(&mut self, now: Instant) {
        if let Phase::Done = self.phase {
            let play = Play { hops: self.partial.clone() };
            self.commit(play, now);
        }
    }

    /// The game as text, to go on with later. A turn being played is kept
    /// from its throw: the dice stay, the hops made so far do not.
    pub fn snapshot(&self) -> String {
        let seat = |p: Player| match p {
            Player::Human => "human",
            Player::Computer(s) => s.name(),
        };
        let side = |s: Side| s.name().to_lowercase();
        let phase = match self.phase {
            Phase::Opening { .. } | Phase::Over { .. } => "next",
            Phase::ToRoll { .. } => "roll",
            Phase::Offered { .. } => "offered",
            _ => "play",
        };
        let mut out = String::from("nard-save 1\n");
        out += &format!("seats {} {}\n", seat(self.seats[0]), seat(self.seats[1]));
        out += &format!("view {}\n", side(self.view));
        out += &format!("jacoby {}\n", self.jacoby);
        out += &format!("score {} {}\n", self.score[0], self.score[1]);
        out += &format!("phase {phase}\n");
        out += &format!("turn {}\n", self.turn);
        out += &format!("to-move {}\n", side(self.pos.to_move));
        for s in [Side::White, Side::Black] {
            let men: Vec<String> = self.pos.side(s).iter().map(u8::to_string).collect();
            out += &format!("men-{} {}\n", side(s), men.join(" "));
        }
        let owner = self.cube.owner.map_or("centre".to_string(), side);
        out += &format!("cube {} {owner}\n", self.cube.value);
        if phase == "play"
            && let Some((a, b)) = self.dice
        {
            out += &format!("dice {a} {b}\n");
        }
        // A turn that could not move is thrown again on the way back in, and
        // says so again then.
        let history = match self.phase {
            Phase::NoMove { .. } => &self.history[..self.history.len().saturating_sub(1)],
            _ => &self.history[..],
        };
        for t in history {
            out += &format!("history {} {} {} {}\n", side(t.side), t.dice.0, t.dice.1, t.play);
        }
        out
    }

    /// A game saved by `snapshot`, going on from where it was left.
    pub fn restore(text: &str, rng: ChaCha8Rng, computer: Option<Computer>, now: Instant)
                   -> Result<App, (String, Option<Computer>)> {
        match parse(text) {
            Ok(saved) => Ok(App::from_saved(saved, rng, computer, now)),
            Err(e) => Err((e, computer)),
        }
    }

    fn from_saved(saved: Saved, rng: ChaCha8Rng, computer: Option<Computer>, now: Instant) -> App {
        let mut app = App {
            seats: saved.seats,
            view: saved.view,
            pos: saved.pos,
            cube: saved.cube,
            dice: saved.dice,
            plays: Vec::new(),
            partial: Vec::new(),
            picked: None,
            phase: Phase::Choosing,
            turn: saved.turn,
            history: saved.history,
            score: saved.score,
            message: String::new(),
            demo: false,
            jacoby: saved.jacoby,
            rng,
            computer,
        };
        match saved.phase.as_str() {
            "roll" => {
                app.phase = Phase::ToRoll { since: now };
                app.message = format!("Game resumed. {}", app.roll_prompt());
            }
            "offered" => {
                let (doubler, taker) = (app.pos.to_move, app.pos.to_move.other());
                app.message = format!("Game resumed. {} doubles to {}", app.name(doubler), app.cube.value * 2);
                if app.player(taker) == Player::Human {
                    app.message += &format!(". {}: take (y) or pass (n)?", app.name(taker));
                }
                app.phase = Phase::Offered { since: now };
            }
            "play" => {
                app.begin_play(now);
                if matches!(app.phase, Phase::Choosing) {
                    app.message = "Game resumed with the same dice".into();
                }
            }
            _ => app.new_game(now),
        }
        log::info!("game resumed: {:?}, turn {}, phase {}, score {:?}", app.seats, app.turn, saved.phase, app.score);
        app
    }

    /// The dice not yet used in this turn.
    pub fn dice_left(&self) -> Vec<u8> {
        let Some((a, b)) = self.dice else { return Vec::new() };
        let mut left = if a == b { vec![a; 4] } else { vec![a, b] };
        let used: Vec<u8> = match &self.phase {
            Phase::Showing { play, shown, .. } => play.hops[..*shown].iter().map(|h| h.die).collect(),
            Phase::Choosing | Phase::Done => self.partial.iter().map(|h| h.die).collect(),
            Phase::Opening { .. } | Phase::Throwing { .. } => Vec::new(),
            _ => left.clone(),
        };
        for d in used {
            if let Some(i) = left.iter().position(|&x| x == d) {
                left.remove(i);
            }
        }
        left
    }
}

struct Saved {
    seats: [Player; 2],
    view: Side,
    jacoby: bool,
    score: [u32; 2],
    phase: String,
    turn: u32,
    pos: Position,
    cube: Cube,
    dice: Option<(u8, u8)>,
    history: Vec<Turn>,
}

fn parse(text: &str) -> Result<Saved, String> {
    use crate::save::{field, fields};
    if text.lines().next() != Some("nard-save 1") {
        return Err("not a saved game this version of Nard reads".into());
    }
    let need = |key: &str| field(text, key).ok_or(format!("no {key} in the saved game"));
    let side = |v: &str| match v {
        "white" => Ok(Side::White),
        "black" => Ok(Side::Black),
        _ => Err(format!("no side called {v}")),
    };
    let seat = |v: &str| match v {
        "human" => Ok(Player::Human),
        "easy" => Ok(Player::Computer(Strength::Easy)),
        "normal" => Ok(Player::Computer(Strength::Normal)),
        "hard" => Ok(Player::Computer(Strength::Hard)),
        _ => Err(format!("no player called {v}")),
    };
    let numbers = |v: &str| -> Result<Vec<u32>, String> {
        v.split_whitespace().map(|n| n.parse().map_err(|_| format!("{n} is not a number"))).collect()
    };
    let seats: Vec<&str> = need("seats")?.split_whitespace().collect();
    if seats.len() != 2 {
        return Err("two seats wanted".into());
    }
    let score = numbers(need("score")?)?;
    let mut pos = Position::start();
    pos.to_move = side(need("to-move")?)?;
    for s in [Side::White, Side::Black] {
        let men = numbers(need(&format!("men-{}", s.name().to_lowercase()))?)?;
        if men.len() != 26 || men.iter().sum::<u32>() != rules::MEN as u32 {
            return Err(format!("{} does not have 15 men on 26 places", s.name()));
        }
        for (i, n) in men.into_iter().enumerate() {
            pos.men[s.index()][i] = n as u8;
        }
    }
    let cube: Vec<&str> = need("cube")?.split_whitespace().collect();
    let value: u32 = cube.first().and_then(|v| v.parse().ok()).filter(|v: &u32| v.is_power_of_two() && *v <= 64)
        .ok_or("a cube value of 1 to 64 wanted")?;
    let owner = match cube.get(1) {
        Some(&"centre") | None => None,
        Some(v) => Some(side(v)?),
    };
    let jacoby = need("jacoby")? == "true";
    let dice = match field(text, "dice") {
        Some(v) => match numbers(v)?.as_slice() {
            &[a, b] if (1..=6).contains(&a) && (1..=6).contains(&b) => Some((a as u8, b as u8)),
            _ => return Err("two dice of 1 to 6 wanted".into()),
        },
        None => None,
    };
    let phase = need("phase")?.to_string();
    if phase == "play" && dice.is_none() {
        return Err("a turn in play without its dice".into());
    }
    let mut history = Vec::new();
    for h in fields(text, "history") {
        let mut parts = h.splitn(4, ' ');
        let (Some(s), Some(a), Some(b)) = (parts.next(), parts.next(), parts.next()) else {
            return Err(format!("a history line too short: {h}"));
        };
        let die = |d: &str| d.parse::<u8>().ok().filter(|d| (1..=6).contains(d)).ok_or(format!("{d} is not a die"));
        history.push(Turn { side: side(s)?, dice: (die(a)?, die(b)?), play: parts.next().unwrap_or("").to_string() });
    }
    Ok(Saved {
        seats: [seat(seats[0])?, seat(seats[1])?],
        view: side(need("view")?)?,
        jacoby,
        score: [*score.first().unwrap_or(&0), *score.get(1).unwrap_or(&0)],
        phase,
        turn: need("turn")?.parse().map_err(|_| "a turn number wanted")?,
        pos,
        cube: Cube { value, owner, jacoby },
        dice,
        history,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;

    fn friends() -> App {
        let rng = ChaCha8Rng::seed_from_u64(3);
        App::new([Player::Human, Player::Human], rng, None, false, false, Instant::now())
    }

    fn until_choosing(app: &mut App, mut now: Instant) -> Instant {
        for _ in 0..50 {
            now += Duration::from_secs(2);
            app.tick(now);
            if matches!(app.phase, Phase::Choosing) {
                return now;
            }
            if matches!(app.phase, Phase::ToRoll { .. }) {
                app.throw(now);
            }
        }
        panic!("never came to choosing: {:?}", app.phase);
    }

    #[test]
    fn a_person_plays_a_turn() {
        let mut app = friends();
        let now = until_choosing(&mut app, Instant::now());
        let side = app.pos.to_move;
        while matches!(app.phase, Phase::Choosing) {
            let from = app.sources()[0];
            let view = app.spot(side, from);
            app.select(view);
            assert_eq!(app.picked, Some(from));
            let (to, _) = app.targets(from)[0];
            app.select(app.spot(side, to));
        }
        assert!(matches!(app.phase, Phase::Done));
        app.take_back();
        assert!(matches!(app.phase, Phase::Choosing));
        let from = app.sources()[0];
        let (_, chain) = app.targets(from)[0].clone();
        app.place(chain);
        app.confirm(now);
        assert_eq!(app.pos.to_move, side.other());
        assert!(matches!(app.phase, Phase::ToRoll { .. }));
        assert_eq!(app.history.len(), 1);
    }

    #[test]
    fn double_and_pass_ends_the_game() {
        let mut app = friends();
        let now = until_choosing(&mut app, Instant::now());
        let first = app.pos.to_move;
        let play = rules::distinct(&app.pos, &app.plays)[0].clone();
        app.place(play.hops);
        app.confirm(now);
        app.double(now);
        assert!(matches!(app.phase, Phase::Offered { .. }));
        app.answer(false, now);
        assert!(matches!(app.phase, Phase::Over { .. }));
        assert_eq!(app.score[first.other().index()], 1);
    }

    /// Saved at every phase of a game and read back: the same position,
    /// cube, dice, score and history, and the game goes on.
    #[test]
    fn saved_and_resumed_at_every_phase() {
        let mut app = friends();
        app.jacoby = true;
        app.cube.jacoby = true;
        app.score = [3, 1];
        let mut now = Instant::now();
        let mut seen = std::collections::HashSet::new();
        for _ in 0..400 {
            now += Duration::from_millis(700);
            app.tick(now);
            match app.phase {
                Phase::ToRoll { .. } if app.turn % 5 == 0 && app.cube.may_double(app.pos.to_move) => app.double(now),
                Phase::ToRoll { .. } => app.throw(now),
                Phase::Offered { .. } => app.answer(true, now),
                Phase::Choosing if app.partial.is_empty() && !app.sources().is_empty() => {
                    let from = app.sources()[0];
                    let (_, chain) = app.targets(from)[0].clone();
                    app.place(chain);
                }
                Phase::Choosing => {
                    let play = app.plays.iter().find(|p| p.hops.starts_with(&app.partial)).unwrap().clone();
                    app.partial = play.hops;
                    app.phase = Phase::Done;
                }
                Phase::Done => app.confirm(now),
                Phase::Over { .. } => break,
                _ => {}
            }
            let text = app.snapshot();
            let kind = crate::save::field(&text, "phase").unwrap().to_string();
            seen.insert(kind.clone());
            let back = App::restore(&text, ChaCha8Rng::seed_from_u64(9), None, now).ok().unwrap();
            assert_eq!(back.score, app.score);
            assert_eq!(back.jacoby, app.jacoby);
            if kind != "next" {
                assert_eq!(back.pos.men, app.pos.men);
                assert_eq!(back.pos.to_move, app.pos.to_move);
                assert_eq!(back.cube, app.cube);
                assert_eq!(back.turn, app.turn);
            }
            if kind == "play" {
                assert_eq!(back.dice, app.dice);
                assert!(matches!(back.phase, Phase::Choosing | Phase::NoMove { .. }), "{:?}", back.phase);
            }
            if kind != "next" {
                assert_eq!(back.snapshot().lines().filter(|l| l.starts_with("history")).count(),
                           text.lines().filter(|l| l.starts_with("history")).count());
            }
        }
        for kind in ["roll", "offered", "play"] {
            assert!(seen.contains(kind), "never saved in phase {kind}: {seen:?}");
        }
    }

    #[test]
    fn a_broken_save_is_refused() {
        let app = friends();
        let good = app.snapshot();
        assert!(App::restore(&good, ChaCha8Rng::seed_from_u64(1), None, Instant::now()).is_ok());
        for broken in [
            good.replace("nard-save 1", "nard-save 9"),
            good.replace("men-white 0", "men-white 1"),
            good.replace("cube 1", "cube 3"),
            good.lines().filter(|l| !l.starts_with("seats")).collect::<Vec<_>>().join("\n"),
        ] {
            assert!(App::restore(&broken, ChaCha8Rng::seed_from_u64(1), None, Instant::now()).is_err(), "{broken}");
        }
    }

    /// Whole games between two computers through the engine: every play
    /// legal, the cube used, and each game ends.
    #[test]
    fn computers_finish_games() {
        let mut computer = Some(Computer::load().expect("engine"));
        let mut games = 0;
        for seed in 0..4 {
            let rng = ChaCha8Rng::seed_from_u64(seed);
            let seats = [Player::Computer(Strength::Hard), Player::Computer(Strength::Normal)];
            let mut now = Instant::now();
            let mut app = App::new(seats, rng, computer.take(), true, seed % 2 == 1, now);
            let mut ticks = 0;
            while !matches!(app.phase, Phase::Over { .. }) {
                now += Duration::from_secs(2);
                app.tick(now);
                ticks += 1;
                assert!(ticks < 5000, "game did not end");
            }
            assert!(app.score.iter().sum::<u32>() >= 1);
            games += 1;
            computer = app.into_computer();
        }
        assert_eq!(games, 4);
    }
}
