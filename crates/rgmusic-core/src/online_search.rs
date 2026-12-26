//! Per-source online search request state (race / pagination invariants).

#[derive(Debug, Default)]
pub struct SourceSearchState {
    pub req_count: usize,
    pub results: Vec<i64>,
    pub total: usize,
    generation: u64,
    pub in_flight: Option<u64>,
}

impl SourceSearchState {
    /// Start a new first-page search: existing result count is cleared
    /// immediately, before the request is sent.
    pub fn begin_new_search(&mut self) -> u64 {
        self.generation += 1;
        self.req_count = 0;
        self.total = 0;
        self.results.clear();
        self.in_flight = Some(self.generation);
        self.generation
    }

    pub fn is_current(&self, generation: u64) -> bool {
        self.generation == generation
    }

    /// Apply a response.  Stale generations are ignored.
    pub fn apply(&mut self, generation: u64, results: Vec<i64>, total: usize) -> bool {
        if !self.is_current(generation) {
            return false;
        }
        self.req_count = self.req_count.max(results.len());
        self.results = results;
        self.total = total;
        self.in_flight = None;
        true
    }

    pub fn fail(&mut self, generation: u64) -> bool {
        if !self.is_current(generation) {
            return false;
        }
        self.in_flight = None;
        true
    }
}
