//! Money, monthly profit & loss, park rating and research.

use serde::{Deserialize, Serialize};
use shared::*;

use crate::World;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum IncomeLine {
    Tickets,
    Stalls,
    Entry,
    Other,
}

impl IncomeLine {
    pub fn index(self) -> usize {
        match self {
            IncomeLine::Tickets => 0,
            IncomeLine::Stalls => 1,
            IncomeLine::Entry => 2,
            IncomeLine::Other => 3,
        }
    }

    pub fn labels() -> [&'static str; 4] {
        ["Ride tickets", "Stalls", "Entry fees", "Other income"]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExpenseLine {
    Build,
    Wages,
    Running,
    Interest,
    Restock,
    Other,
}

impl ExpenseLine {
    pub fn index(self) -> usize {
        match self {
            ExpenseLine::Build => 0,
            ExpenseLine::Wages => 1,
            ExpenseLine::Running => 2,
            ExpenseLine::Interest => 3,
            ExpenseLine::Restock => 4,
            ExpenseLine::Other => 5,
        }
    }

    pub fn labels() -> [&'static str; 6] {
        [
            "Construction",
            "Wages",
            "Ride running costs",
            "Loan interest",
            "Stock",
            "Other",
        ]
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Loan {
    pub principal: i64,
    pub interest_bps: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MonthReport {
    pub month: u32,
    pub year: u32,
    pub income: i64,
    pub expense: i64,
    pub profit: i64,
    pub cash: i64,
    pub guests: usize,
    pub rating: u32,
    pub income_lines: [i64; 4],
    pub expense_lines: [i64; 6],
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Finance {
    pub cash: i64,
    pub loans: Vec<Loan>,
    pub entry_fee: i64,
    pub charge_entry: bool,
    pub month_income: i64,
    pub month_expense: i64,
    pub month_income_lines: [i64; 4],
    pub month_expense_lines: [i64; 6],
    pub history: Vec<MonthReport>,
    pub bankrupt: bool,
    pub month_start_cash: i64,
    pub total_income: i64,
    pub total_expense: i64,
}

impl Default for Finance {
    fn default() -> Self {
        Self {
            cash: START_CASH,
            loans: Vec::new(),
            entry_fee: ENTRY_FEE_DEFAULT,
            charge_entry: false,
            month_income: 0,
            month_expense: 0,
            month_income_lines: [0; 4],
            month_expense_lines: [0; 6],
            history: Vec::new(),
            bankrupt: false,
            month_start_cash: START_CASH,
            total_income: 0,
            total_expense: 0,
        }
    }
}

impl Finance {
    pub fn earn(&mut self, amount: i64, line: IncomeLine) {
        if amount <= 0 {
            return;
        }
        self.cash += amount;
        self.month_income += amount;
        self.total_income += amount;
        self.month_income_lines[line.index()] += amount;
    }

    pub fn spend(&mut self, amount: i64, line: ExpenseLine) {
        if amount <= 0 {
            return;
        }
        self.cash -= amount;
        self.month_expense += amount;
        self.total_expense += amount;
        self.month_expense_lines[line.index()] += amount;
    }

    pub fn can_afford(&self, amount: i64) -> bool {
        self.cash >= amount
    }

    pub fn can_borrow(&self) -> bool {
        self.loans.len() < MAX_LOANS
    }

    pub fn debt(&self) -> i64 {
        self.loans.iter().map(|l| l.principal).sum()
    }

    /// Money moved during the current month. Used by tests to prove the P&L
    /// matches reality.
    pub fn month_cash_delta(&self) -> i64 {
        self.month_income - self.month_expense
    }
}

/// End of month: wages, running costs, interest, research, rating and the P&L.
pub fn month_end(world: &mut World) {
    let mut events = Vec::new();

    // Wages.
    let mut wages = 0i64;
    for staff in world.staff.iter() {
        wages += staff_spec(staff.kind).wage;
    }
    world.finance.spend(wages, ExpenseLine::Wages);

    // Ride running costs scale with how busy the ride was.
    let mut running = 0i64;
    for ride in world.rides.iter_mut() {
        if ride.status == RideStatus::Open || ride.status == RideStatus::Testing {
            running += ride_spec(ride.kind).running_cost;
        }
        ride.income = 0;
    }
    world.finance.spend(running, ExpenseLine::Running);

    // Loan interest.
    let mut interest = 0i64;
    for loan in world.finance.loans.iter() {
        interest += loan.principal * loan.interest_bps / 10_000;
    }
    world.finance.spend(interest, ExpenseLine::Interest);

    // Research points.
    world.research.points += RESEARCH_PER_MONTH;
    let unlocked_now = world
        .research
        .take_newly_unlocked()
        .into_iter()
        .map(|n| n.to_string());
    for name in unlocked_now {
        events.push(SimEvent::ResearchComplete { name });
    }

    // Rating snapshot.
    world.refresh_rating();

    let report = MonthReport {
        month: world.calendar.month(),
        year: world.calendar.year(),
        income: world.finance.month_income,
        expense: world.finance.month_expense,
        profit: world.finance.month_income - world.finance.month_expense,
        cash: world.finance.cash,
        guests: world.guests.len(),
        rating: world.rating.value,
        income_lines: world.finance.month_income_lines,
        expense_lines: world.finance.month_expense_lines,
    };
    events.push(SimEvent::MonthEnded {
        month: report.month,
        year: report.year,
        profit: report.profit,
        cash: report.cash,
    });
    world.finance.history.push(report);
    if world.finance.history.len() > 240 {
        world.finance.history.remove(0);
    }

    // Bankruptcy: in the red with no credit left.
    if world.finance.cash < 0 && !world.finance.can_borrow() {
        world.finance.bankrupt = true;
        events.push(SimEvent::Bankrupt);
    }

    world.finance.month_income = 0;
    world.finance.month_expense = 0;
    world.finance.month_income_lines = [0; 4];
    world.finance.month_expense_lines = [0; 6];
    world.finance.month_start_cash = world.finance.cash;
    world.events.extend(events);
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Rating {
    pub value: u32,
    pub happiness: f32,
    pub cleanliness: f32,
    pub crowding: f32,
    pub ride_score: f32,
    pub open_rides: u32,
    pub variety: u32,
}

impl Default for Rating {
    fn default() -> Self {
        Self {
            value: 300,
            happiness: 0.6,
            cleanliness: 1.0,
            crowding: 0.8,
            ride_score: 0.0,
            open_rides: 0,
            variety: 0,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Research {
    pub points: u32,
    pub claimed: Vec<String>,
    pub ad_campaign: bool,
    pub litter_upgrade: bool,
}

impl Research {
    /// Ride kinds currently available in the build menu.
    pub fn unlocked_rides(&self) -> Vec<RideKind> {
        RideKind::ALL
            .into_iter()
            .filter(|k| ride_spec(*k).research <= self.points)
            .collect()
    }

    pub fn is_unlocked(&self, kind: RideKind) -> bool {
        ride_spec(kind).research <= self.points
    }

    /// Every stall is available from the start; this exists so placement code
    /// reads the same way for rides and stalls.
    pub fn is_unlocked_any_stall(&self) -> bool {
        true
    }

    pub fn take_newly_unlocked(&mut self) -> Vec<&'static str> {
        let mut out = Vec::new();
        for (label, points) in RESEARCH_ORDER {
            if self.points >= points && !self.claimed.iter().any(|c| c == label) {
                self.claimed.push(label.to_string());
                out.push(label);
                if label == "Park advertising" {
                    self.ad_campaign = true;
                }
                if label == "Litter patrol upgrade" {
                    self.litter_upgrade = true;
                }
            }
        }
        out
    }

    pub fn next_unlock(&self) -> Option<(&'static str, u32)> {
        RESEARCH_ORDER
            .into_iter()
            .find(|(_, points)| *points > self.points)
    }
}

impl World {
    /// Recompute the 0..999 park rating with a breakdown the UI can explain.
    pub fn refresh_rating(&mut self) {
        let guests = self.guests.len();
        let happiness = if guests == 0 {
            0.35
        } else {
            self.guests.iter().map(|g| g.happiness).sum::<f32>() / guests as f32
        };

        let path_tiles = self.grid.count(Ground::Path) + self.grid.count(Ground::Queue);
        let litter = self.litter.len() as f32;
        let litter_load = if path_tiles == 0 {
            0.0
        } else {
            (litter / (path_tiles as f32 * 0.7)).min(1.0)
        };
        let full_bins = self
            .scenery
            .iter()
            .filter(|s| s.kind == SceneryKind::Bin && s.fill >= 8)
            .count() as f32;
        let bin_load = (full_bins / 6.0).min(1.0);
        let cleanliness = (1.0 - litter_load * 0.75 - bin_load * 0.25).clamp(0.0, 1.0);

        let density = if path_tiles == 0 {
            0.0
        } else {
            guests as f32 / path_tiles as f32
        };
        // Up to ~1 guest per path tile still feels lively; beyond that it's a crush.
        let crowding = (1.0 - ((density - 1.0) / 3.0).max(0.0)).clamp(0.0, 1.0);

        let open_rides = self
            .rides
            .iter()
            .filter(|r| r.status == RideStatus::Open)
            .count() as u32;
        let variety = {
            let mut kinds: Vec<usize> = self
                .rides
                .iter()
                .filter(|r| r.status == RideStatus::Open)
                .map(|r| r.kind.index())
                .collect();
            kinds.sort_unstable();
            kinds.dedup();
            kinds.len() as u32
        };
        let ride_score = ((open_rides.min(6) as f32 / 6.0) * 0.55
            + (variety.min(5) as f32 / 5.0) * 0.45)
            .clamp(0.0, 1.0);

        let raw = happiness * 420.0 + cleanliness * 210.0 + crowding * 150.0 + ride_score * 219.0;
        self.rating = Rating {
            value: raw.round().clamp(0.0, 999.0) as u32,
            happiness,
            cleanliness,
            crowding,
            ride_score,
            open_rides,
            variety,
        };
    }
}
